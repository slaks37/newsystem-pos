use crate::{
    content_media,
    db::{d1_i64, d1_opt_str, d1_str, ApiFailure},
    json_response,
};
use base64::{
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
    Engine,
};
use chrono::Utc;
use newsystem_pos_ecosystem::normalize_slug;
use newsystem_pos_mcp_tools::{hash_mcp_token, verify_pkce_s256, JsonRpcRequest, JsonRpcResponse};
use newsystem_pos_platform_intelligence::PlatformRole;
use newsystem_pos_security::{constant_time_eq, random_bytes};
use newsystem_pos_shared_types::new_uuid_v7;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use worker::{D1Database, Env, Method, Request, Response};

const PATH: &str = "/api/blog-mcp";
const SCOPE_DRAFT: &str = "blog:draft";
const SCOPE_PUBLISH: &str = "blog:publish";
const CHATGPT_CLIENT: &str = "new-system-blog";
const MUSE_CLIENT: &str = "new-system-blog-muse";
const MUSE_REDIRECT_URIS: [&str; 2] = [
    "https://agent.meta.ai/api/hatch/oauth/callback",
    "https://muse.ai/api/hatch/oauth/callback",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BlogClient {
    ChatGpt,
    Muse,
}

impl BlogClient {
    fn from_id(id: &str) -> Option<Self> {
        match id {
            CHATGPT_CLIENT => Some(Self::ChatGpt),
            MUSE_CLIENT => Some(Self::Muse),
            _ => None,
        }
    }
    fn id(self) -> &'static str {
        match self {
            Self::ChatGpt => CHATGPT_CLIENT,
            Self::Muse => MUSE_CLIENT,
        }
    }
    fn display_name(self) -> &'static str {
        match self {
            Self::ChatGpt => "ChatGPT",
            Self::Muse => "Muse",
        }
    }
}

/// Parse requested scopes. Empty means draft-only (backwards compatible).
/// ChatGPT can never hold blog:publish; Muse may hold draft and/or publish,
/// each additionally gated by the approving platform user's role.
fn parse_scopes(raw: &str, client: BlogClient) -> Option<Vec<String>> {
    let mut scopes: Vec<String> = Vec::new();
    for scope in raw.split_whitespace() {
        match scope {
            SCOPE_DRAFT => {}
            SCOPE_PUBLISH if client == BlogClient::Muse => {}
            _ => return None,
        }
        if !scopes.iter().any(|s| s == scope) {
            scopes.push(scope.to_owned());
        }
    }
    if scopes.is_empty() {
        scopes.push(SCOPE_DRAFT.into());
    }
    Some(scopes)
}

fn resource_is_valid(resource: &str, origin: &str) -> bool {
    resource.is_empty() || resource == format!("{origin}{PATH}")
}

fn muse_redirect(requested: &str) -> Option<url::Url> {
    MUSE_REDIRECT_URIS
        .contains(&requested)
        .then(|| url::Url::parse(requested).ok())
        .flatten()
}

/// Kill switch for the Muse client (authorize, token exchange, and every
/// outstanding Muse access token). Defaults to off; the operator enables it
/// explicitly with the BLOG_MCP_MUSE_ENABLED=true Worker var.
fn muse_enabled(env: &Env) -> bool {
    env.var("BLOG_MCP_MUSE_ENABLED")
        .is_ok_and(|v| v.to_string() == "true")
}

pub fn handles(path: &str) -> bool {
    path == PATH
        || path.starts_with("/api/blog-mcp/")
        || matches!(
            path,
            "/.well-known/oauth-protected-resource/api/blog-mcp"
                | "/.well-known/oauth-authorization-server/api/blog-mcp/oauth"
        )
}

fn invalid() -> ApiFailure {
    ApiFailure::bad_request("Permintaan editorial tidak valid")
}
fn denied() -> ApiFailure {
    ApiFailure::unauthorized("Hubungkan akses editorial New System POS")
}
fn value<'a>(fields: &'a HashMap<String, String>, key: &str) -> &'a str {
    fields.get(key).map(String::as_str).unwrap_or("")
}
fn secret(env: &Env, key: &str) -> Result<String, ApiFailure> {
    env.secret(key)
        .map(|s| s.to_string())
        .ok()
        .filter(|s| s.len() >= 32)
        .ok_or_else(|| ApiFailure::not_found("Koneksi editorial belum dikonfigurasi"))
}
fn random_token() -> Result<String, ApiFailure> {
    Ok(URL_SAFE_NO_PAD.encode(
        random_bytes::<32>().map_err(|_| ApiFailure::internal("Gagal membuat kredensial"))?,
    ))
}
fn matches_secret(given: &str, configured: &str) -> bool {
    constant_time_eq(
        hash_mcp_token(given).as_bytes(),
        hash_mcp_token(configured).as_bytes(),
    )
}
fn output(status: u16, v: &impl serde::Serialize) -> Result<Response, ApiFailure> {
    let res = json_response(status, v)?;
    res.headers().set("Cache-Control", "no-store")?;
    Ok(res)
}
fn ask_auth(origin: &str) -> Result<Response, ApiFailure> {
    let res = output(401, &json!({"error":"invalid_token"}))?;
    res.headers().set("WWW-Authenticate", &format!("Bearer resource_metadata=\"{origin}/.well-known/oauth-protected-resource/api/blog-mcp\", scope=\"{SCOPE_DRAFT} {SCOPE_PUBLISH}\""))?;
    Ok(res)
}

async fn fields(req: &mut Request) -> Result<HashMap<String, String>, ApiFailure> {
    let body = req.bytes().await?;
    if body.len() > 4096 {
        return Err(invalid());
    }
    Ok(url::form_urlencoded::parse(&body).into_owned().collect())
}

fn redirect_config(env: &Env) -> Result<url::Url, ApiFailure> {
    let redirect = env.var("BLOG_MCP_REDIRECT_URI")?.to_string();
    let uri = url::Url::parse(&redirect).map_err(|_| invalid())?;
    if uri.origin().ascii_serialization() != "https://chatgpt.com"
        || uri.fragment().is_some()
        || uri.query().is_some()
        || !(uri.path() == "/connector_platform_oauth_redirect"
            || uri.path().starts_with("/connector/oauth/"))
    {
        return Err(invalid());
    }
    Ok(uri)
}

struct AuthorizeParams {
    client: BlogClient,
    redirect: url::Url,
    challenge: String,
    state: String,
    scopes: Vec<String>,
}

fn validate_authorize_params(
    env: &Env,
    query: &HashMap<String, String>,
    origin: &str,
) -> Result<AuthorizeParams, ApiFailure> {
    let client = BlogClient::from_id(value(query, "client_id")).ok_or_else(invalid)?;
    let redirect = match client {
        BlogClient::ChatGpt => {
            let configured = redirect_config(env)?;
            if value(query, "redirect_uri") != configured.as_str() {
                return Err(invalid());
            }
            configured
        }
        BlogClient::Muse => {
            if !muse_enabled(env) {
                return Err(ApiFailure::not_found(
                    "Koneksi editorial Muse belum diaktifkan",
                ));
            }
            muse_redirect(value(query, "redirect_uri")).ok_or_else(invalid)?
        }
    };
    let scopes = parse_scopes(value(query, "scope"), client).ok_or_else(invalid)?;
    if value(query, "response_type") != "code"
        || value(query, "code_challenge_method") != "S256"
        || !resource_is_valid(value(query, "resource"), origin)
    {
        return Err(invalid());
    }
    let challenge = value(query, "code_challenge");
    let state = value(query, "state");
    if challenge.len() != 43
        || URL_SAFE_NO_PAD
            .decode(challenge)
            .map_or(true, |b| b.len() != 32)
        || state.len() > 1500
    {
        return Err(invalid());
    }
    Ok(AuthorizeParams {
        client,
        redirect,
        challenge: challenge.to_owned(),
        state: state.to_owned(),
        scopes,
    })
}

