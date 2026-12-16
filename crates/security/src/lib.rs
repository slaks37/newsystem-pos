//! Cryptographic authentication, constant-time token verification, RBAC guards,
//! and multi-tenant isolation helpers for New System POS.
//!
//! Password hash format: `pbkdf2_sha256$<iterations>$<salt_b64url>$<derived_32b_b64url>`
//! Wire-compatible with Cloudflare Workers native Web Crypto PBKDF2-HMAC-SHA256 (ADR-005).

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use newsystem_pos_shared_types::{Permission, Role};
use pbkdf2::pbkdf2_hmac;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use subtle::ConstantTimeEq;
use thiserror::Error;

type HmacSha256 = Hmac<Sha256>;

/// Default PBKDF2-HMAC-SHA256 iteration count (Cloudflare Workers Web Crypto maximum = 100,000).
pub const PBKDF2_ITERATIONS: u32 = 100_000;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SecurityError {
    #[error("invalid password format or policy: {0}")]
    PasswordPolicy(String),
    #[error("cryptographic rng failure")]
    RngError,
    #[error("malformed password hash record")]
    MalformedHash,
    #[error("invalid or tampered token")]
    InvalidToken,
    #[error("token has expired")]
    TokenExpired,
    #[error("cross-tenant access denied")]
    TenantIsolationViolation,
    #[error("insufficient role permission for {0:?}")]
    Forbidden(Permission),
}

/// Authenticated claims embedded in HMAC-SHA256 signed bearer token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionClaims {
    pub jti: String,
    pub merchant_id: String,
    pub outlet_id: String,
    pub user_id: String,
    pub device_id: String,
    pub role: Role,
    pub iat: i64,
    pub exp: i64,
    /// Bounded offline authorization expiry (Unix epoch seconds).
    pub offline_valid_until: i64,
    /// D1 shard binding hosting this merchant (None = legacy primary "DB").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shard: Option<String>,
}

/// Generate `N` cryptographically secure random bytes.
pub fn random_bytes<const N: usize>() -> Result<[u8; N], SecurityError> {
    let mut buf = [0u8; N];
    getrandom::fill(&mut buf).map_err(|_| SecurityError::RngError)?;
    Ok(buf)
}

pub fn validate_password_strength(password: &str) -> Result<(), SecurityError> {
    if password.len() < 8 {
        return Err(SecurityError::PasswordPolicy(
            "Password minimal 8 karakter".into(),
        ));
    }
    if password.len() > 128 {
        return Err(SecurityError::PasswordPolicy(
            "Password maksimal 128 karakter".into(),
        ));
    }
    Ok(())
}

/// Encode pre-derived PBKDF2 salt & hash bytes into canonical storage string.
pub fn encode_pbkdf2_record(iterations: u32, salt: &[u8], derived: &[u8]) -> String {
    format!(
        "pbkdf2_sha256${iterations}${}${}",
        URL_SAFE_NO_PAD.encode(salt),
        URL_SAFE_NO_PAD.encode(derived)
    )
}

/// Parse stored `pbkdf2_sha256$<iters>$<salt>$<hash>` record.
pub fn parse_pbkdf2_record(stored: &str) -> Result<(u32, Vec<u8>, Vec<u8>), SecurityError> {
    let parts: Vec<&str> = stored.split('$').collect();
    if parts.len() != 4 || parts[0] != "pbkdf2_sha256" {
        return Err(SecurityError::MalformedHash);
    }
    let iterations: u32 = parts[1].parse().map_err(|_| SecurityError::MalformedHash)?;
    if iterations < 10_000 || iterations > 1_000_000 {
        return Err(SecurityError::MalformedHash);
    }
    let salt = URL_SAFE_NO_PAD
        .decode(parts[2])
        .map_err(|_| SecurityError::MalformedHash)?;
    let expected = URL_SAFE_NO_PAD
        .decode(parts[3])
        .map_err(|_| SecurityError::MalformedHash)?;
    if salt.len() < 16 || expected.len() != 32 {
        return Err(SecurityError::MalformedHash);
    }
    Ok((iterations, salt, expected))
}

/// Constant-time equality comparison preventing timing side channels.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    bool::from(a.ct_eq(b))
}

/// Pure-Rust PBKDF2-HMAC-SHA256 hashing (native tests / Local Hub / reference implementation).
/// On Cloudflare Workers Free Tier, use native Web Crypto `deriveBits` with `encode_pbkdf2_record`
/// to stay below the 10 ms Worker CPU limit.
pub fn hash_password_rust(password: &str, iterations: u32) -> Result<String, SecurityError> {
    validate_password_strength(password)?;
    let salt = random_bytes::<16>()?;
    let mut derived = [0u8; 32];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), &salt, iterations, &mut derived);
    Ok(encode_pbkdf2_record(iterations, &salt, &derived))
}

/// Pure-Rust constant-time verification for `pbkdf2_sha256$...` records.
pub fn verify_password_rust(password: &str, stored: &str) -> Result<bool, SecurityError> {
    let (iterations, salt, expected) = parse_pbkdf2_record(stored)?;
    let mut actual = [0u8; 32];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), &salt, iterations, &mut actual);
    Ok(constant_time_eq(&actual, &expected))
}

/// Sign `SessionClaims` using HMAC-SHA256 -> `base64url(payload).base64url(signature)`.
pub fn sign_session_token(claims: &SessionClaims, secret: &[u8]) -> Result<String, SecurityError> {
    let payload_bytes = serde_json::to_vec(claims).map_err(|_| SecurityError::InvalidToken)?;
    let payload_b64 = URL_SAFE_NO_PAD.encode(&payload_bytes);
    let mut mac = HmacSha256::new_from_slice(secret).map_err(|_| SecurityError::InvalidToken)?;
    mac.update(payload_b64.as_bytes());
    let sig_b64 = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    Ok(format!("{payload_b64}.{sig_b64}"))
}

