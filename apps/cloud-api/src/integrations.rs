//! Outlet-scoped registered applications and isolated PKCE/bearer credentials.
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chrono::Utc;
use newsystem_pos_mcp_tools::verify_pkce_s256;
use newsystem_pos_security::{random_bytes, SessionClaims};
use newsystem_pos_shared_types::{new_uuid_v7, now_utc_rfc3339, Permission, Role};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use wasm_bindgen::JsValue;
use worker::{D1Database, Method, Url};

use crate::db::ApiFailure;

const ACCESS_SECONDS: i64 = 900;
const REFRESH_SECONDS: i64 = 30 * 86_400;
const REQUESTS_PER_MINUTE: i64 = 30;
const REQUESTS_PER_DAY: i64 = 500;

pub const ACCESS_PREFIX: &str = "nspi_at_";

fn s(value: &str) -> JsValue {
    JsValue::from_str(value)
}
fn n(value: i64) -> JsValue {
    JsValue::from_f64(value as f64)
}
fn hash(value: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(value.as_bytes()))
}

fn new_credential(prefix: &str) -> Result<String, ApiFailure> {
    let bytes = random_bytes::<32>()
        .map_err(|_| ApiFailure::internal("Kredensial integrasi tidak tersedia"))?;
    Ok(format!("{prefix}{}", URL_SAFE_NO_PAD.encode(bytes)))
}

fn permission(scope: &str) -> Option<Permission> {
    match scope {
        "sales:read" => Some(Permission::SalesRead),
        "products:read" => Some(Permission::CatalogRead),
        "products:write" => Some(Permission::CatalogWrite),
        "inventory:read" => Some(Permission::InventoryRead),
        "finance:read" => Some(Permission::FinanceRead),
        "reports:read" => Some(Permission::ReportsRead),
        "webhooks:manage" => Some(Permission::DeviceManage),
        _ => None,
    }
}

fn required_scope(method: &Method, path: &str) -> Option<&'static str> {
    match (method, path) {
        (&Method::Get, "/api/v1/sales") => Some("sales:read"),
        (&Method::Get, path)
            if path
                .strip_prefix("/api/v1/sales/")
                .is_some_and(|id| !id.is_empty() && !id.contains('/')) =>
        {
            Some("sales:read")
        }
        (&Method::Get, "/api/v1/catalog/products") => Some("products:read"),
        (&Method::Post, "/api/v1/catalog/products") => Some("products:write"),
        (&Method::Get, "/api/v1/inventory/summary" | "/api/v1/inventory/ledger") => {
            Some("inventory:read")
        }
        (&Method::Get, path)
            if path
                .strip_prefix("/api/v1/inventory/products/")
                .is_some_and(|id| !id.is_empty() && !id.contains('/')) =>
        {
            Some("inventory:read")
        }
        (&Method::Get, "/api/v1/finance/journals") => Some("finance:read"),
        (&Method::Get, "/api/v1/reports/summary") => Some("reports:read"),
        (&Method::Post, "/api/v1/webhooks") => Some("webhooks:manage"),
        (&Method::Get | &Method::Post, path) if path.starts_with("/api/v1/webhooks/") => {
            Some("webhooks:manage")
        }
        _ => None,
    }
}

fn validate_scopes(scopes: &str, role: Role) -> Result<String, ApiFailure> {
    let mut requested: Vec<_> = scopes.split_ascii_whitespace().collect();
    requested.sort_unstable();
    requested.dedup();
    if requested.is_empty()
        || requested
            .iter()
            .any(|scope| !permission(scope).is_some_and(|required| role.has_permission(required)))
    {
        return Err(ApiFailure::forbidden(
            "Izin integrasi tidak tersedia untuk akun ini",
        ));
    }
    Ok(requested.join(" "))
}