async fn insert_grant(
    db: &D1Database,
    params: &AuthorizeParams,
    platform_user_id: Option<&str>,
    issuer: &str,
) -> Result<String, ApiFailure> {
    let code = random_token()?;
    let now = Utc::now().timestamp();
    db.prepare("DELETE FROM blog_mcp_grants WHERE grant_expires<=?1 OR (access_hash IS NULL AND code_expires<=?1)")
        .bind(&[d1_i64(now)?])?.run().await?;
    db.prepare(
        "INSERT INTO blog_mcp_grants(code_hash,client_id,scopes,platform_user_id,challenge,redirect_uri,code_expires,grant_expires,created_at) \
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
    )
    .bind(&[
        d1_str(&hash_mcp_token(&code)),
        d1_str(params.client.id()),
        d1_str(&params.scopes.join(" ")),
        d1_opt_str(platform_user_id),
        d1_str(&params.challenge),
        d1_str(params.redirect.as_str()),
        d1_i64(now + 300)?,
        d1_i64(now + 90 * 86400)?,
        d1_i64(now)?,
    ])?
    .run()
    .await?;
    let mut redirect = params.redirect.clone();
    redirect
        .query_pairs_mut()
        .append_pair("code", &code)
        .append_pair("state", &params.state)
        .append_pair("iss", issuer);
    Ok(redirect.to_string())
}

fn muse_authorize_page(query: &HashMap<String, String>, scopes: &[String]) -> Result<Response, ApiFailure> {
    let params = json!({
        "client_id": value(query, "client_id"),
        "redirect_uri": value(query, "redirect_uri"),
        "response_type": value(query, "response_type"),
        "code_challenge": value(query, "code_challenge"),
        "code_challenge_method": value(query, "code_challenge_method"),
        "scope": scopes.join(" "),
        "state": value(query, "state"),
        "resource": value(query, "resource"),
    })
    .to_string()
    .replace("</script", "<\\/script");
    let scope_labels: Vec<&str> = scopes
        .iter()
        .map(|s| {
            if s == SCOPE_PUBLISH {
                "Menerbitkan dan menarik artikel blog, serta melampirkan video"
            } else {
                "Membaca daftar artikel dan membuat draf di Studio"
            }
        })
        .collect();
    let scope_html = scope_labels
        .iter()
        .map(|label| format!("<li>{label}</li>"))
        .collect::<String>();
    let html = format!(
        r#"<!doctype html><html lang="id"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Hubungkan Blog New System ke Muse</title>
<h1>Blog New System POS</h1>
<p>Masuk dengan akun platform (kata sandi + kode autentikator MFA) untuk
menyetujui koneksi Muse. Izin yang diminta:</p>
<ul>{scope_html}</ul>
<form id="login">
<label>Email <input required id="email" type="email" autocomplete="username"></label><br>
<label>Kata sandi <input required id="password" type="password" autocomplete="current-password"></label><br>
<label>Kode autentikator <input required id="mfa" inputmode="numeric" autocomplete="one-time-code"></label><br>
<button id="approve">Masuk dan izinkan Muse</button>
</form>
<p id="error" role="alert"></p>
<script>
const params = {params};
document.getElementById('login').addEventListener('submit', async (event) => {{
  event.preventDefault();
  const button = document.getElementById('approve');
  const error = document.getElementById('error');
  button.disabled = true; error.textContent = '';
  try {{
    const login = await fetch('/api/v1/platform/auth/login', {{
      method: 'POST', cache: 'no-store',
      headers: {{'Content-Type': 'application/json'}},
      body: JSON.stringify({{
        email: document.getElementById('email').value,
        password: document.getElementById('password').value,
        mfa_code: document.getElementById('mfa').value,
      }}),
    }});
    const session = await login.json();
    if (!login.ok) throw new Error(session.message || 'Gagal masuk');
    document.getElementById('password').value = '';
    // Bearer token stays in memory only; it is never stored.
    const approve = await fetch('/api/blog-mcp/oauth/approve', {{
      method: 'POST', cache: 'no-store',
      headers: {{'Content-Type': 'application/json', 'Authorization': 'Bearer ' + session.token}},
      body: JSON.stringify(params),
    }});
    const result = await approve.json();
    if (!approve.ok) throw new Error(result.message || 'Persetujuan gagal');
    location.replace(result.redirect_url);
  }} catch (reason) {{
    error.textContent = reason.message;
    button.disabled = false;
  }}
}});
</script></html>"#
    );
    let res = Response::from_html(html)?;
    for (k, v) in [
        ("Cache-Control", "no-store"),
        ("Referrer-Policy", "no-referrer"),
        (
            "Content-Security-Policy",
            "default-src 'none'; script-src 'unsafe-inline'; connect-src 'self'; form-action 'none'; frame-ancestors 'none'; base-uri 'none'",
        ),
    ] {
        res.headers().set(k, v)?;
    }
    Ok(res)
}

async fn authorize(
    req: &mut Request,
    env: &Env,
    db: &D1Database,
    issuer: &str,
    origin: &str,
) -> Result<Response, ApiFailure> {
    let query: HashMap<_, _> = req.url()?.query_pairs().into_owned().collect();
    let params = validate_authorize_params(env, &query, origin)?;
    match params.client {
        BlogClient::Muse => {
            if req.method() != Method::Get {
                return Err(invalid());
            }
            muse_authorize_page(&query, &params.scopes)
        }
        BlogClient::ChatGpt => {
            let pairing = secret(env, "BLOG_MCP_PAIRING_KEY")?;
            if req.method() == Method::Get {
                let res = Response::from_html("<!doctype html><html lang=id><meta charset=utf-8><meta name=viewport content='width=device-width,initial-scale=1'><title>Hubungkan Blog New System</title><h1>Blog New System POS</h1><p>Izinkan ChatGPT membaca daftar artikel dan membuat draf di Studio.</p><form method=post><label>Kunci penghubung <input required name=key type=password autocomplete=off></label><button>Hubungkan</button></form></html>")?;
                for (k, v) in [
                    ("Cache-Control", "no-store"),
                    ("Referrer-Policy", "no-referrer"),
                    (
                        "Content-Security-Policy",
                        "default-src 'none'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'",
                    ),
                ] {
                    res.headers().set(k, v)?;
                }
                return Ok(res);
            }
            if req.method() != Method::Post {
                return Err(invalid());
            }
            crate::platform_auth::limit_auth_source(env, req).await?;
            if !matches_secret(value(&fields(req).await?, "key"), &pairing) {
                return Err(denied());
            }
            let redirect = insert_grant(db, &params, None, issuer).await?;
            Ok(Response::redirect(
                worker::Url::parse(&redirect).map_err(|_| invalid())?,
            )?)
        }
    }
}

/// Muse consent approval: the authorize page logs the platform user in
/// (password + MFA, existing flow), keeps the Bearer token in memory, and
/// POSTs the OAuth parameters here. The grant is bound to that user, the
/// Muse client, and only the scopes their current role may hold.
async fn approve(
    req: &mut Request,
    env: &Env,
    db: &D1Database,
    issuer: &str,
    origin: &str,
) -> Result<Response, ApiFailure> {
    if !muse_enabled(env) {
        return Err(ApiFailure::not_found(
            "Koneksi editorial Muse belum diaktifkan",
        ));
    }
    crate::platform_auth::limit_auth_source(env, req).await?;
    let token_secret = crate::token_secret(env)?;
    let actor = crate::platform_auth::authenticate_platform(db, req, &token_secret).await?;
    let body = req.bytes().await?;
    if body.len() > 4096 {
        return Err(invalid());
    }
    let parsed: Value = serde_json::from_slice(&body).map_err(|_| invalid())?;
    let mut query = HashMap::new();
    for key in [
        "client_id",
        "redirect_uri",
        "response_type",
        "code_challenge",
        "code_challenge_method",
        "scope",
        "state",
        "resource",
    ] {
        query.insert(
            key.to_owned(),
            parsed[key].as_str().unwrap_or("").to_owned(),
        );
    }
    let params = validate_authorize_params(env, &query, origin)?;
    if params.client != BlogClient::Muse {
        return Err(invalid());
    }
    for scope in &params.scopes {
        let allowed = match scope.as_str() {
            SCOPE_DRAFT => content_media::role_can_create_draft(actor.claims.role),
            SCOPE_PUBLISH => content_media::role_can_publish(actor.claims.role),
            _ => false,
        };
        if !allowed {
            return Err(ApiFailure::forbidden(format!(
                "Peran Anda tidak boleh memberikan scope {scope}"
            )));
        }
    }
    let redirect_url = insert_grant(
        db,
        &params,
        Some(&actor.claims.platform_user_id),
        issuer,
    )
    .await?;
    output(200, &json!({"redirect_url": redirect_url}))
}

