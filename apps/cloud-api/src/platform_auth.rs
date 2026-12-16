use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chrono::{Duration, Utc};
use hmac::{Hmac, Mac};
use newsystem_pos_platform_intelligence::{
    sign_platform_token, verify_platform_token, PlatformRole, PlatformSessionClaims,
};
use newsystem_pos_security::{constant_time_eq, random_bytes};
use newsystem_pos_shared_types::{new_uuid_v7, now_utc_rfc3339};
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::net::IpAddr;
use wasm_bindgen::JsValue;
use worker::{D1Database, Env, Request};

use crate::{
    crypto::{encrypt_or_decrypt_secret, hash_password_edge, verify_password_edge},
    db::ApiFailure,
    rotating_keys::KeyRing,
};

const ENROLLMENT_SECONDS: i64 = 86_400;
const STEP_UP_SECONDS: i64 = 300;

fn s(value: &str) -> JsValue {
    JsValue::from_str(value)
}

fn n(value: i64) -> JsValue {
    JsValue::from_f64(value as f64)
}

fn random<const N: usize>() -> Result<[u8; N], ApiFailure> {
    random_bytes::<N>().map_err(|_| ApiFailure::internal("Gagal membuat kode keamanan"))
}

fn new_code() -> Result<String, ApiFailure> {
    Ok(URL_SAFE_NO_PAD.encode(random::<24>()?))
}

fn digest(code: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(code.as_bytes()))
}

fn legacy_mfa_key(env: &Env) -> Result<[u8; 32], ApiFailure> {
    let secret = env
        .secret("PLATFORM_MFA_SECRET")
        .map(|value| value.to_string())
        .ok()
        .filter(|value| value.len() >= 32)
        .ok_or_else(|| ApiFailure::internal("Konfigurasi autentikasi platform belum tersedia"))?;
    Ok(Sha256::digest(secret.as_bytes()).into())
}

pub(crate) fn edge_source_key(req: &Request) -> Result<String, ApiFailure> {
    let source = req
        .headers()
        .get("CF-Connecting-IP")?
        .and_then(|value| value.parse::<IpAddr>().ok());
    Ok(match source {
        Some(IpAddr::V4(address)) => address.to_string(),
        Some(IpAddr::V6(address)) => {
            let prefix = u128::from(address) >> 64;
            format!("{prefix:016x}/64")
        }
        None => "unattributed".into(),
    })
}

pub async fn limit_auth_source(env: &Env, req: &Request) -> Result<(), ApiFailure> {
    let result = env
        .rate_limiter("PLATFORM_AUTH_SOURCE")?
        .limit(edge_source_key(req)?)
        .await?;
    if !result.success {
        return Err(ApiFailure {
            status: 429,
            code: "EDGE_RATE_LIMITED",
            message: "Terlalu banyak percobaan. Coba lagi dalam satu menit.".into(),
        });
    }
    Ok(())
}

pub async fn limit_merchant_register(env: &Env, req: &Request) -> Result<(), ApiFailure> {
    let key = format!("merchant_register:{}", edge_source_key(req)?);
    let result = env
        .rate_limiter("MERCHANT_REGISTER_LIMIT")?
        .limit(key)
        .await?;
    if !result.success {
        return Err(ApiFailure {
            status: 429,
            code: "EDGE_RATE_LIMITED",
            message: "Terlalu banyak pendaftaran dari jaringan ini. Coba lagi dalam satu menit."
                .into(),
        });
    }
    Ok(())
}

pub async fn limit_merchant_login_ip(env: &Env, req: &Request) -> Result<(), ApiFailure> {
    let key = format!("merchant_login:ip:{}", edge_source_key(req)?);
    let result = env.rate_limiter("MERCHANT_LOGIN_LIMIT")?.limit(key).await?;
    if !result.success {
        return Err(ApiFailure {
            status: 429,
            code: "EDGE_RATE_LIMITED",
            message: "Terlalu banyak percobaan masuk. Coba lagi dalam satu menit.".into(),
        });
    }
    Ok(())
}