fn require_manager(claims: &SessionClaims) -> Result<(), ApiFailure> {
    if !matches!(claims.role, Role::Owner | Role::Admin) {
        return Err(ApiFailure::forbidden(
            "Pengelola usaha harus menyetujui integrasi cabang",
        ));
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct RegisterAppRequest {
    display_name: String,
    redirect_uri: String,
    scope: String,
}

#[derive(Deserialize, Serialize)]
pub struct App {
    id: String,
    display_name: String,
    redirect_uri: String,
    allowed_scopes: String,
    created_at: String,
    revoked_at: Option<String>,
}

pub async fn register_app(
    db: &D1Database,
    claims: &SessionClaims,
    request: RegisterAppRequest,
) -> Result<App, ApiFailure> {
    require_manager(claims)?;
    let scope = validate_scopes(&request.scope, claims.role)?;
    let redirect = Url::parse(&request.redirect_uri)
        .map_err(|_| ApiFailure::bad_request("Alamat callback aplikasi tidak valid"))?;
    if redirect.scheme() != "https"
        || redirect.host_str().is_none()
        || redirect.password().is_some()
        || !redirect.username().is_empty()
        || redirect.fragment().is_some()
        || redirect.query().is_some()
        || request.redirect_uri.len() > 512
        || !(1..=80).contains(&request.display_name.trim().chars().count())
    {
        return Err(ApiFailure::bad_request(
            "Isi nama aplikasi dan alamat HTTPS callback tanpa query atau fragmen",
        ));
    }
    let app = App {
        id: new_uuid_v7(),
        display_name: request.display_name.trim().into(),
        redirect_uri: request.redirect_uri,
        allowed_scopes: scope,
        created_at: now_utc_rfc3339(),
        revoked_at: None,
    };
    db.prepare("INSERT INTO integration_apps
        (id, merchant_id, outlet_id, display_name, redirect_uri, allowed_scopes, created_by, created_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)")
        .bind(&[s(&app.id), s(&claims.merchant_id), s(&claims.outlet_id), s(&app.display_name),
            s(&app.redirect_uri), s(&app.allowed_scopes), s(&claims.user_id), s(&app.created_at)])?
        .run().await?;
    Ok(app)
}

pub async fn list_apps(db: &D1Database, claims: &SessionClaims) -> Result<Vec<App>, ApiFailure> {
    require_manager(claims)?;
    Ok(db.prepare("SELECT id, display_name, redirect_uri, allowed_scopes, created_at, revoked_at
        FROM integration_apps WHERE merchant_id = ?1 AND outlet_id = ?2 ORDER BY created_at DESC LIMIT 100")
        .bind(&[s(&claims.merchant_id), s(&claims.outlet_id)])?.all().await?.results::<App>()?)
}

pub async fn get_app(db: &D1Database, claims: &SessionClaims, id: &str) -> Result<App, ApiFailure> {
    require_manager(claims)?;
    db.prepare("SELECT id, display_name, redirect_uri, allowed_scopes, created_at, revoked_at
        FROM integration_apps WHERE id = ?1 AND merchant_id = ?2 AND outlet_id = ?3 AND revoked_at IS NULL")
        .bind(&[s(id), s(&claims.merchant_id), s(&claims.outlet_id)])?
        .first::<App>(None).await?.ok_or_else(|| ApiFailure::not_found("Aplikasi integrasi tidak ditemukan di cabang ini"))
}

pub async fn revoke_app(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
) -> Result<(), ApiFailure> {
    require_manager(claims)?;
    let updated = db
        .prepare(
            "UPDATE integration_apps SET revoked_at = COALESCE(revoked_at, ?1)
        WHERE id = ?2 AND merchant_id = ?3 AND outlet_id = ?4 RETURNING id",
        )
        .bind(&[
            s(&now_utc_rfc3339()),
            s(id),
            s(&claims.merchant_id),
            s(&claims.outlet_id),
        ])?
        .first::<String>(Some("id"))
        .await?;
    updated.ok_or_else(|| ApiFailure::not_found("Aplikasi integrasi tidak ditemukan"))?;
    Ok(())
}

#[derive(Deserialize)]
pub struct AuthorizeRequest {
    client_id: String,
    redirect_uri: String,
    response_type: String,
    code_challenge: String,
    code_challenge_method: String,
    scope: String,
    state: String,
}

pub async fn authorize(
    db: &D1Database,
    claims: &SessionClaims,
    request: AuthorizeRequest,
) -> Result<serde_json::Value, ApiFailure> {
    require_manager(claims)?;
    let valid_challenge = URL_SAFE_NO_PAD
        .decode(&request.code_challenge)
        .is_ok_and(|bytes| bytes.len() == 32);
    if request.response_type != "code"
        || request.code_challenge_method != "S256"
        || !valid_challenge
        || !(16..=256).contains(&request.state.len())
    {
        return Err(ApiFailure::bad_request(
            "Integrasi membutuhkan PKCE S256 dan state yang valid",
        ));
    }
    let app = get_app(db, claims, &request.client_id).await?;
    let scopes = validate_scopes(&request.scope, claims.role)?;
    if app.redirect_uri != request.redirect_uri
        || scopes.split_ascii_whitespace().any(|scope| {
            !app.allowed_scopes
                .split_ascii_whitespace()
                .any(|allowed| allowed == scope)
        })
    {
        return Err(ApiFailure::forbidden(
            "Alamat callback atau izin tidak sesuai dengan pendaftaran aplikasi",
        ));
    }
    let grant_id = new_uuid_v7();
    let code = new_credential("nspi_code_")?;
    let now = Utc::now().timestamp();
    db.prepare("INSERT INTO integration_grants
        (id, app_id, authorizer_id, device_id, scopes, code_hash, challenge, code_expires, created_at)
        SELECT ?1, id, ?2, ?3, ?4, ?5, ?6, ?7, ?8 FROM integration_apps
        WHERE id = ?9 AND revoked_at IS NULL RETURNING id")
        .bind(&[s(&grant_id), s(&claims.user_id), s(&claims.device_id), s(&scopes), s(&hash(&code)),
            s(&request.code_challenge), n(now + 180), s(&now_utc_rfc3339()), s(&app.id)])?
        .first::<String>(Some("id")).await?
        .ok_or_else(|| ApiFailure::forbidden("Aplikasi integrasi sudah dicabut"))?;
    Ok(
        serde_json::json!({"code": code, "state": request.state, "redirect_uri": app.redirect_uri,
        "expires_in": 180, "scope": scopes}),
    )
}

#[derive(Deserialize)]
pub struct TokenRequest {
    grant_type: String,
    client_id: String,
    code: Option<String>,
    redirect_uri: Option<String>,
    code_verifier: Option<String>,
    refresh_token: Option<String>,
}

#[derive(Serialize)]
pub struct TokenResponse {
    access_token: String,
    refresh_token: String,
    token_type: &'static str,
    scope: String,
    expires_in: i64,
}

pub async fn exchange(db: &D1Database, request: TokenRequest) -> Result<TokenResponse, ApiFailure> {
    let now = Utc::now().timestamp();
    let invalid = || ApiFailure::bad_request("Kode otorisasi atau token penyegaran tidak valid");
    let access = new_credential(ACCESS_PREFIX)?;
    let refresh = new_credential("nspi_rt_")?;
    let access_hash = hash(&access);
    let refresh_hash = hash(&refresh);
    let scope = match request.grant_type.as_str() {
        "authorization_code" => {
            let code = request.code.as_deref().filter(|value| value.len() <= 96).ok_or_else(invalid)?;
            let redirect = request.redirect_uri.as_deref().ok_or_else(invalid)?;
            let verifier = request.code_verifier.as_deref().filter(|value| (43..=128).contains(&value.len())
                && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-._~".contains(&byte)))
                .ok_or_else(invalid)?;
            let code_hash = hash(code);
            let challenge = db.prepare("SELECT g.challenge FROM integration_grants g JOIN integration_apps a ON a.id = g.app_id
                WHERE g.code_hash = ?1 AND a.id = ?2 AND a.redirect_uri = ?3 AND g.code_expires > ?4
                AND g.revoked_at IS NULL AND a.revoked_at IS NULL")
                .bind(&[s(&code_hash), s(&request.client_id), s(redirect), n(now)])?
                .first::<String>(Some("challenge")).await?.ok_or_else(invalid)?;
            verify_pkce_s256(verifier, &challenge).map_err(|_| invalid())?;
            db.prepare("UPDATE integration_grants SET access_hash = ?1, refresh_hash = ?2,
                access_expires = ?3, refresh_expires = ?4, connected_at = ?5, code_hash = NULL, challenge = NULL
                WHERE code_hash = ?6 AND code_expires > ?7 AND revoked_at IS NULL AND app_id IN
                    (SELECT id FROM integration_apps WHERE id = ?8 AND redirect_uri = ?9 AND revoked_at IS NULL)
                RETURNING scopes")
                .bind(&[s(&access_hash), s(&refresh_hash), n(now + ACCESS_SECONDS), n(now + REFRESH_SECONDS),
                    s(&now_utc_rfc3339()), s(&code_hash), n(now), s(&request.client_id), s(redirect)])?
                .first::<String>(Some("scopes")).await?
        }
        "refresh_token" => {
            let old = request.refresh_token.as_deref().filter(|value| value.len() <= 96).ok_or_else(invalid)?;
            db.prepare("UPDATE integration_grants SET access_hash = ?1, refresh_hash = ?2,
                access_expires = MIN(?3, refresh_expires)
                WHERE refresh_hash = ?4 AND refresh_expires > ?5 AND revoked_at IS NULL AND app_id IN
                    (SELECT id FROM integration_apps WHERE id = ?6 AND revoked_at IS NULL)
                RETURNING scopes")
                .bind(&[s(&access_hash), s(&refresh_hash), n(now + ACCESS_SECONDS), s(&hash(old)),
                    n(now + ACCESS_SECONDS), s(&request.client_id)])?
                .first::<String>(Some("scopes")).await?
        }
        _ => return Err(ApiFailure::bad_request("Jenis otorisasi integrasi tidak didukung")),
    }.ok_or_else(invalid)?;
    Ok(TokenResponse {
        access_token: access,
        refresh_token: refresh,
        token_type: "Bearer",
        scope,
        expires_in: ACCESS_SECONDS,
    })
}

#[derive(Deserialize, Serialize)]
pub struct Connection {
    id: String,
    app_id: String,
    scopes: String,
    connected_at: String,
    revoked_at: Option<String>,
    last_used_at: Option<String>,
}

pub async fn list_connections(
    db: &D1Database,
    claims: &SessionClaims,
) -> Result<Vec<Connection>, ApiFailure> {
    require_manager(claims)?;
    Ok(db
        .prepare(
            "SELECT g.id, g.app_id, g.scopes, g.connected_at,
        COALESCE(g.revoked_at, a.revoked_at) AS revoked_at, g.last_used_at
        FROM integration_grants g JOIN integration_apps a ON a.id = g.app_id
        WHERE a.merchant_id = ?1 AND a.outlet_id = ?2 AND g.connected_at IS NOT NULL
        ORDER BY g.connected_at DESC LIMIT 100",
        )
        .bind(&[s(&claims.merchant_id), s(&claims.outlet_id)])?
        .all()
        .await?
        .results::<Connection>()?)
}

pub async fn revoke_connection(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
) -> Result<(), ApiFailure> {
    require_manager(claims)?;
    let updated = db.prepare("UPDATE integration_grants SET revoked_at = COALESCE(revoked_at, ?1),
        access_hash = NULL, refresh_hash = NULL, code_hash = NULL, challenge = NULL
        WHERE id = ?2 AND app_id IN (SELECT id FROM integration_apps WHERE merchant_id = ?3 AND outlet_id = ?4)
        RETURNING id")
        .bind(&[s(&now_utc_rfc3339()), s(id), s(&claims.merchant_id), s(&claims.outlet_id)])?
        .first::<String>(Some("id")).await?;
    updated.ok_or_else(|| ApiFailure::not_found("Koneksi integrasi tidak ditemukan"))?;
    Ok(())
}

pub async fn authenticate(
    db: &D1Database,
    token: &str,
    method: &Method,
    path: &str,
    request_id: &str,
) -> Result<SessionClaims, ApiFailure> {
    #[derive(Deserialize)]
    struct Grant {
        id: String,
        app_id: String,
        merchant_id: String,
        outlet_id: String,
        authorizer_id: String,
        device_id: String,
        role: String,
        scopes: String,
        access_expires: i64,
    }
    let unauthorized =
        || ApiFailure::unauthorized("Token integrasi tidak valid, kedaluwarsa, atau telah dicabut");
    let scope = required_scope(method, path)
        .ok_or_else(|| ApiFailure::forbidden("Token integrasi tidak berlaku untuk operasi ini"))?;
    let now = Utc::now().timestamp();
    if token.len() != ACCESS_PREFIX.len() + 43 {
        return Err(unauthorized());
    }
    let hashed = hash(token);
    let grant = db.prepare("SELECT g.id, g.app_id, a.merchant_id, a.outlet_id, g.authorizer_id,
        g.device_id, u.role, g.scopes, g.access_expires
        FROM integration_grants g JOIN integration_apps a ON a.id = g.app_id
        JOIN users u ON u.id = g.authorizer_id AND u.merchant_id = a.merchant_id AND u.outlet_id = a.outlet_id
        JOIN devices d ON d.id = g.device_id AND d.user_id = u.id AND d.outlet_id = a.outlet_id AND d.merchant_id = a.merchant_id
        WHERE g.access_hash = ?1 AND g.access_expires > ?2
          AND g.revoked_at IS NULL AND a.revoked_at IS NULL AND u.active = 1 AND d.revoked_at IS NULL")
        .bind(&[s(&hashed), n(now)])?.first::<Grant>(None).await?.ok_or_else(unauthorized)?;
    let role = Role::parse(&grant.role)
        .filter(|role| matches!(role, Role::Owner | Role::Admin))
        .ok_or_else(unauthorized)?;
    if !grant
        .scopes
        .split_ascii_whitespace()
        .any(|allowed| allowed == scope)
        || !permission(scope).is_some_and(|required| role.has_permission(required))
    {
        return Err(ApiFailure::forbidden(
            "Izin integrasi tidak mencakup operasi ini",
        ));
    }
    let minute = now / 60;
    let day = now / 86_400;
    let results = db.batch(vec![
        db.prepare("UPDATE integration_grants SET
            minute_count = CASE WHEN minute_window = ?1 THEN minute_count + 1 ELSE 1 END,
            day_count = CASE WHEN day_window = ?2 THEN day_count + 1 ELSE 1 END,
            minute_window = ?1, day_window = ?2, last_used_at = ?3
            WHERE id = ?4 AND access_hash = ?5 AND revoked_at IS NULL AND access_expires > ?6
              AND EXISTS (SELECT 1 FROM integration_apps WHERE id = ?7 AND revoked_at IS NULL)
              AND (minute_window <> ?1 OR minute_count < ?8) AND (day_window <> ?2 OR day_count < ?9)
            RETURNING id")
            .bind(&[n(minute), n(day), s(&now_utc_rfc3339()), s(&grant.id), s(&hashed), n(now),
                s(&grant.app_id), n(REQUESTS_PER_MINUTE), n(REQUESTS_PER_DAY)])?,
        db.prepare("INSERT INTO audit_events (id, merchant_id, outlet_id, actor_user_id, device_id,
            action, entity_type, entity_id, details_json, created_at)
            SELECT ?1, ?2, ?3, ?4, ?5, 'INTEGRATION_API_ACCESS', 'integration_grant', ?6, ?7, ?8
            WHERE changes() = 1")
            .bind(&[s(&new_uuid_v7()), s(&grant.merchant_id), s(&grant.outlet_id), s(&grant.authorizer_id),
                s(&grant.device_id), s(&grant.id), s(&serde_json::json!({"request_id":request_id,"scope":scope,"method":method.to_string()}).to_string()), s(&now_utc_rfc3339())])?,
    ]).await?;
    if results[0].results::<serde_json::Value>()?.is_empty() {
        let current = db.prepare("SELECT CASE WHEN day_window = ?1 AND day_count >= ?2 THEN 1 ELSE 0 END AS daily
            FROM integration_grants g WHERE id = ?3 AND access_hash = ?4 AND revoked_at IS NULL AND access_expires > ?5
              AND EXISTS (SELECT 1 FROM integration_apps a WHERE a.id = g.app_id AND a.revoked_at IS NULL)")
            .bind(&[n(day), n(REQUESTS_PER_DAY), s(&grant.id), s(&hashed), n(now)])?
            .first::<i64>(Some("daily")).await?.ok_or_else(unauthorized)?;
        return Err(ApiFailure {
            status: 429,
            code: if current == 1 {
                "DAILY_QUOTA"
            } else {
                "RATE_LIMITED"
            },
            message: "Batas penggunaan integrasi telah tercapai".into(),
        });
    }
    Ok(SessionClaims {
        jti: grant.id,
        merchant_id: grant.merchant_id,
        outlet_id: grant.outlet_id,
        user_id: grant.authorizer_id,
        device_id: grant.device_id,
        role,
        iat: now,
        exp: grant.access_expires,
        offline_valid_until: 0,
        shard: None,
    })
}