async fn exchange(
    req: &mut Request,
    env: &Env,
    db: &D1Database,
    origin: &str,
) -> Result<Response, ApiFailure> {
    let fields = fields(req).await?;
    if !resource_is_valid(value(&fields, "resource"), origin) {
        return output(400, &json!({"error":"invalid_target"}));
    }
    let basic = req
        .headers()
        .get("Authorization")?
        .and_then(|h| STANDARD.decode(h.strip_prefix("Basic ")?).ok())
        .and_then(|b| String::from_utf8(b).ok());
    let basic_credentials = basic.as_deref().and_then(|s| s.split_once(':'));
    let (id, key) =
        basic_credentials.unwrap_or((value(&fields, "client_id"), value(&fields, "client_secret")));
    let Some(client) = BlogClient::from_id(id) else {
        return output(401, &json!({"error":"invalid_client"}));
    };
    let form_client_id = value(&fields, "client_id");
    if !form_client_id.is_empty() && form_client_id != client.id() {
        return output(401, &json!({"error":"invalid_client"}));
    }
    match client {
        BlogClient::ChatGpt => {
            if !matches_secret(key, &secret(env, "BLOG_MCP_CLIENT_SECRET")?) {
                return output(401, &json!({"error":"invalid_client"}));
            }
        }
        BlogClient::Muse => {
            // Public PKCE client: no client secret in any form, and the kill
            // switch must be on. No pairing key is involved anymore; consent
            // was the platform login + MFA approval bound to a user.
            if basic_credentials.is_some() || !value(&fields, "client_secret").is_empty() {
                return output(401, &json!({"error":"invalid_client"}));
            }
            if !muse_enabled(env) {
                return output(401, &json!({"error":"invalid_client"}));
            }
        }
    }
    let now = Utc::now().timestamp();
    let access = random_token()?;
    let refresh = random_token()?;
    let auth_hash = d1_str(&hash_mcp_token(&access));
    let refresh_hash = d1_str(&hash_mcp_token(&refresh));
    let valid = d1_i64(now + 3600)?;
    let ts = d1_i64(now)?;
    let client_id = d1_str(client.id());
    let scopes = match value(&fields, "grant_type") {
        "authorization_code" => {
            let code = d1_str(&hash_mcp_token(value(&fields, "code")));
            let redirect = d1_str(value(&fields, "redirect_uri"));
            let challenge = db.prepare("SELECT challenge FROM blog_mcp_grants WHERE code_hash=?1 AND client_id=?2 AND redirect_uri=?3 AND code_expires>?4 AND access_hash IS NULL AND revoked_at IS NULL")
                .bind(&[code.clone(), client_id.clone(), redirect.clone(), ts.clone()])?.first::<String>(Some("challenge")).await?;
            if !challenge.is_some_and(|c| verify_pkce_s256(value(&fields, "code_verifier"), &c).is_ok()) {
                return output(400, &json!({"error":"invalid_grant"}));
            }
            db.prepare("UPDATE blog_mcp_grants SET access_hash=?5,access_expires=?6,refresh_hash=?7,last_used_at=?8 WHERE code_hash=?1 AND client_id=?2 AND redirect_uri=?3 AND code_expires>?4 AND access_hash IS NULL AND revoked_at IS NULL RETURNING scopes")
                .bind(&[code, client_id, redirect, ts.clone(), auth_hash, valid, refresh_hash, ts])?
        }
        "refresh_token" => db.prepare("UPDATE blog_mcp_grants SET access_hash=?4,access_expires=?5,refresh_hash=?6,last_used_at=?7 WHERE refresh_hash=?1 AND client_id=?2 AND grant_expires>?3 AND revoked_at IS NULL RETURNING scopes")
            .bind(&[d1_str(&hash_mcp_token(value(&fields, "refresh_token"))), client_id, ts.clone(), auth_hash, valid, refresh_hash, ts])?,
        _ => return output(400, &json!({"error":"unsupported_grant_type"})),
    }
    .first::<String>(Some("scopes"))
    .await?;
    let Some(scopes) = scopes else {
        return output(400, &json!({"error":"invalid_grant"}));
    };
    output(
        200,
        &json!({"access_token":access,"refresh_token":refresh,"token_type":"Bearer","expires_in":3600,"scope":scopes}),
    )
}

#[derive(Clone)]
struct Grant {
    client: BlogClient,
    scopes: Vec<String>,
    platform_user_id: Option<String>,
}

impl Grant {
    fn has_scope(&self, scope: &str) -> bool {
        self.scopes.iter().any(|s| s == scope)
    }
    fn user_key(&self) -> &str {
        self.platform_user_id.as_deref().unwrap_or("")
    }
}

#[derive(Deserialize)]
struct PlatformUserRow {
    name: String,
    role: String,
    active: i64,
}

/// Re-check the bound user's current role at action time; a role change or
/// deactivation after consent takes effect immediately.
async fn fresh_actor(
    db: &D1Database,
    grant: &Grant,
) -> Result<Option<(String, PlatformRole)>, ApiFailure> {
    let Some(user_id) = &grant.platform_user_id else {
        return Ok(None);
    };
    let row = db
        .prepare("SELECT name,role,active FROM platform_users WHERE id=?1")
        .bind(&[d1_str(user_id)])?
        .first::<PlatformUserRow>(None)
        .await?
        .filter(|row| row.active == 1)
        .ok_or_else(|| ApiFailure::forbidden("Akun platform pemilik grant tidak aktif"))?;
    let role = PlatformRole::parse(&row.role)
        .ok_or_else(|| ApiFailure::forbidden("Peran platform tidak dikenal"))?;
    Ok(Some((row.name, role)))
}

fn request_hash(args: &Value) -> String {
    let mut canonical = args.clone();
    if let Some(map) = canonical.as_object_mut() {
        map.remove("idempotency_key");
    }
    content_media::sha256_hex(canonical.to_string().as_bytes())
}

fn idempotency_key(args: &Value, required: bool) -> Result<Option<String>, ApiFailure> {
    match args.get("idempotency_key").and_then(Value::as_str) {
        Some(key) if !key.trim().is_empty() && key.len() <= 200 => Ok(Some(key.to_owned())),
        _ if required => Err(ApiFailure::bad_request(
            "idempotency_key wajib diisi untuk operasi ini",
        )),
        _ => Ok(None),
    }
}

/// Returns the stored result when this exact operation already ran.
async fn replay_operation(
    db: &D1Database,
    grant: &Grant,
    tool: &str,
    key: &str,
    hash: &str,
) -> Result<Option<Value>, ApiFailure> {
    #[derive(Deserialize)]
    struct OpRow {
        request_hash: String,
        result_json: String,
    }
    let row = db
        .prepare(
            "SELECT request_hash,result_json FROM blog_mcp_operations \
             WHERE client_id=?1 AND platform_user_id=?2 AND tool=?3 AND idempotency_key=?4",
        )
        .bind(&[
            d1_str(grant.client.id()),
            d1_str(grant.user_key()),
            d1_str(tool),
            d1_str(key),
        ])?
        .first::<OpRow>(None)
        .await?;
    match row {
        None => Ok(None),
        Some(row) if row.request_hash != hash => Err(ApiFailure::conflict(
            "idempotency_key sudah dipakai dengan payload berbeda",
        )),
        Some(row) => Ok(Some(
            serde_json::from_str(&row.result_json).unwrap_or_else(|_| json!({})),
        )),
    }
}

fn operation_statement(
    db: &D1Database,
    grant: &Grant,
    tool: &str,
    key: &str,
    hash: &str,
    operation_id: &str,
    content_id: Option<&str>,
    result: &Value,
    now: i64,
    guard_sql: Option<&str>,
    guard_binds: Vec<wasm_bindgen::JsValue>,
) -> Result<worker::D1PreparedStatement, ApiFailure> {
    let mut binds = vec![
        d1_str(operation_id),
        d1_str(grant.client.id()),
        d1_str(grant.user_key()),
        d1_str(tool),
        d1_str(key),
        d1_str(hash),
        d1_opt_str(content_id),
        d1_str(&result.to_string()),
        d1_i64(now)?,
    ];
    let sql = match guard_sql {
        Some(guard) => {
            binds.extend(guard_binds);
            format!(
                "INSERT INTO blog_mcp_operations(id,client_id,platform_user_id,tool,idempotency_key,request_hash,content_id,result_json,created_at) \
                 SELECT ?1,?2,?3,?4,?5,?6,?7,?8,?9 WHERE {guard}"
            )
        }
        None => "INSERT INTO blog_mcp_operations(id,client_id,platform_user_id,tool,idempotency_key,request_hash,content_id,result_json,created_at) \
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)"
            .into(),
    };
    Ok(db.prepare(&sql).bind(&binds)?)
}