pub async fn limit_merchant_login_account(env: &Env, email: &str) -> Result<(), ApiFailure> {
    let normalized = email.trim().to_lowercase();
    if normalized.is_empty() {
        return Ok(());
    }
    let key = format!("merchant_login:acct:{normalized}");
    let result = env.rate_limiter("MERCHANT_LOGIN_LIMIT")?.limit(key).await?;
    if !result.success {
        return Err(ApiFailure {
            status: 429,
            code: "EDGE_RATE_LIMITED",
            message: "Terlalu banyak percobaan masuk untuk akun ini. Coba lagi dalam satu menit."
                .into(),
        });
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct PlatformBootstrapRequest {
    name: String,
    email: String,
    password: String,
}

#[derive(Deserialize)]
pub struct CreatePlatformUserRequest {
    name: String,
    email: String,
    password: String,
    role: PlatformRole,
}

#[derive(Serialize)]
pub struct PlatformEnrollmentInvitation {
    platform_user_id: String,
    name: String,
    email: String,
    role: PlatformRole,
    enrollment_code: String,
    enrollment_expires_at: i64,
}

async fn provision_account(
    db: &D1Database,
    name: &str,
    email: &str,
    password: &str,
    role: PlatformRole,
    bootstrap: bool,
) -> Result<PlatformEnrollmentInvitation, ApiFailure> {
    let name = name.trim();
    let email = email.trim().to_lowercase();
    if name.is_empty() || name.len() > 120 || !email.contains('@') || email.len() > 254 {
        return Err(ApiFailure::bad_request("Nama dan email valid wajib diisi"));
    }
    let password_hash = hash_password_edge(password)
        .await
        .map_err(|_| ApiFailure::bad_request("Kata sandi tidak memenuhi syarat keamanan"))?;
    let platform_user_id = new_uuid_v7();
    let enrollment_code = new_code()?;
    let enrollment_expires_at = Utc::now().timestamp() + ENROLLMENT_SECONDS;
    let mut sql = "INSERT INTO platform_users
        (id, name, email, password_hash, role, created_at, enrollment_hash, enrollment_expires_at)
        SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8"
        .to_string();
    if bootstrap {
        sql.push_str(" WHERE NOT EXISTS (SELECT 1 FROM platform_bootstrap WHERE singleton = 1)");
    }
    sql.push_str(" RETURNING id");
    let inserted = db
        .prepare(&sql)
        .bind(&[
            s(&platform_user_id),
            s(name),
            s(&email),
            s(&password_hash),
            s(role.as_str()),
            s(&now_utc_rfc3339()),
            s(&digest(&enrollment_code)),
            n(enrollment_expires_at),
        ])?
        .first::<String>(Some("id"))
        .await
        .map_err(|err| {
            if err
                .to_string()
                .contains("UNIQUE constraint failed: platform_users.email")
            {
                ApiFailure::conflict("Email staf platform sudah terdaftar")
            } else {
                ApiFailure::internal("Gagal menyimpan akun platform")
            }
        })?;
    if inserted.is_none() {
        return Err(ApiFailure::conflict(
            "Penyiapan pemilik platform telah ditutup",
        ));
    }
    Ok(PlatformEnrollmentInvitation {
        platform_user_id,
        name: name.into(),
        email,
        role,
        enrollment_code,
        enrollment_expires_at,
    })
}

pub async fn bootstrap_platform_owner(
    db: &D1Database,
    env: &Env,
    header: Option<String>,
    req: PlatformBootstrapRequest,
) -> Result<PlatformEnrollmentInvitation, ApiFailure> {
    let configured = env
        .secret("PLATFORM_BOOTSTRAP_SECRET")
        .map(|value| value.to_string())
        .ok()
        .filter(|value| value.len() >= 32)
        .ok_or_else(|| ApiFailure::not_found("Penyiapan pemilik platform tidak tersedia"))?;
    let supplied = header
        .as_deref()
        .and_then(|value| value.strip_prefix("Bearer "))
        .filter(|value| value.len() <= 512)
        .ok_or_else(|| ApiFailure::unauthorized("Kode operator tidak valid"))?;
    if !constant_time_eq(digest(supplied).as_bytes(), digest(&configured).as_bytes()) {
        return Err(ApiFailure::unauthorized("Kode operator tidak valid"));
    }
    if KeyRing::from_env(env, "PLATFORM_MFA_KEYS")?.is_none() {
        legacy_mfa_key(env)?;
    }
    provision_account(
        db,
        &req.name,
        &req.email,
        &req.password,
        PlatformRole::PlatformOwner,
        true,
    )
    .await
}

pub async fn create_platform_user(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    req: CreatePlatformUserRequest,
) -> Result<PlatformEnrollmentInvitation, ApiFailure> {
    match (actor.role, req.role) {
        (_, PlatformRole::PlatformOwner) => {
            return Err(ApiFailure::forbidden(
                "Peran pemilik tidak dapat dibuat di sini",
            ))
        }
        (PlatformRole::PlatformOwner, _) => {}
        (PlatformRole::PlatformAdmin, role)
            if !matches!(
                role,
                PlatformRole::PlatformAdmin
                    | PlatformRole::SecurityAnalyst
                    | PlatformRole::FinanceAdmin
                    | PlatformRole::DevOpsEngineer
            ) => {}
        _ => {
            return Err(ApiFailure::forbidden(
                "Anda tidak memiliki izin untuk membuat akun dengan peran ini",
            ))
        }
    }
    provision_account(db, &req.name, &req.email, &req.password, req.role, false).await
}

#[derive(Deserialize)]
struct AuthAccount {
    id: String,
    name: String,
    email: String,
    role: String,
    password_hash: String,
    enrollment_hash: Option<String>,
    enrollment_expires_at: Option<i64>,
    pending_totp: Option<String>,
    pending_totp_expires_at: Option<i64>,
    totp_secret: Option<String>,
    last_totp_step: i64,
}

async fn charge_attempt(db: &D1Database, account_id: &str) -> Result<(), ApiFailure> {
    let window = Utc::now().timestamp().div_euclid(300);
    let charged = db
        .prepare(
            "UPDATE platform_users
          SET auth_attempts = CASE WHEN auth_window = ?1 THEN auth_attempts + 1 ELSE 1 END,
              auth_window = ?1
          WHERE id = ?2 AND active = 1 AND (auth_window <> ?1 OR auth_attempts < 12)
          RETURNING id",
        )
        .bind(&[n(window), s(account_id)])?
        .first::<String>(Some("id"))
        .await?;
    charged.ok_or_else(|| ApiFailure {
        status: 429,
        code: "RATE_LIMITED",
        message: "Terlalu banyak percobaan. Coba lagi beberapa menit.".into(),
    })?;
    Ok(())
}

#[derive(Deserialize)]
pub struct PasswordCredentials {
    email: String,
    password: String,
}

async fn check_password(
    db: &D1Database,
    credentials: PasswordCredentials,
) -> Result<AuthAccount, ApiFailure> {
    let denied = || ApiFailure::unauthorized("Kredensial platform tidak valid");
    if credentials.email.len() > 254 || credentials.password.len() > 1024 {
        return Err(denied());
    }
    let account = db
        .prepare(
            "SELECT id, name, email, role, password_hash, enrollment_hash, enrollment_expires_at,
                         pending_totp, pending_totp_expires_at, totp_secret, last_totp_step
                  FROM platform_users WHERE email = ?1 AND active = 1",
        )
        .bind(&[s(&credentials.email.trim().to_lowercase())])?
        .first::<AuthAccount>(None)
        .await?
        .ok_or_else(denied)?;
    charge_attempt(db, &account.id).await?;
    if !verify_password_edge(&credentials.password, &account.password_hash)
        .await
        .unwrap_or(false)
    {
        return Err(denied());
    }
    Ok(account)
}

fn base32(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut result = String::new();
    let mut buffer = 0_u16;
    let mut bits = 0;
    for &byte in bytes {
        buffer = (buffer << 8) | u16::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            result.push(ALPHABET[((buffer >> bits) & 31) as usize] as char);
        }
    }
    if bits != 0 {
        result.push(ALPHABET[((buffer << (5 - bits)) & 31) as usize] as char);
    }
    result
}

fn matching_totp(seed: &[u8], supplied: &str, last_step: i64) -> Option<i64> {
    if supplied.len() != 6 || !supplied.bytes().all(|value| value.is_ascii_digit()) {
        return None;
    }
    let current = Utc::now().timestamp().div_euclid(30);
    [current, current - 1, current + 1]
        .into_iter()
        .filter(|step| *step > last_step)
        .find(|step| {
            let mut mac = Hmac::<Sha1>::new_from_slice(seed).expect("HMAC accepts any key size");
            mac.update(&step.to_be_bytes());
            let signature = mac.finalize().into_bytes();
            let offset = usize::from(signature[19] & 15);
            let value = u32::from_be_bytes(signature[offset..offset + 4].try_into().unwrap());
            let expected = format!("{:06}", (value & 0x7fff_ffff) % 1_000_000);
            constant_time_eq(expected.as_bytes(), supplied.as_bytes())
        })
}

async fn encrypt_totp(env: &Env, id: &str, seed: &[u8; 20]) -> Result<String, ApiFailure> {
    if let Some(keys) = KeyRing::from_env(env, "PLATFORM_MFA_KEYS")? {
        let (kid, key) = keys.active();
        return encrypt_totp_with_key(id, seed, Some(kid), key).await;
    }
    encrypt_totp_with_key(id, seed, None, &legacy_mfa_key(env)?).await
}

async fn encrypt_totp_with_key(
    id: &str,
    seed: &[u8],
    kid: Option<&str>,
    key: &[u8; 32],
) -> Result<String, ApiFailure> {
    let iv = random::<12>()?;
    let aad = kid.map(|kid| format!("new-system-pos/platform-totp/v2:{id}:{kid}"));
    let cipher = encrypt_or_decrypt_secret(true, key, &iv, aad.as_deref().unwrap_or(id), seed)
        .await
        .map_err(ApiFailure::internal)?;
    let body = URL_SAFE_NO_PAD.encode([iv.as_slice(), &cipher].concat());
    Ok(match kid {
        Some(kid) => format!("v2.{kid}.{body}"),
        None => body,
    })
}

async fn decrypt_totp(env: &Env, id: &str, encoded: &str) -> Result<Vec<u8>, ApiFailure> {
    let (key, aad, body) = if let Some(versioned) = encoded.strip_prefix("v2.") {
        let (kid, body) = versioned
            .split_once('.')
            .ok_or_else(|| ApiFailure::internal("Rahasia MFA rusak"))?;
        let key = KeyRing::from_env(env, "PLATFORM_MFA_KEYS")?
            .and_then(|keys| keys.get(kid).copied())
            .ok_or_else(|| ApiFailure::internal("Kunci MFA sebelumnya belum tersedia"))?;
        (
            key,
            format!("new-system-pos/platform-totp/v2:{id}:{kid}"),
            body,
        )
    } else {
        (legacy_mfa_key(env)?, id.to_owned(), encoded)
    };
    let stored = URL_SAFE_NO_PAD
        .decode(body)
        .ok()
        .filter(|data| data.len() == 48)
        .ok_or_else(|| ApiFailure::internal("Rahasia MFA rusak"))?;
    let (iv, ciphertext) = stored.split_at(12);
    encrypt_or_decrypt_secret(false, &key, iv, &aad, ciphertext)
        .await
        .map_err(ApiFailure::internal)
}

#[derive(Deserialize)]
pub struct EnrollmentRequest {
    #[serde(flatten)]
    credentials: PasswordCredentials,
    enrollment_code: String,
    totp_code: Option<String>,
}

pub async fn enroll(
    db: &D1Database,
    env: &Env,
    req: EnrollmentRequest,
) -> Result<serde_json::Value, ApiFailure> {
    let account = check_password(db, req.credentials).await?;
    let hash = digest(&req.enrollment_code);
    let now = Utc::now().timestamp();
    if account.totp_secret.is_some()
        || account.enrollment_expires_at.unwrap_or_default() <= now
        || !account
            .enrollment_hash
            .as_deref()
            .is_some_and(|stored| constant_time_eq(stored.as_bytes(), hash.as_bytes()))
    {
        return Err(ApiFailure::unauthorized(
            "Kode penyiapan tidak valid atau sudah kedaluwarsa",
        ));
    }
    if let Some(code) = req.totp_code {
        let pending = account
            .pending_totp
            .as_deref()
            .filter(|_| account.pending_totp_expires_at.unwrap_or_default() > now)
            .ok_or_else(|| ApiFailure::bad_request("Mulai ulang penyiapan autentikator"))?;
        let seed = decrypt_totp(env, &account.id, pending).await?;
        let step = matching_totp(&seed, &code, -1)
            .ok_or_else(|| ApiFailure::unauthorized("Kode autentikator tidak valid"))?;
        let recovery_codes = (0..8).map(|_| new_code()).collect::<Result<Vec<_>, _>>()?;
        let recovery_hashes: Vec<_> = recovery_codes.iter().map(|value| digest(value)).collect();
        let hashes = serde_json::to_string(&recovery_hashes)
            .map_err(|_| ApiFailure::internal("Gagal menyimpan kode pemulihan"))?;
        let changed = db.prepare("UPDATE platform_users SET totp_secret = pending_totp,
            pending_totp = NULL, pending_totp_expires_at = NULL, enrollment_hash = NULL,
            enrollment_expires_at = NULL, mfa_enrolled = 1, last_totp_step = ?1, recovery_hashes = ?2
            WHERE id = ?3 AND active = 1 AND enrollment_hash = ?4 AND totp_secret IS NULL
            AND pending_totp = ?5 AND enrollment_expires_at > ?6 AND pending_totp_expires_at > ?6
            RETURNING id")
            .bind(&[n(step), s(&hashes), s(&account.id), s(&hash), s(pending), n(now)])?
            .first::<String>(Some("id")).await?;
        if changed.is_none() {
            return Err(ApiFailure::conflict(
                "Penyiapan autentikator telah berubah. Mulai ulang penyiapan.",
            ));
        }
        return Ok(serde_json::json!({"enrolled": true, "recovery_codes": recovery_codes}));
    }
    let seed = random::<20>()?;
    let pending = encrypt_totp(env, &account.id, &seed).await?;
    let expires_at = now + 600;
    let changed = db.prepare("UPDATE platform_users SET pending_totp = ?1, pending_totp_expires_at = ?2
         WHERE id = ?3 AND active = 1 AND enrollment_hash = ?4 AND totp_secret IS NULL AND enrollment_expires_at > ?5
         RETURNING id")
        .bind(&[s(&pending), n(expires_at), s(&account.id), s(&hash), n(now)])?
        .first::<String>(Some("id")).await?;
    if changed.is_none() {
        return Err(ApiFailure::conflict("Penyiapan autentikator telah berubah"));
    }
    Ok(serde_json::json!({"secret_base32": base32(&seed), "expires_at": expires_at}))
}

#[derive(Deserialize)]
pub struct PlatformLoginRequest {
    #[serde(flatten)]
    credentials: PasswordCredentials,
    mfa_code: Option<String>,
}

#[derive(Serialize)]
pub struct PlatformAuthResponse {
    token: String,
    platform_user_id: String,
    name: String,
    email: String,
    role: PlatformRole,
    expires_at: String,
    recovery_required: bool,
}

async fn consume_totp(
    db: &D1Database,
    env: &Env,
    id: &str,
    encrypted: &str,
    last_step: i64,
    code: &str,
    rotate_on_success: bool,
) -> Result<Option<String>, ApiFailure> {
    let invalid = || ApiFailure::unauthorized("Kode autentikator tidak valid atau sudah dipakai");
    let seed = decrypt_totp(env, id, encrypted).await?;
    let step = matching_totp(&seed, code, last_step).ok_or_else(invalid)?;
    let rewritten = if rotate_on_success {
        match KeyRing::from_env(env, "PLATFORM_MFA_KEYS")? {
            Some(keys) => {
                let (kid, key) = keys.active();
                let current_kid = encrypted
                    .strip_prefix("v2.")
                    .and_then(|value| value.split_once('.'))
                    .map(|(key_id, _)| key_id);
                if current_kid == Some(kid) {
                    None
                } else {
                    Some(encrypt_totp_with_key(id, &seed, Some(kid), key).await?)
                }
            }
            None => None,
        }
    } else {
        None
    };
    let updated = db
        .prepare(
            "UPDATE platform_users SET last_totp_step = ?1, totp_secret = COALESCE(?4, totp_secret)
        WHERE id = ?2 AND active = 1 AND totp_secret = ?3 AND last_totp_step < ?1 RETURNING id",
        )
        .bind(&[
            n(step),
            s(id),
            s(encrypted),
            rewritten.as_deref().map(s).unwrap_or(JsValue::NULL),
        ])?
        .first::<String>(Some("id"))
        .await?;
    updated.ok_or_else(invalid)?;
    Ok(rewritten)
}

pub async fn login_platform_user(
    db: &D1Database,
    env: &Env,
    req: PlatformLoginRequest,
    secret: &[u8],
) -> Result<PlatformAuthResponse, ApiFailure> {
    let account = check_password(db, req.credentials).await?;
    let Some(encrypted) = account.totp_secret.as_deref() else {
        return Err(ApiFailure {
            status: 403,
            code: "MFA_ENROLLMENT_REQUIRED",
            message: "Siapkan aplikasi autentikator dengan kode dari pengelola platform.".into(),
        });
    };
    let code = req.mfa_code.as_deref().map(str::trim).ok_or_else(|| {
        ApiFailure::unauthorized("Masukkan kode autentikator atau kode pemulihan")
    })?;
    let (method, rewritten) = if code.len() == 32 {
        let updated = db
            .prepare(
                "UPDATE platform_users SET recovery_hashes =
            (SELECT json_group_array(value) FROM json_each(recovery_hashes) WHERE value <> ?1)
            WHERE id = ?2 AND active = 1 AND totp_secret = ?3
            AND EXISTS (SELECT 1 FROM json_each(recovery_hashes) WHERE value = ?1) RETURNING id",
            )
            .bind(&[s(&digest(code)), s(&account.id), s(encrypted)])?
            .first::<String>(Some("id"))
            .await?;
        updated.ok_or_else(|| {
            ApiFailure::unauthorized("Kode pemulihan tidak valid atau sudah dipakai")
        })?;
        ("recovery", None)
    } else {
        let rewritten = consume_totp(
            db,
            env,
            &account.id,
            encrypted,
            account.last_totp_step,
            code,
            true,
        )
        .await?;
        ("totp", rewritten)
    };
    let role = PlatformRole::parse(&account.role)
        .ok_or_else(|| ApiFailure::unauthorized("Peran platform tidak dikenal"))?;
    let now = Utc::now();
    let expires = now
        + if method == "totp" {
            Duration::hours(8)
        } else {
            Duration::minutes(10)
        };
    let claims = PlatformSessionClaims {
        domain: "newsystem_pos_platform_admin".into(),
        jti: new_uuid_v7(),
        platform_user_id: account.id,
        email: account.email,
        name: account.name,
        role,
        iat: now.timestamp(),
        exp: expires.timestamp(),
    };
    let token = sign_platform_token(&claims, secret)
        .map_err(|_| ApiFailure::internal("Gagal membuat sesi platform"))?;
    let expiry = expires.to_rfc3339();
    let inserted = db.prepare("INSERT INTO platform_sessions
        (id, platform_user_id, expires_at, created_at, mfa_method, step_up_at)
        SELECT ?1, id, ?2, ?3, ?4, CASE WHEN ?4 = 'totp' THEN ?5 END FROM platform_users
        WHERE id = ?6 AND active = 1 AND role = ?7 AND totp_secret = ?8 AND password_hash = ?9 RETURNING id")
        .bind(&[s(&claims.jti), s(&expiry), s(&now.to_rfc3339()), s(method), n(now.timestamp()),
            s(&claims.platform_user_id), s(role.as_str()), s(rewritten.as_deref().unwrap_or(encrypted)), s(&account.password_hash)])?
        .first::<String>(Some("id")).await?;
    if inserted.is_none() {
        return Err(ApiFailure::unauthorized(
            "Akun platform telah berubah. Silakan masuk kembali.",
        ));
    }
    Ok(PlatformAuthResponse {
        token,
        platform_user_id: claims.platform_user_id,
        name: claims.name,
        email: claims.email,
        role,
        expires_at: expiry,
        recovery_required: method == "recovery",
    })
}

#[derive(Deserialize)]
struct Session {
    role: String,
    mfa_method: String,
    step_up_at: Option<i64>,
}

pub struct PlatformActor {
    pub claims: PlatformSessionClaims,
    session: Session,
}

impl PlatformActor {
    pub fn authorize_route(&self, path: &str, method: worker::Method) -> Result<(), ApiFailure> {
        if self.session.mfa_method == "recovery" {
            return Err(ApiFailure::forbidden(
                "Selesaikan pemulihan autentikator sebelum membuka ruang kerja",
            ));
        }
        let sensitive = path.starts_with("/api/v1/platform/transactions")
            || path.starts_with("/api/v1/platform/partnership/")
            || path.starts_with("/api/v1/platform/support/")
            || path.starts_with("/api/v1/platform/academy/")
            || path == "/api/v1/platform/audit-logs"
            || (method != worker::Method::Get && path != "/api/v1/content");
        if sensitive
            && self.session.step_up_at.unwrap_or_default()
                < Utc::now().timestamp() - STEP_UP_SECONDS
        {
            return Err(ApiFailure {
                status: 403,
                code: "STEP_UP_REQUIRED",
                message: "Masukkan kode autentikator baru untuk melanjutkan.".into(),
            });
        }
        Ok(())
    }
}

pub async fn authenticate_platform(
    db: &D1Database,
    req: &Request,
    secret: &[u8],
) -> Result<PlatformActor, ApiFailure> {
    let raw = req
        .headers()
        .get("Authorization")
        .ok()
        .flatten()
        .and_then(|header| {
            header
                .strip_prefix("Bearer ")
                .map(|value| value.trim().to_string())
        })
        .ok_or_else(|| ApiFailure::unauthorized("Sesi platform diperlukan"))?;
    let now = Utc::now();
    let claims = verify_platform_token(&raw, secret, now.timestamp())
        .map_err(|_| ApiFailure::unauthorized("Sesi platform tidak valid atau kedaluwarsa"))?;
    let session = db
        .prepare(
            "SELECT pu.role, ps.mfa_method, ps.step_up_at FROM platform_sessions ps
        JOIN platform_users pu ON pu.id = ps.platform_user_id
        WHERE ps.id = ?1 AND pu.id = ?2 AND pu.active = 1 AND ps.revoked_at IS NULL
        AND ps.mfa_method IS NOT NULL AND unixepoch(ps.expires_at) > ?3",
        )
        .bind(&[
            s(&claims.jti),
            s(&claims.platform_user_id),
            n(now.timestamp()),
        ])?
        .first::<Session>(None)
        .await?
        .filter(|session| session.role == claims.role.as_str())
        .ok_or_else(|| {
            ApiFailure::unauthorized("Sesi platform kedaluwarsa, dicabut, atau peran telah berubah")
        })?;
    Ok(PlatformActor { claims, session })
}

#[derive(Deserialize)]
pub struct StepUpRequest {
    totp_code: String,
}

pub async fn step_up(
    db: &D1Database,
    env: &Env,
    actor: &PlatformActor,
    req: StepUpRequest,
) -> Result<(), ApiFailure> {
    #[derive(Deserialize)]
    struct Factor {
        totp_secret: String,
        last_totp_step: i64,
    }
    if actor.session.mfa_method != "totp" {
        return Err(ApiFailure::forbidden(
            "Selesaikan pemulihan autentikator terlebih dahulu",
        ));
    }
    let id = &actor.claims.platform_user_id;
    charge_attempt(db, id).await?;
    let factor = db
        .prepare(
            "SELECT totp_secret, last_totp_step FROM platform_users
        WHERE id = ?1 AND active = 1 AND totp_secret IS NOT NULL",
        )
        .bind(&[s(id)])?
        .first::<Factor>(None)
        .await?
        .ok_or_else(|| ApiFailure::unauthorized("Autentikator belum tersedia"))?;
    consume_totp(
        db,
        env,
        id,
        &factor.totp_secret,
        factor.last_totp_step,
        req.totp_code.trim(),
        false,
    )
    .await?;
    let updated = db
        .prepare(
            "UPDATE platform_sessions SET step_up_at = ?1 WHERE id = ?2
        AND revoked_at IS NULL AND unixepoch(expires_at) > ?1 RETURNING id",
        )
        .bind(&[n(Utc::now().timestamp()), s(&actor.claims.jti)])?
        .first::<String>(Some("id"))
        .await?;
    updated.ok_or_else(|| ApiFailure::unauthorized("Sesi platform telah berakhir"))?;
    Ok(())
}

pub async fn revoke_session(db: &D1Database, actor: &PlatformActor) -> Result<(), ApiFailure> {
    db.prepare("UPDATE platform_sessions SET revoked_at = ?1 WHERE id = ?2 AND revoked_at IS NULL")
        .bind(&[s(&now_utc_rfc3339()), s(&actor.claims.jti)])?
        .run()
        .await?;
    Ok(())
}

pub async fn recover(
    db: &D1Database,
    actor: &PlatformActor,
) -> Result<serde_json::Value, ApiFailure> {
    if actor.session.mfa_method != "recovery" {
        return Err(ApiFailure::forbidden(
            "Gunakan kata sandi dan kode pemulihan untuk mengatur ulang autentikator",
        ));
    }
    let code = new_code()?;
    let now = Utc::now().timestamp();
    let expiry = now + ENROLLMENT_SECONDS;
    let updated = db
        .prepare(
            "UPDATE platform_users SET totp_secret = NULL, last_totp_step = -1,
        recovery_hashes = '[]', mfa_enrolled = 0, enrollment_hash = ?1, enrollment_expires_at = ?2
        WHERE id = ?3 AND active = 1 AND totp_secret IS NOT NULL
          AND EXISTS (SELECT 1 FROM platform_sessions WHERE id = ?4 AND revoked_at IS NULL
              AND mfa_method = 'recovery' AND unixepoch(expires_at) > ?5)
        RETURNING id",
        )
        .bind(&[
            s(&digest(&code)),
            n(expiry),
            s(&actor.claims.platform_user_id),
            s(&actor.claims.jti),
            n(now),
        ])?
        .first::<String>(Some("id"))
        .await?;
    updated.ok_or_else(|| ApiFailure::unauthorized("Sesi pemulihan tidak aktif"))?;
    Ok(serde_json::json!({"enrollment_code": code, "enrollment_expires_at": expiry}))
}