/// Verify HMAC-SHA256 signature in constant time and check expiration against `now_unix_secs`.
pub fn verify_session_token(
    token: &str,
    secret: &[u8],
    now_unix_secs: i64,
) -> Result<SessionClaims, SecurityError> {
    let mut parts = token.split('.');
    let payload_b64 = parts.next().ok_or(SecurityError::InvalidToken)?;
    let sig_b64 = parts.next().ok_or(SecurityError::InvalidToken)?;
    if parts.next().is_some() {
        return Err(SecurityError::InvalidToken);
    }

    let provided_sig = URL_SAFE_NO_PAD
        .decode(sig_b64)
        .map_err(|_| SecurityError::InvalidToken)?;

    let mut mac = HmacSha256::new_from_slice(secret).map_err(|_| SecurityError::InvalidToken)?;
    mac.update(payload_b64.as_bytes());
    let expected_sig = mac.finalize().into_bytes();

    if !constant_time_eq(&provided_sig, &expected_sig) {
        return Err(SecurityError::InvalidToken);
    }

    let payload_bytes = URL_SAFE_NO_PAD
        .decode(payload_b64)
        .map_err(|_| SecurityError::InvalidToken)?;
    let claims: SessionClaims =
        serde_json::from_slice(&payload_bytes).map_err(|_| SecurityError::InvalidToken)?;

    if claims.exp <= now_unix_secs {
        return Err(SecurityError::TokenExpired);
    }
    Ok(claims)
}

/// Enforce strict server-side merchant & outlet tenant isolation.
pub fn enforce_tenant_scope(
    claims: &SessionClaims,
    target_merchant_id: &str,
    target_outlet_id: Option<&str>,
) -> Result<(), SecurityError> {
    if claims.merchant_id != target_merchant_id {
        return Err(SecurityError::TenantIsolationViolation);
    }
    if let Some(outlet_id) = target_outlet_id {
        if claims.outlet_id != outlet_id {
            return Err(SecurityError::TenantIsolationViolation);
        }
    }
    Ok(())
}

/// Enforce server-side RBAC permission check.
pub fn enforce_permission(
    claims: &SessionClaims,
    permission: Permission,
) -> Result<(), SecurityError> {
    if !claims.role.has_permission(permission) {
        return Err(SecurityError::Forbidden(permission));
    }
    Ok(())
}

/// Deterministic Durable Object room name derived strictly from verified token claims.
pub fn outlet_coordinator_key(merchant_id: &str, outlet_id: &str) -> String {
    format!("merchant:{merchant_id}:outlet:{outlet_id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pbkdf2_hash_and_constant_time_verify() {
        let stored = hash_password_rust("NewSystemPosAman2026!", 10_000).unwrap();
        assert!(stored.starts_with("pbkdf2_sha256$10000$"));
        assert!(verify_password_rust("NewSystemPosAman2026!", &stored).unwrap());
        assert!(!verify_password_rust("WrongPassword!", &stored).unwrap());
    }

    #[test]
    fn signed_token_rejects_tampering_and_expiry() {
        let secret = b"super-secret-signing-key-32-bytes!";
        let claims = SessionClaims {
            jti: "sess-1".into(),
            merchant_id: "merchant-a".into(),
            outlet_id: "outlet-1".into(),
            user_id: "user-1".into(),
            device_id: "dev-a".into(),
            role: Role::Cashier,
            iat: 1_000,
            exp: 2_000,
            offline_valid_until: 1_800,
            shard: None,
        };
        let token = sign_session_token(&claims, secret).unwrap();

        let decoded = verify_session_token(&token, secret, 1_500).unwrap();
        assert_eq!(decoded, claims);

        // Expired
        assert_eq!(
            verify_session_token(&token, secret, 2_000),
            Err(SecurityError::TokenExpired)
        );

        // Wrong secret
        assert_eq!(
            verify_session_token(&token, b"wrong-secret", 1_500),
            Err(SecurityError::InvalidToken)
        );

        // Tampered payload
        let mut chars: Vec<char> = token.chars().collect();
        chars[4] = if chars[4] == 'A' { 'B' } else { 'A' };
        let tampered: String = chars.into_iter().collect();
        assert_eq!(
            verify_session_token(&tampered, secret, 1_500),
            Err(SecurityError::InvalidToken)
        );
    }

    #[test]
    fn tenant_isolation_and_rbac_guards() {
        let claims = SessionClaims {
            jti: "s1".into(),
            merchant_id: "merchant-a".into(),
            outlet_id: "outlet-a1".into(),
            user_id: "u1".into(),
            device_id: "d1".into(),
            role: Role::Cashier,
            iat: 1,
            exp: 9999,
            offline_valid_until: 9999,
            shard: None,
        };
        assert!(enforce_tenant_scope(&claims, "merchant-a", Some("outlet-a1")).is_ok());
        assert_eq!(
            enforce_tenant_scope(&claims, "merchant-b", Some("outlet-a1")),
            Err(SecurityError::TenantIsolationViolation)
        );
        assert!(enforce_permission(&claims, Permission::SalesCreate).is_ok());
        assert_eq!(
            enforce_permission(&claims, Permission::CatalogWrite),
            Err(SecurityError::Forbidden(Permission::CatalogWrite))
        );
    }
}