fn audit_statement(
    db: &D1Database,
    grant: &Grant,
    tool: &str,
    content_id: Option<&str>,
    operation_id: Option<&str>,
    detail: &Value,
    now: i64,
    require_operation: bool,
) -> Result<worker::D1PreparedStatement, ApiFailure> {
    let binds = vec![
        d1_str(&new_uuid_v7()),
        d1_str(grant.client.id()),
        d1_opt_str(grant.platform_user_id.as_deref()),
        d1_str(tool),
        d1_opt_str(content_id),
        d1_opt_str(operation_id),
        d1_str(&detail.to_string()),
        d1_i64(now)?,
    ];
    let sql = if require_operation {
        "INSERT INTO blog_mcp_audit_logs(id,client_id,platform_user_id,tool,content_id,operation_id,detail_json,created_at) \
         SELECT ?1,?2,?3,?4,?5,?6,?7,?8 WHERE EXISTS (SELECT 1 FROM blog_mcp_operations WHERE id=?6)"
    } else {
        "INSERT INTO blog_mcp_audit_logs(id,client_id,platform_user_id,tool,content_id,operation_id,detail_json,created_at) \
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8)"
    };
    Ok(db.prepare(sql).bind(&binds)?)
}

fn input(args: &Value, key: &str, max: usize) -> Result<String, ApiFailure> {
    args[key]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= max)
        .map(str::to_owned)
        .ok_or_else(invalid)
}

fn blog_guide() -> Value {
    json!({
        "site": "New System POS",
        "language": "id",
        "sitemap": "https://pos.newsystem.space/sitemap.xml",
        "workflow": [
            "1. blog_guide lalu list_posts; periksa kemiripan topik dan status/version artikel",
            "2. feature_assets: pastikan fitur yang akan diklaim punya aset asli terverifikasi",
            "3. create_draft dengan idempotency_key unik per slot",
            "4. Bila ada video: unggah lewat endpoint media, lalu attach_video (scope blog:publish)",
            "5. publish_post {id, expected_version, idempotency_key, feature_keys, qa} untuk tayang langsung; unpublish_post untuk menarik",
            "6. Threads/carousel/Reels mengikuti format slot; blog selalu artikel + video embed bila video ada"
        ],
        "rules": [
            "Mulai dari masalah operasional UMKM Indonesia; hook berupa pertanyaan relatable langsung ke audiens",
            "Struktur: hook, awareness pain point, solusi, fitur asli NewSystem POS yang menyelesaikan, CTA coba gratis, tagline 'NewSystem POS temenin bisnismu dari nol sampai jadi brand, gratis'",
            "Gunakan sumber kredibel bertanggal dan cantumkan tautannya; jangan mengarang testimoni atau data",
            "Beri jawaban langsung, contoh hitung dan langkah praktik. Gunakan ## untuk subjudul dan [nama sumber](https://...) untuk rujukan. Tautkan fitur atau materi relevan dari sitemap. Isi seo_title dan seo_description yang unik",
            "Klaim fitur hanya yang benar-benar live; verifikasi sebelum posting"
        ],
        "product_truth": [
            "Foto menu: unggah foto menu, produk/menu terdaftar otomatis di POS; periksa nama dan harga lalu simpan; stok awal 0. Jangan klaim stok langsung terisi.",
            "Foto nota kulakan: foto nota pembelian, item terdeteksi, lalu WAJIB konfirmasi (pemasok, padankan produk, nomor nota) sebelum stok ter-update. Jangan pernah klaim stok berubah tanpa konfirmasi."
        ],
        "real_feature_assets": [
            "WAJIB: bila narasi/scene/slide membutuhkan fitur asli, gunakan screenshot/rekaman fitur asli NewSystem POS dari registry feature_assets. Ilustrasi UI generik dan screenshot palsu DILARANG.",
            "Carousel, video, dan blog memakai aset asli yang sama dari registry (feature_key, media_id, screenshot/recording, sumber, verified_at, hash).",
            "Konten yang mengklaim/menampilkan fitur tanpa aset asli terverifikasi untuk feature_key itu DITAHAN oleh QA gate publish/enqueue, bukan diganti ilustrasi.",
            "feature_keys dikenal: menu_photo_to_products, receipt_photo_stock, offline_cashier, stock_opname, hpp_calculator, team_roles_outlets",
            "Sumber klip asli tersedia: rekaman tutorial panjang aplikasi asli dari pemilik (vertikal 9:16, ada audio). Potong per bagian/scene/skenario menjadi Shorts/Reels pendek dan screenshot scene; JANGAN publish video panjang utuh sebagai satu konten.",
            "Indeks scene: catat feature_key, start/end, transkrip, scenario_key per scene (tabel feature_asset_scenes); klip turunan didaftarkan dengan source_video, start_ms, end_ms, variant_key, experiment_id.",
            "QA data sensitif: nama/email/nomor telepon/omzet/data pelanggan yang terlihat di layar wajib diblur, dipotong keluar frame, atau scene ditolak sebelum klip diverifikasi.",
            "A/B testing varian hook/voiceover/cover/durasi diperbolehkan; pemenang dipilih dari views, watch time/retention, likes, comments, shares, saves, dan klik CTA bila tersedia (tabel content_metrics).",
            "Video tutorial pemilik juga sarana belajar: indeks/katalog fiturnya adalah sumber kebenaran konten dan QA (alur, istilah UI persis, manfaat, langkah konfirmasi). Konten dan QA wajib mengikuti istilah serta urutan langkah di video; qa.tutorial_terms_checked=true hanya setelah dicocokkan. Bila klaim bertentangan dengan video atau repo, TAHAN kontennya sampai diperbaiki."
        ],
        "video": [
            "Satu video vertikal 9:16, 15-30 detik per topik: hook 2 detik pertama, awareness, demo fitur asli, solusi, CTA + tagline",
            "WAJIB voiceover bahasa Indonesia yang jelas DAN subtitle. Video hanya slideshow ilustrasi tanpa voiceover = gagal QA (slop).",
            "Scene fitur wajib screenshot/rekaman asli; QA menolak ilustrasi UI generik/screenshot palsu",
            "Blog host video sendiri (media endpoint) dengan poster + transkrip untuk embed, bukan tautan eksternal",
            "attach_video qa wajib: voiceover_present, voiceover_clear, subtitles_present, not_illustration_slideshow, real_feature_scenes, cover_checked, duration_checked, plus atestasi QA umum"
        ],
        "scenario_matrix": {
            "features": ["menu_photo_to_products", "receipt_photo_stock", "offline_cashier", "stock_opname", "hpp_calculator", "team_roles_outlets", "produk/stok/pelanggan satu tempat", "gratis/multi-outlet"],
            "axes": "fitur x pain point/berita aktual x format (carousel|reels_video|blog)",
            "rotation": "Eksplorasi semua fitur bergantian terus-menerus; scenario_key = feature_key + sudut pain point + format. Dedupe: jangan mengulang scenario_key yang sama berurutan; antrean Threads menolak scenario_key yang sama dengan job terakhir.",
            "examples": [
                "menu_photo_to_products x menu baru tiap minggu x carousel",
                "receipt_photo_stock x kulakan manual rawan selisih x reels_video",
                "stock_opname x malas catat stok opname x carousel",
                "hpp_calculator x harga bahan naik x blog+video",
                "offline_cashier x internet putus saat ramai x reels_video",
                "team_roles_outlets x kasir berganti shift x carousel"
            ]
        },
        "format_schedule_wib": {
            "window": "07.00-21.00 WIB, satu slot per jam",
            "carousel_slots": ["07.00", "09.00", "11.00", "13.00", "15.00", "17.00", "19.00", "21.00"],
            "reels_video_slots": ["08.00", "10.00", "12.00", "14.00", "16.00", "18.00", "20.00"],
            "note": "Threads dan blog mengikuti format slot itu; blog selalu artikel, dengan video embed bila slot video atau video tersedia. Jadwal dapat diubah lewat var CONTENT_FORMAT_SCHEDULE tanpa mengubah kode."
        },
        "qa_attestation": {
            "publish_and_enqueue": ["claims_checked", "tutorial_terms_checked", "sources_checked", "feature_assets_checked", "no_fake_ui"],
            "no_feature_content": "feature_keys kosong hanya bila qa.no_feature_claims=true",
            "video_extra": ["voiceover_present", "voiceover_clear", "subtitles_present", "not_illustration_slideshow", "real_feature_scenes", "cover_checked", "duration_checked"]
        }
    })
}

async fn create_draft(
    db: &D1Database,
    grant: &Grant,
    args: &Value,
) -> Result<Value, ApiFailure> {
    if !grant.has_scope(SCOPE_DRAFT) {
        return Err(ApiFailure::forbidden("Scope blog:draft diperlukan"));
    }
    let slug_raw = input(args, "slug", 100)?;
    let slug = normalize_slug(&slug_raw).map_err(|e| ApiFailure::bad_request(e.to_string()))?;
    if matches!(slug.as_str(), "website-beranda" | "growth-score-guide") {
        return Err(ApiFailure::bad_request(
            "Slug ini dikhususkan untuk halaman situs",
        ));
    }
    let title = input(args, "title", 180)?;
    let excerpt = input(args, "excerpt", 500)?;
    let body_markdown = input(args, "body_markdown", 42000)?;
    let category = input(args, "category", 100)?;
    let optional = |key: &str, max: usize| {
        args.get(key)
            .filter(|v| !v.is_null())
            .map(|_| input(args, key, max))
            .transpose()
    };
    let seo_title = optional("seo_title", 180)?;
    let seo_description = optional("seo_description", 320)?;
    let key = idempotency_key(args, false)?;
    let hash = request_hash(args);
    if let Some(key) = &key {
        if let Some(replay) = replay_operation(db, grant, "create_draft", key, &hash).await? {
            return Ok(replay);
        }
    }
    let (author_user_id, author_name) = match fresh_actor(db, grant).await? {
        Some((name, role)) => {
            if !content_media::role_can_create_draft(role) {
                return Err(ApiFailure::forbidden(
                    "Peran pemilik grant tidak boleh membuat draf",
                ));
            }
            (grant.user_key().to_owned(), name)
        }
        None => (
            "blog-mcp".into(),
            "Editorial New System POS".into(),
        ),
    };
    if db
        .prepare("SELECT 1 AS found FROM content_items WHERE slug=?1 OR (content_type='BLOG_ARTICLE' AND lower(trim(title))=lower(?2)) LIMIT 1")
        .bind(&[d1_str(&slug), d1_str(&title)])?
        .first::<i32>(Some("found"))
        .await?
        .is_some()
    {
        return Err(ApiFailure::conflict(
            "Judul atau slug sudah ada. Periksa list_posts.",
        ));
    }
    let id = new_uuid_v7();
    let now_rfc = newsystem_pos_shared_types::now_utc_rfc3339();
    let now = Utc::now().timestamp();
    let result = json!({"id": id, "slug": slug, "title": title, "status": "DRAFT", "version": 1});
    let operation_id = new_uuid_v7();
    let mut statements = vec![
        db.prepare(
            "INSERT INTO content_items(id,slug,content_type,title,excerpt,body_markdown,category,author_user_id,author_name,status,seo_title,seo_description,version,created_at,updated_at) \
             VALUES(?1,?2,'BLOG_ARTICLE',?3,?4,?5,?6,?7,?8,'DRAFT',?9,?10,1,?11,?11)",
        )
        .bind(&[
            d1_str(&id),
            d1_str(&slug),
            d1_str(&title),
            d1_str(&excerpt),
            d1_str(&body_markdown),
            d1_str(&category),
            d1_str(&author_user_id),
            d1_str(&author_name),
            d1_opt_str(seo_title.as_deref()),
            d1_opt_str(seo_description.as_deref()),
            d1_str(&now_rfc),
        ])?,
        db.prepare(
            "INSERT INTO content_revisions(id,content_id,version,title,body_markdown,edited_by,created_at) \
             VALUES(?1,?2,1,?3,?4,?5,?6)",
        )
        .bind(&[
            d1_str(&new_uuid_v7()),
            d1_str(&id),
            d1_str(&title),
            d1_str(&body_markdown),
            d1_str(&author_name),
            d1_str(&now_rfc),
        ])?,
    ];
    if let Some(key) = &key {
        statements.push(operation_statement(
            db, grant, "create_draft", key, &hash, &operation_id, Some(&id), &result, now, None,
            vec![],
        )?);
    }
    statements.push(audit_statement(
        db,
        grant,
        "create_draft",
        Some(&id),
        key.as_ref().map(|_| operation_id.as_str()),
        &json!({"slug": slug}),
        now,
        false,
    )?);
    match db.batch(statements).await {
        Ok(_) => Ok(result),
        Err(error) => {
            if let Some(key) = &key {
                if let Some(replay) =
                    replay_operation(db, grant, "create_draft", key, &hash).await?
                {
                    return Ok(replay);
                }
            }
            if error.to_string().contains("UNIQUE") {
                Err(ApiFailure::conflict("Slug konten sudah digunakan"))
            } else {
                Err(ApiFailure::from(error))
            }
        }
    }
}

#[derive(Deserialize)]
struct ContentRow {
    id: String,
    slug: String,
    title: String,
    body_markdown: String,
    status: String,
    version: i64,
    content_type: String,
    published_at: Option<String>,
}

async fn load_blog_article(db: &D1Database, id: &str) -> Result<ContentRow, ApiFailure> {
    let row = db
        .prepare(
            "SELECT id,slug,title,body_markdown,status,version,content_type,published_at \
             FROM content_items WHERE id=?1 LIMIT 1",
        )
        .bind(&[d1_str(id)])?
        .first::<ContentRow>(None)
        .await?
        .ok_or_else(|| ApiFailure::not_found("Artikel tidak ditemukan"))?;
    if row.content_type != "BLOG_ARTICLE" {
        return Err(ApiFailure::forbidden(
            "Hanya BLOG_ARTICLE yang dapat diterbitkan lewat MCP",
        ));
    }
    Ok(row)
}

async fn require_publish_role(db: &D1Database, grant: &Grant) -> Result<(), ApiFailure> {
    if !grant.has_scope(SCOPE_PUBLISH) {
        return Err(ApiFailure::forbidden("Scope blog:publish diperlukan"));
    }
    // Publish is bound to a platform user; pairing-key grants can never publish.
    let Some((_, role)) = fresh_actor(db, grant).await? else {
        return Err(ApiFailure::forbidden(
            "Grant ini tidak terikat pengguna platform",
        ));
    };
    if !content_media::role_can_publish(role) {
        return Err(ApiFailure::forbidden(
            "Peran pemilik grant saat ini tidak boleh menerbitkan konten",
        ));
    }
    Ok(())
}

async fn publish_post(
    env: &Env,
    db: &D1Database,
    grant: &Grant,
    args: &Value,
    origin: &str,
    publish: bool,
) -> Result<Value, ApiFailure> {
    let tool = if publish { "publish_post" } else { "unpublish_post" };
    require_publish_role(db, grant).await?;
    let id = input(args, "id", 100)?;
    let expected_version = args
        .get("expected_version")
        .and_then(Value::as_i64)
        .ok_or_else(|| ApiFailure::bad_request("expected_version wajib diisi"))?;
    let key = idempotency_key(args, true)?.unwrap_or_default();
    let hash = request_hash(args);
    if let Some(replay) = replay_operation(db, grant, tool, &key, &hash).await? {
        return Ok(replay);
    }
    let article = load_blog_article(db, &id).await?;
    if article.version != expected_version {
        return Err(ApiFailure::conflict(format!(
            "Versi artikel {} tidak sama dengan expected_version {}; muat ulang list_posts",
            article.version, expected_version
        )));
    }
    let now = Utc::now().timestamp();
    let now_rfc = newsystem_pos_shared_types::now_utc_rfc3339();
    let (detail, result, guard_statuses) = if publish {
        if !matches!(
            article.status.as_str(),
            "DRAFT" | "IN_REVIEW" | "REVISION_REQUIRED" | "APPROVED" | "SCHEDULED" | "UNPUBLISHED"
        ) {
            return Err(ApiFailure::conflict(format!(
                "Artikel berstatus {} tidak dapat diterbitkan langsung",
                article.status
            )));
        }
        let daily_limit = env
            .var("BLOG_MCP_PUBLISH_DAILY_LIMIT")
            .ok()
            .and_then(|v| v.to_string().parse::<i64>().ok())
            .unwrap_or(24)
            .clamp(1, 100);
        let published_last_day = db
            .prepare(
                "SELECT COUNT(*) AS total FROM blog_mcp_operations \
                 WHERE client_id=?1 AND platform_user_id=?2 AND tool='publish_post' AND created_at>?3",
            )
            .bind(&[
                d1_str(grant.client.id()),
                d1_str(grant.user_key()),
                d1_i64(now - 86400)?,
            ])?
            .first::<i64>(Some("total"))
            .await?
            .unwrap_or(0);
        if published_last_day >= daily_limit {
            return Err(ApiFailure::conflict(format!(
                "Batas publish {daily_limit} artikel per 24 jam untuk grant ini tercapai"
            )));
        }
        let feature_keys = content_media::parse_feature_keys(args)?;
        let qa = args.get("qa").cloned().unwrap_or_else(|| json!({}));
        let backing = content_media::verify_feature_gate(
            db,
            &feature_keys,
            &format!("{}\n{}", article.title, article.body_markdown),
            &qa,
        )
        .await?;
        // If a video is attached, its QA attestation was enforced at attach
        // time; record its presence in the publish audit.
        let has_video = db
            .prepare("SELECT 1 AS found FROM content_media WHERE content_id=?1")
            .bind(&[d1_str(&id)])?
            .first::<i32>(Some("found"))
            .await?
            .is_some();
        (
            json!({
                "slug": article.slug, "from_status": article.status,
                "feature_keys": feature_keys, "feature_assets": backing,
                "qa": qa, "has_video": has_video,
                "scenario_key": args.get("scenario_key"),
            }),
            json!({
                "id": article.id, "slug": article.slug, "status": "PUBLISHED",
                "version": article.version,
                "published_at": article.published_at.clone().unwrap_or_else(|| now_rfc.clone()),
                "url": format!("{origin}/blog/{}", article.slug),
            }),
            "'DRAFT','IN_REVIEW','REVISION_REQUIRED','APPROVED','SCHEDULED','UNPUBLISHED'",
        )
    } else {
        if article.status != "PUBLISHED" {
            return Err(ApiFailure::conflict(
                "Hanya artikel PUBLISHED yang dapat ditarik",
            ));
        }
        (
            json!({"slug": article.slug, "from_status": article.status}),
            json!({
                "id": article.id, "slug": article.slug, "status": "UNPUBLISHED",
                "version": article.version, "published_at": Value::Null,
            }),
            "'PUBLISHED'",
        )
    };
    let operation_id = new_uuid_v7();
    // Atomic batch: guarded operation + audit + CAS status transition. The
    // guard re-checks id/version/type/status/revision inside the transaction,
    // so a concurrent change cannot slip between the checks above and here.
    let guard = format!(
        "EXISTS (SELECT 1 FROM content_items c WHERE c.id=?10 AND c.version=?11 \
         AND c.content_type='BLOG_ARTICLE' AND c.status IN ({guard_statuses}) \
         AND EXISTS (SELECT 1 FROM content_revisions r WHERE r.content_id=c.id AND r.version=c.version))"
    );
    let update_sql = if publish {
        format!(
            "UPDATE content_items SET status='PUBLISHED', \
             published_at=COALESCE(published_at,?1), scheduled_at=NULL, updated_at=?1 \
             WHERE id=?2 AND version=?3 AND content_type='BLOG_ARTICLE' AND status IN ({guard_statuses})"
        )
    } else {
        format!(
            "UPDATE content_items SET status='UNPUBLISHED', published_at=NULL, \
             scheduled_at=NULL, updated_at=?1 \
             WHERE id=?2 AND version=?3 AND content_type='BLOG_ARTICLE' AND status IN ({guard_statuses})"
        )
    };
    let statements = vec![
        operation_statement(
            db,
            grant,
            tool,
            &key,
            &hash,
            &operation_id,
            Some(&id),
            &result,
            now,
            Some(&guard),
            vec![d1_str(&id), d1_i64(expected_version)?],
        )?,
        audit_statement(db, grant, tool, Some(&id), Some(&operation_id), &detail, now, true)?,
        db.prepare(&update_sql)
            .bind(&[d1_str(&now_rfc), d1_str(&id), d1_i64(expected_version)?])?,
    ];
    let batch = match db.batch(statements).await {
        Ok(batch) => batch,
        Err(error) => {
            if let Some(replay) = replay_operation(db, grant, tool, &key, &hash).await? {
                return Ok(replay);
            }
            return Err(ApiFailure::from(error));
        }
    };
    let changed = batch
        .last()
        .and_then(|row| row.meta().ok().flatten())
        .and_then(|meta| meta.changes);
    if changed != Some(1) {
        return Err(ApiFailure::conflict(
            "Artikel berubah saat operasi berjalan. Muat ulang dan coba lagi dengan expected_version terbaru.",
        ));
    }
    Ok(result)
}

async fn attach_video(
    db: &D1Database,
    grant: &Grant,
    args: &Value,
    origin: &str,
) -> Result<Value, ApiFailure> {
    require_publish_role(db, grant).await?;
    let content_id = input(args, "content_id", 100)?;
    let media_id = input(args, "media_id", 100)?;
    let poster_media_id = args
        .get("poster_media_id")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let transcript = input(args, "transcript", 20000)?;
    let key = idempotency_key(args, true)?.unwrap_or_default();
    let hash = request_hash(args);
    if let Some(replay) = replay_operation(db, grant, "attach_video", &key, &hash).await? {
        return Ok(replay);
    }
    let article = load_blog_article(db, &content_id).await?;
    let feature_keys = content_media::parse_feature_keys(args)?;
    let qa = args.get("qa").cloned().unwrap_or_else(|| json!({}));
    content_media::validate_video_qa(&qa)?;
    let backing = content_media::verify_feature_gate(
        db,
        &feature_keys,
        &format!("{}\n{}", article.title, transcript),
        &qa,
    )
    .await?;
    let now = Utc::now().timestamp();
    let operation_id = new_uuid_v7();
    let result = json!({
        "content_id": content_id, "media_id": media_id,
        "poster_media_id": poster_media_id,
        "video_url": content_media::media_url(origin, &media_id),
        "poster_url": poster_media_id.as_deref().map(|p| content_media::media_url(origin, p)),
        "feature_keys": feature_keys,
    });
    // Guard: article is a blog article, video media is a video, poster (when
    // given) is an image/poster. Media becomes public for embed + Threads.
    let guard = "EXISTS (SELECT 1 FROM content_items c WHERE c.id=?10 AND c.content_type='BLOG_ARTICLE') \
                 AND EXISTS (SELECT 1 FROM media_assets m WHERE m.id=?11 AND m.kind='video') \
                 AND (?12 IS NULL OR EXISTS (SELECT 1 FROM media_assets p WHERE p.id=?12 AND p.kind IN ('image','poster')))";
    let statements = vec![
        operation_statement(
            db,
            grant,
            "attach_video",
            &key,
            &hash,
            &operation_id,
            Some(&content_id),
            &result,
            now,
            Some(guard),
            vec![
                d1_str(&content_id),
                d1_str(&media_id),
                d1_opt_str(poster_media_id.as_deref()),
            ],
        )?,
        audit_statement(
            db,
            grant,
            "attach_video",
            Some(&content_id),
            Some(&operation_id),
            &json!({"media_id": media_id, "poster_media_id": poster_media_id,
                    "feature_keys": feature_keys, "feature_assets": backing, "qa": qa}),
            now,
            true,
        )?,
        db.prepare(
            "INSERT INTO content_media(content_id,video_media_id,poster_media_id,transcript,feature_keys,qa_json,created_at,updated_at) \
             SELECT ?1,?2,?3,?4,?5,?6,?7,?7 WHERE EXISTS (SELECT 1 FROM blog_mcp_operations WHERE id=?8) \
             ON CONFLICT(content_id) DO UPDATE SET video_media_id=excluded.video_media_id, \
             poster_media_id=excluded.poster_media_id, transcript=excluded.transcript, \
             feature_keys=excluded.feature_keys, qa_json=excluded.qa_json, updated_at=excluded.updated_at",
        )
        .bind(&[
            d1_str(&content_id),
            d1_str(&media_id),
            d1_opt_str(poster_media_id.as_deref()),
            d1_str(&transcript),
            d1_str(&json!(feature_keys).to_string()),
            d1_str(&qa.to_string()),
            d1_i64(now)?,
            d1_str(&operation_id),
        ])?,
        db.prepare("UPDATE media_assets SET public=1 WHERE id=?1 OR id=?2")
            .bind(&[d1_str(&media_id), d1_opt_str(poster_media_id.as_deref())])?,
    ];
    let batch = match db.batch(statements).await {
        Ok(batch) => batch,
        Err(error) => {
            if let Some(replay) =
                replay_operation(db, grant, "attach_video", &key, &hash).await?
            {
                return Ok(replay);
            }
            return Err(ApiFailure::from(error));
        }
    };
    let changed = batch
        .get(2)
        .and_then(|row| row.meta().ok().flatten())
        .and_then(|meta| meta.changes);
    if changed != Some(1) {
        return Err(ApiFailure::conflict(
            "Artikel atau media tidak valid untuk attach_video (periksa content_id, media video, dan poster)",
        ));
    }
    Ok(result)
}

async fn editorial(
    env: &Env,
    db: &D1Database,
    grant: &Grant,
    name: &str,
    args: &Value,
    origin: &str,
) -> Result<Value, ApiFailure> {
    match name {
        "blog_guide" => Ok(blog_guide()),
        "list_posts" => {
            let rows = db.prepare(
                "SELECT c.id,c.title,c.slug,c.status,c.version,c.published_at,c.updated_at, \
                 (cm.content_id IS NOT NULL) AS has_video \
                 FROM content_items c LEFT JOIN content_media cm ON cm.content_id=c.id \
                 WHERE c.content_type='BLOG_ARTICLE' ORDER BY c.updated_at DESC LIMIT 50",
            )
            .all().await?.results::<Value>()?;
            Ok(json!({"items": rows}))
        }
        "feature_assets" => {
            let rows = db.prepare(
                "SELECT feature_key,media_id,asset_kind,source,sha256,verified_at \
                 FROM feature_assets WHERE verified_at IS NOT NULL \
                 ORDER BY feature_key, verified_at DESC LIMIT 100",
            )
            .all().await?.results::<Value>()?;
            let known: Vec<Value> = content_media::FEATURE_KEYS
                .iter()
                .map(|key| {
                    json!({
                        "feature_key": key,
                        "has_verified_asset": rows.iter().any(|r| r["feature_key"].as_str() == Some(key)),
                    })
                })
                .collect();
            Ok(json!({"known_feature_keys": known, "verified_assets": rows}))
        }
        "create_draft" => create_draft(db, grant, args).await,
        "publish_post" => publish_post(env, db, grant, args, origin, true).await,
        "unpublish_post" => publish_post(env, db, grant, args, origin, false).await,
        "attach_video" => attach_video(db, grant, args, origin).await,
        _ => Err(ApiFailure::not_found("Tool editorial tidak tersedia")),
    }
}

fn tools_list(grant: &Grant) -> Value {
    let qa_schema = json!({"type":"object","properties":{
        "claims_checked":{"type":"boolean"},"tutorial_terms_checked":{"type":"boolean"},"sources_checked":{"type":"boolean"},
        "feature_assets_checked":{"type":"boolean"},"no_fake_ui":{"type":"boolean"},
        "no_feature_claims":{"type":"boolean"},
        "voiceover_present":{"type":"boolean"},"voiceover_clear":{"type":"boolean"},
        "subtitles_present":{"type":"boolean"},"not_illustration_slideshow":{"type":"boolean"},
        "real_feature_scenes":{"type":"boolean"},"cover_checked":{"type":"boolean"},
        "duration_checked":{"type":"boolean"}},"additionalProperties":true});
    let mut tools = vec![
        json!({"name":"blog_guide","description":"Panduan editorial, kebenaran produk, aset fitur asli, video voiceover, matriks skenario, dan jadwal format New System POS","inputSchema":{"type":"object","properties":{}},"annotations":{"readOnlyHint":true,"openWorldHint":false}}),
        json!({"name":"list_posts","description":"Daftar 50 artikel blog terakhir: id, slug, status, version, published_at, has_video","inputSchema":{"type":"object","properties":{}},"annotations":{"readOnlyHint":true,"openWorldHint":false}}),
        json!({"name":"feature_assets","description":"Registry aset screenshot/rekaman fitur asli terverifikasi per feature_key","inputSchema":{"type":"object","properties":{}},"annotations":{"readOnlyHint":true,"openWorldHint":false}}),
    ];
    if grant.has_scope(SCOPE_DRAFT) {
        tools.push(json!({"name":"create_draft","description":"Simpan satu draf blog New System POS. Slug unik; sertakan idempotency_key unik per slot agar aman diulang.","inputSchema":{"type":"object","properties":{
          "slug":{"type":"string"},"title":{"type":"string"},"excerpt":{"type":"string"},"body_markdown":{"type":"string"},"category":{"type":"string"},
          "seo_title":{"type":"string","maxLength":180},"seo_description":{"type":"string","maxLength":320},
          "idempotency_key":{"type":"string"}},"required":["slug","title","excerpt","body_markdown","category"],"additionalProperties":false},"annotations":{"readOnlyHint":false,"destructiveHint":false,"openWorldHint":false}}));
    }
    if grant.has_scope(SCOPE_PUBLISH) {
        tools.push(json!({"name":"publish_post","description":"Terbitkan langsung satu BLOG_ARTICLE. Wajib expected_version dari list_posts, idempotency_key, feature_keys yang diklaim, dan atestasi qa. Konten fitur tanpa aset asli terverifikasi ditahan QA gate.","inputSchema":{"type":"object","properties":{
          "id":{"type":"string"},"expected_version":{"type":"integer"},"idempotency_key":{"type":"string"},
          "feature_keys":{"type":"array","items":{"type":"string"}},"scenario_key":{"type":"string"},
          "qa":qa_schema},"required":["id","expected_version","idempotency_key","feature_keys","qa"],"additionalProperties":false},"annotations":{"readOnlyHint":false,"destructiveHint":false,"openWorldHint":false}}));
        tools.push(json!({"name":"unpublish_post","description":"Tarik satu artikel PUBLISHED menjadi UNPUBLISHED. Wajib expected_version dan idempotency_key.","inputSchema":{"type":"object","properties":{
          "id":{"type":"string"},"expected_version":{"type":"integer"},"idempotency_key":{"type":"string"}},
          "required":["id","expected_version","idempotency_key"],"additionalProperties":false},"annotations":{"readOnlyHint":false,"destructiveHint":true,"openWorldHint":false}}));
        tools.push(json!({"name":"attach_video","description":"Lampirkan video vertikal self-hosted (voiceover+subtitle wajib, scene fitur asli) beserta poster dan transkrip ke artikel untuk embed blog.","inputSchema":{"type":"object","properties":{
          "content_id":{"type":"string"},"media_id":{"type":"string"},"poster_media_id":{"type":"string"},
          "transcript":{"type":"string"},"idempotency_key":{"type":"string"},
          "feature_keys":{"type":"array","items":{"type":"string"}},"qa":qa_schema},
          "required":["content_id","media_id","transcript","idempotency_key","feature_keys","qa"],"additionalProperties":false},"annotations":{"readOnlyHint":false,"destructiveHint":false,"openWorldHint":false}}));
    }
    json!({"tools": tools})
}

async fn rpc(
    req: &mut Request,
    env: &Env,
    db: &D1Database,
    origin: &str,
) -> Result<Response, ApiFailure> {
    // Fail closed when neither client is configured/enabled.
    if secret(env, "BLOG_MCP_CLIENT_SECRET").is_err() && !muse_enabled(env) {
        return Err(ApiFailure::not_found(
            "Koneksi editorial belum dikonfigurasi",
        ));
    }
    if req.method() == Method::Get {
        return ask_auth(origin);
    }
    if req.method() != Method::Post {
        return Err(invalid());
    }
    let body = req.bytes().await?;
    if body.len() > 65536 {
        return Err(invalid());
    }
    let call: JsonRpcRequest = serde_json::from_slice(&body).map_err(|_| invalid())?;
    if call.jsonrpc != "2.0" {
        return Err(invalid());
    }
    if call.method.starts_with("notifications/") {
        return Ok(Response::empty()?.with_status(202));
    }
    let reply = |v| output(200, &JsonRpcResponse::ok(call.id.clone(), v));
    if call.method == "initialize" {
        let version = match call.params["protocolVersion"].as_str() {
            Some(v @ ("2025-11-25" | "2025-06-18" | "2025-03-26")) => v,
            _ => "2025-03-26",
        };
        return reply(
            json!({"protocolVersion":version,"serverInfo":{"name":"new-system-blog","version":"2.0.0"},"capabilities":{"tools":{}}}),
        );
    }
    if call.method == "ping" {
        return reply(json!({}));
    }
    let raw = req.headers().get("Authorization")?.unwrap_or_default();
    let Some(raw) = raw.strip_prefix("Bearer ") else {
        return ask_auth(origin);
    };
    if raw.len() != 43 {
        return ask_auth(origin);
    }
    #[derive(Deserialize)]
    struct GrantRow {
        client_id: String,
        scopes: String,
        platform_user_id: Option<String>,
    }
    let now = Utc::now().timestamp();
    let row = db
        .prepare(
            "SELECT client_id,scopes,platform_user_id FROM blog_mcp_grants \
             WHERE access_hash=?1 AND access_expires>?2 AND grant_expires>?2 AND revoked_at IS NULL",
        )
        .bind(&[d1_str(&hash_mcp_token(raw)), d1_i64(now)?])?
        .first::<GrantRow>(None)
        .await?;
    let Some(row) = row else {
        return ask_auth(origin);
    };
    let Some(client) = BlogClient::from_id(&row.client_id) else {
        return ask_auth(origin);
    };
    // Per-client kill switch.
    let client_enabled = match client {
        BlogClient::ChatGpt => secret(env, "BLOG_MCP_CLIENT_SECRET").is_ok(),
        BlogClient::Muse => muse_enabled(env),
    };
    if !client_enabled {
        return ask_auth(origin);
    }
    let grant = Grant {
        client,
        scopes: row.scopes.split_whitespace().map(str::to_owned).collect(),
        platform_user_id: row.platform_user_id,
    };
    if let Ok(stmt) = db
        .prepare("UPDATE blog_mcp_grants SET last_used_at=?1 WHERE access_hash=?2")
        .bind(&[d1_i64(now)?, d1_str(&hash_mcp_token(raw))])
    {
        let _ = stmt.run().await;
    }
    match call.method.as_str() {
        "tools/list" => reply(tools_list(&grant)),
        "tools/call" => {
            let name = call.params["name"].as_str().unwrap_or("");
            match editorial(env, db, &grant, name, &call.params["arguments"], origin).await {
                Ok(data) => reply(
                    json!({"content":[{"type":"text","text":data.to_string()}],"structuredContent":data}),
                ),
                Err(e) => reply(
                    json!({"isError":true,"content":[{"type":"text","text":if e.status>=500{"Operasi editorial gagal".into()}else{e.message}}]}),
                ),
            }
        }
        _ => output(
            200,
            &JsonRpcResponse::err(call.id, -32601, "Method not found"),
        ),
    }
}

pub async fn handle(
    req: &mut Request,
    env: &Env,
    path: &str,
    origin: &str,
) -> Result<Response, ApiFailure> {
    // The production reverse proxy forwards requests using its Worker origin.
    // OAuth identifiers must match the public URL configured in the clients.
    let origin = content_media::public_origin(env, origin);
    let origin = origin.as_str();
    let issuer = format!("{origin}{PATH}/oauth");
    match (req.method(), path) {
        (Method::Get, "/.well-known/oauth-protected-resource/api/blog-mcp") => output(
            200,
            &json!({
                "resource":format!("{origin}{PATH}"),"authorization_servers":[issuer],
                "scopes_supported":[SCOPE_DRAFT, SCOPE_PUBLISH],"bearer_methods_supported":["header"]
            }),
        ),
        (Method::Get, "/.well-known/oauth-authorization-server/api/blog-mcp/oauth") => output(
            200,
            &json!({
                "issuer":issuer,"authorization_endpoint":format!("{issuer}/authorize"),"token_endpoint":format!("{issuer}/token"),
                "response_types_supported":["code"],"grant_types_supported":["authorization_code","refresh_token"],
                "scopes_supported":[SCOPE_DRAFT, SCOPE_PUBLISH],"code_challenge_methods_supported":["S256"],
                "token_endpoint_auth_methods_supported":["client_secret_basic","client_secret_post","none"],
                "authorization_response_iss_parameter_supported":true
            }),
        ),
        (Method::Get | Method::Post, "/api/blog-mcp/oauth/authorize") => {
            authorize(req, env, &env.d1("DB")?, &issuer, origin).await
        }
        (Method::Post, "/api/blog-mcp/oauth/approve") => {
            approve(req, env, &env.d1("DB")?, &issuer, origin).await
        }
        (Method::Post, "/api/blog-mcp/oauth/token") => {
            exchange(req, env, &env.d1("DB")?, origin).await
        }
        (_, PATH) => rpc(req, env, &env.d1("DB")?, origin).await,
        _ => Err(ApiFailure::not_found("Rute editorial tidak tersedia")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clients_are_distinct_and_named() {
        assert_eq!(BlogClient::from_id("new-system-blog"), Some(BlogClient::ChatGpt));
        assert_eq!(BlogClient::from_id("new-system-blog-muse"), Some(BlogClient::Muse));
        assert_eq!(BlogClient::from_id("new-system-blog-other"), None);
        assert_eq!(BlogClient::ChatGpt.display_name(), "ChatGPT");
        assert_eq!(BlogClient::Muse.display_name(), "Muse");
    }

    #[test]
    fn muse_redirects_are_exact_allowlist_only() {
        for uri in MUSE_REDIRECT_URIS {
            assert_eq!(muse_redirect(uri).unwrap().as_str(), uri);
        }
        for uri in [
            "https://agent.meta.ai/api/hatch/oauth/callback/",
            "https://agent.meta.ai/api/hatch/oauth/callback?next=/",
            "https://agent.meta.ai.evil.example/api/hatch/oauth/callback",
            "https://chatgpt.com/connector_platform_oauth_redirect",
            "http://muse.ai/api/hatch/oauth/callback",
        ] {
            assert!(muse_redirect(uri).is_none(), "{uri}");
        }
    }

    #[test]
    fn resource_must_match_canonical_blog_mcp_when_present() {
        let origin = "https://pos.newsystem.space";
        assert!(resource_is_valid("", origin));
        assert!(resource_is_valid("https://pos.newsystem.space/api/blog-mcp", origin));
        assert!(!resource_is_valid("https://pos.newsystem.space/api/blog-mcp/", origin));
        assert!(!resource_is_valid("https://pos.newsystem.space/mcp", origin));
    }

    #[test]
    fn publish_scope_is_muse_only() {
        assert_eq!(
            parse_scopes("", BlogClient::ChatGpt),
            Some(vec!["blog:draft".into()])
        );
        assert_eq!(parse_scopes("blog:publish", BlogClient::ChatGpt), None);
        assert_eq!(
            parse_scopes("blog:draft blog:publish", BlogClient::Muse),
            Some(vec!["blog:draft".into(), "blog:publish".into()])
        );
        assert_eq!(parse_scopes("blog:admin", BlogClient::Muse), None);
        assert_eq!(
            parse_scopes("blog:draft blog:draft", BlogClient::Muse),
            Some(vec!["blog:draft".into()])
        );
    }

    #[test]
    fn request_hash_ignores_idempotency_key() {
        let a = json!({"id":"1","idempotency_key":"a"});
        let b = json!({"id":"1","idempotency_key":"b"});
        let c = json!({"id":"2","idempotency_key":"a"});
        assert_eq!(request_hash(&a), request_hash(&b));
        assert_ne!(request_hash(&a), request_hash(&c));
    }
}
