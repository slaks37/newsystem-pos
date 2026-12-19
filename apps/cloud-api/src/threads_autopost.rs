//! Threads autopost: official Threads API OAuth (own account as Threads
//! Tester, no App Review), encrypted long-lived token with refresh, and a
//! persisted queue/state machine for carousel and Reels-video publishing.
//!
//! Format schedule (WIB, 07.00-21.00, hourly slots): carousel on odd hours
//! 07/09/11/13/15/17/19/21, Reels video on even hours 08/10/12/14/16/18/20.
//! Threads and blog follow the slot format. Video requires a clear
//! Indonesian voiceover + subtitles and real feature scenes; illustration
//! slideshows fail QA at enqueue time.

use crate::{
    content_media,
    crypto::encrypt_or_decrypt_secret,
    db::{d1_i64, d1_opt_str, d1_str, ApiFailure},
    json_response,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chrono::Utc;
use hmac::{Hmac, Mac};
use newsystem_pos_mcp_tools::hash_mcp_token;
use newsystem_pos_security::{constant_time_eq, random_bytes};
use newsystem_pos_shared_types::new_uuid_v7;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use worker::{
    AbortSignal, D1Database, Delay, Env, Fetch, Headers, Method, Request, RequestInit,
    RequestRedirect, Response,
};

const GRAPH: &str = "https://graph.threads.com";
const MAX_ATTEMPTS: i64 = 5;

pub fn handles(path: &str) -> bool {
    path.starts_with("/api/threads/")
}

fn var(env: &Env, key: &str) -> Option<String> {
    env.var(key)
        .map(|v| v.to_string())
        .ok()
        .filter(|v| !v.trim().is_empty())
}

fn secret(env: &Env, key: &str) -> Result<String, ApiFailure> {
    env.secret(key)
        .map(|s| s.to_string())
        .ok()
        .filter(|s| s.len() >= 16)
        .ok_or_else(|| ApiFailure {
            status: 503,
            code: "THREADS_NOT_CONFIGURED",
            message: format!("Secret {key} belum dikonfigurasi"),
        })
}

fn output(status: u16, v: &Value) -> Result<Response, ApiFailure> {
    json_response(status, v).map_err(ApiFailure::from)
}

enum ThreadsError {
    Http(u16, Value),
    Transport(String),
}

impl ThreadsError {
    fn message(&self) -> String {
        match self {
            Self::Http(status, body) => format!(
                "Threads API {status}: {}",
                body["error"]["message"].as_str().unwrap_or("error")
            ),
            Self::Transport(message) => message.clone(),
        }
    }
    fn error_code(&self) -> Option<i64> {
        match self {
            Self::Http(_, body) => body["error"]["code"].as_i64(),
            Self::Transport(_) => None,
        }
    }
}

/// Classify a failed Threads call into the next queue state.
fn classify(error: &ThreadsError, attempts: i64) -> &'static str {
    match error {
        ThreadsError::Http(status, _) if *status == 401 || error.error_code() == Some(190) => {
            "paused_auth"
        }
        ThreadsError::Http(status, _)
            if *status == 429
                || matches!(error.error_code(), Some(4 | 32 | 613 | 80001)) =>
        {
            "quota_deferred"
        }
        _ if attempts >= MAX_ATTEMPTS => "terminal_failed",
        _ => "retryable_failed",
    }
}

async fn http_call(
    method: Method,
    url: &str,
    form: Option<&[(&str, &str)]>,
    bearer: Option<&str>,
    timeout_ms: u32,
) -> Result<Value, ThreadsError> {
    let headers = Headers::new();
    let _ = headers.set("Accept", "application/json");
    if let Some(token) = bearer {
        let _ = headers.set("Authorization", &format!("Bearer {token}"));
    }
    if form.is_some() {
        let _ = headers.set("Content-Type", "application/x-www-form-urlencoded");
    }
    let mut init = RequestInit::new();
    init.with_method(method)
        .with_headers(headers)
        .with_redirect(RequestRedirect::Manual);
    if let Some(form) = form {
        let body = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(form.iter().copied())
            .finish();
        init.with_body(Some(body.into()));
    }
    let request = Request::new_with_init(url, &init)
        .map_err(|e| ThreadsError::Transport(e.to_string()))?;
    let signal = AbortSignal::from(web_sys::AbortSignal::timeout_with_u32(timeout_ms));
    let mut response = Fetch::Request(request)
        .send_with_signal(&signal)
        .await
        .map_err(|e| ThreadsError::Transport(format!("Threads tidak merespons: {e}")))?;
    let status = response.status_code();
    let body: Value = response.json().await.unwrap_or_else(|_| json!({}));
    if (200..300).contains(&status) {
        Ok(body)
    } else {
        Err(ThreadsError::Http(status, body))
    }
}

fn api_failure(error: ThreadsError) -> ApiFailure {
    ApiFailure {
        status: 502,
        code: "THREADS_API_ERROR",
        message: error.message(),
    }
}

// ---------------------------------------------------------------------------
// Token storage (AES-256-GCM at rest via the existing Web Crypto helper)
// ---------------------------------------------------------------------------

fn encryption_key(env: &Env) -> Result<[u8; 32], ApiFailure> {
    let configured = secret(env, "TOKEN_ENCRYPTION_KEY")?;
    if configured.len() < 32 {
        return Err(ApiFailure {
            status: 503,
            code: "THREADS_NOT_CONFIGURED",
            message: "TOKEN_ENCRYPTION_KEY harus minimal 32 karakter".into(),
        });
    }
    Ok(Sha256::digest(configured.as_bytes()).into())
}

async fn encrypt_token(env: &Env, user_id: &str, token: &str) -> Result<String, ApiFailure> {
    let iv = random_bytes::<12>().map_err(|_| ApiFailure::internal("Gagal membuat IV"))?;
    let ciphertext = encrypt_or_decrypt_secret(
        true,
        &encryption_key(env)?,
        &iv,
        user_id,
        token.as_bytes(),
    )
    .await
    .map_err(|_| ApiFailure::internal("Gagal mengenkripsi token Threads"))?;
    let mut packed = iv.to_vec();
    packed.extend(ciphertext);
    Ok(URL_SAFE_NO_PAD.encode(packed))
}

async fn decrypt_token(env: &Env, user_id: &str, stored: &str) -> Result<String, ApiFailure> {
    let packed = URL_SAFE_NO_PAD
        .decode(stored)
        .map_err(|_| ApiFailure::internal("Token Threads rusak"))?;
    if packed.len() <= 12 {
        return Err(ApiFailure::internal("Token Threads rusak"));
    }
    let (iv, ciphertext) = packed.split_at(12);
    let plain = encrypt_or_decrypt_secret(
        false,
        &encryption_key(env)?,
        iv,
        user_id,
        ciphertext,
    )
    .await
    .map_err(|_| ApiFailure::internal("Gagal mendekripsi token Threads"))?;
    String::from_utf8(plain).map_err(|_| ApiFailure::internal("Token Threads rusak"))
}

#[derive(Deserialize, Clone)]
struct AccountRow {
    threads_user_id: String,
    username: String,
    token_ciphertext: String,
    token_issued_at: i64,
    token_expires_at: i64,
    last_refreshed_at: Option<i64>,
    revoked_at: Option<i64>,
}

async fn load_account(db: &D1Database) -> Result<Option<AccountRow>, ApiFailure> {
    Ok(db
        .prepare(
            "SELECT threads_user_id,username,token_ciphertext,token_issued_at,token_expires_at,last_refreshed_at,revoked_at \
             FROM threads_accounts WHERE id='primary'",
        )
        .first::<AccountRow>(None)
        .await?)
}

/// Refresh the long-lived token when it is at least 24h old and either
/// expires within 7 days or was last refreshed over 24h ago.
async fn refresh_token_if_needed(env: &Env, db: &D1Database) -> Result<(), ApiFailure> {
    let Some(account) = load_account(db).await? else {
        return Ok(());
    };
    let now = Utc::now().timestamp();
    if account.revoked_at.is_some() || account.token_ciphertext.is_empty() {
        return Ok(());
    }
    let age = now - account.token_issued_at;
    let due = age >= 86400
        && (account.token_expires_at - now < 7 * 86400
            || account.last_refreshed_at.is_none_or(|at| now - at >= 86400));
    if !due {
        return Ok(());
    }
    let token = decrypt_token(env, &account.threads_user_id, &account.token_ciphertext).await?;
    let url = format!(
        "{GRAPH}/refresh_access_token?grant_type=th_refresh_token&access_token={}",
        urlencoding(&token)
    );
    let body = http_call(Method::Get, &url, None, None, 10000)
        .await
        .map_err(api_failure)?;
    let new_token = body["access_token"]
        .as_str()
        .ok_or_else(|| ApiFailure::internal("Refresh Threads tanpa token"))?;
    let expires_in = body["expires_in"].as_i64().unwrap_or(60 * 86400);
    let ciphertext = encrypt_token(env, &account.threads_user_id, new_token).await?;
    db.prepare(
        "UPDATE threads_accounts SET token_ciphertext=?1,token_expires_at=?2,last_refreshed_at=?3,updated_at=?3 WHERE id='primary'",
    )
    .bind(&[
        d1_str(&ciphertext),
        d1_i64(now + expires_in)?,
        d1_i64(now)?,
    ])?
    .run()
    .await?;
    Ok(())
}

fn urlencoding(value: &str) -> String {
    url::form_urlencoded::Serializer::new(String::new())
        .append_pair("v", value)
        .finish()
        .trim_start_matches("v=")
        .to_owned()
}

// ---------------------------------------------------------------------------
// OAuth connect flow
// ---------------------------------------------------------------------------

async fn oauth_start(
    req: &Request,
    env: &Env,
    db: &D1Database,
) -> Result<Response, ApiFailure> {
    let operator = content_media::require_operator(req, env, db).await?;
    if !operator.can_publish() {
        return Err(ApiFailure::forbidden(
            "Hanya operator penerbit/admin yang dapat menghubungkan Threads",
        ));
    }
    let app_id = var(env, "THREADS_APP_ID").ok_or_else(|| ApiFailure {
        status: 503,
        code: "THREADS_NOT_CONFIGURED",
        message: "Var THREADS_APP_ID belum dikonfigurasi".into(),
    })?;
    let redirect_uri = var(env, "THREADS_REDIRECT_URI").ok_or_else(|| ApiFailure {
        status: 503,
        code: "THREADS_NOT_CONFIGURED",
        message: "Var THREADS_REDIRECT_URI belum dikonfigurasi".into(),
    })?;
    secret(env, "THREADS_APP_SECRET")?;
    encryption_key(env)?;
    let state = URL_SAFE_NO_PAD.encode(
        random_bytes::<32>().map_err(|_| ApiFailure::internal("Gagal membuat state"))?,
    );
    let now = Utc::now().timestamp();
    db.prepare("DELETE FROM threads_oauth_states WHERE expires_at<=?1")
        .bind(&[d1_i64(now)?])?
        .run()
        .await?;
    db.prepare(
        "INSERT INTO threads_oauth_states(state_hash,created_at,expires_at) VALUES(?1,?2,?3)",
    )
    .bind(&[
        d1_str(&hash_mcp_token(&state)),
        d1_i64(now)?,
        d1_i64(now + 600)?,
    ])?
    .run()
    .await?;
    let authorize_url = format!(
        "https://threads.com/oauth/authorize?client_id={}&redirect_uri={}&scope=threads_basic,threads_content_publish&response_type=code&state={}",
        urlencoding(&app_id),
        urlencoding(&redirect_uri),
        urlencoding(&state),
    );
    output(
        200,
        &json!({
            "authorize_url": authorize_url,
            "note": "Buka URL ini, masuk sebagai akun Threads @socio_line (Threads Tester yang sudah accept invite), lalu setujui. Berlaku 10 menit.",
        }),
    )
}

async fn oauth_callback(
    req: &Request,
    env: &Env,
    db: &D1Database,
) -> Result<Response, ApiFailure> {
    let query: HashMap<String, String> = req.url()?.query_pairs().into_owned().collect();
    let code = query.get("code").cloned().unwrap_or_default();
    let state = query.get("state").cloned().unwrap_or_default();
    if code.is_empty() || state.is_empty() {
        return Err(ApiFailure::bad_request("Callback Threads tidak lengkap"));
    }
    let now = Utc::now().timestamp();
    let consumed = db
        .prepare(
            "UPDATE threads_oauth_states SET used_at=?1 WHERE state_hash=?2 AND used_at IS NULL AND expires_at>?1 RETURNING state_hash",
        )
        .bind(&[d1_i64(now)?, d1_str(&hash_mcp_token(&state))])?
        .first::<String>(Some("state_hash"))
        .await?;
    if consumed.is_none() {
        return Err(ApiFailure::bad_request(
            "State Threads tidak valid atau kedaluwarsa; mulai lagi dari oauth/start",
        ));
    }
    let app_id = var(env, "THREADS_APP_ID").unwrap_or_default();
    let redirect_uri = var(env, "THREADS_REDIRECT_URI").unwrap_or_default();
    let app_secret = secret(env, "THREADS_APP_SECRET")?;
    let short = http_call(
        Method::Post,
        &format!("{GRAPH}/oauth/access_token"),
        Some(&[
            ("client_id", app_id.as_str()),
            ("client_secret", app_secret.as_str()),
            ("grant_type", "authorization_code"),
            ("redirect_uri", redirect_uri.as_str()),
            ("code", code.as_str()),
        ]),
        None,
        15000,
    )
    .await
    .map_err(api_failure)?;
    let short_token = short["access_token"]
        .as_str()
        .ok_or_else(|| ApiFailure::internal("Threads tidak mengembalikan token"))?
        .to_owned();
    let long_url = format!(
        "{GRAPH}/access_token?grant_type=th_exchange_token&client_secret={}&access_token={}",
        urlencoding(&app_secret),
        urlencoding(&short_token),
    );
    let long = http_call(Method::Get, &long_url, None, None, 15000)
        .await
        .map_err(api_failure)?;
    let long_token = long["access_token"]
        .as_str()
        .ok_or_else(|| ApiFailure::internal("Threads tidak mengembalikan token jangka panjang"))?
        .to_owned();
    let expires_in = long["expires_in"].as_i64().unwrap_or(60 * 86400);
    let me = http_call(
        Method::Get,
        &format!("{GRAPH}/v1.0/me?fields=id,username"),
        None,
        Some(&long_token),
        10000,
    )
    .await
    .map_err(api_failure)?;
    let user_id = me["id"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| me["id"].as_i64().map(|id| id.to_string()))
        .ok_or_else(|| ApiFailure::internal("Threads tidak mengembalikan id akun"))?;
    let username = me["username"].as_str().unwrap_or("").to_owned();
    if let Some(expected) = var(env, "THREADS_EXPECTED_USERNAME") {
        if !username.eq_ignore_ascii_case(&expected) {
            return Err(ApiFailure::forbidden(format!(
                "Akun Threads @{username} bukan akun yang diharapkan (@{expected}); token tidak disimpan"
            )));
        }
    }
    let ciphertext = encrypt_token(env, &user_id, &long_token).await?;
    db.prepare(
        "INSERT INTO threads_accounts(id,threads_user_id,username,token_ciphertext,token_issued_at,token_expires_at,last_refreshed_at,revoked_at,created_at,updated_at) \
         VALUES('primary',?1,?2,?3,?4,?5,NULL,NULL,?4,?4) \
         ON CONFLICT(id) DO UPDATE SET threads_user_id=excluded.threads_user_id,username=excluded.username, \
         token_ciphertext=excluded.token_ciphertext,token_issued_at=excluded.token_issued_at, \
         token_expires_at=excluded.token_expires_at,last_refreshed_at=NULL,revoked_at=NULL,updated_at=excluded.updated_at",
    )
    .bind(&[
        d1_str(&user_id),
        d1_str(&username),
        d1_str(&ciphertext),
        d1_i64(now)?,
        d1_i64(now + expires_in)?,
    ])?
    .run()
    .await?;
    db.prepare(
        "UPDATE threads_autopost_jobs SET state='queued',next_attempt_at=?1,updated_at=?1 WHERE state='paused_auth'",
    )
    .bind(&[d1_i64(now)?])?
    .run()
    .await?;
    let res = Response::from_html(format!(
        "<!doctype html><html lang=id><meta charset=utf-8><title>Threads terhubung</title><h1>Threads @{} terhubung</h1><p>Token jangka panjang tersimpan terenkripsi. Autopost antrean aktif.</p></html>",
        username
    ))?;
    res.headers().set("Cache-Control", "no-store")?;
    Ok(res)
}

/// Verify a Meta signed_request (deauthorize / data-deletion callbacks).
fn verify_signed_request(signed: &str, app_secret: &str) -> Option<Value> {
    let (signature, payload) = signed.split_once('.')?;
    let given = URL_SAFE_NO_PAD.decode(signature).ok()?;
    let payload_bytes = URL_SAFE_NO_PAD.decode(payload).ok()?;
    let mut mac = Hmac::<Sha256>::new_from_slice(app_secret.as_bytes()).ok()?;
    mac.update(payload.as_bytes());
    let expected = mac.finalize().into_bytes();
    if !constant_time_eq(&given, &expected) {
        return None;
    }
    serde_json::from_slice(&payload_bytes).ok()
}

async fn signed_callback(
    req: &mut Request,
    env: &Env,
    db: &D1Database,
    deletion: bool,
    origin: &str,
) -> Result<Response, ApiFailure> {
    let body = req.bytes().await?;
    if body.len() > 8192 {
        return Err(ApiFailure::bad_request("Callback tidak valid"));
    }
    let fields: HashMap<String, String> =
        url::form_urlencoded::parse(&body).into_owned().collect();
    let signed = fields.get("signed_request").cloned().unwrap_or_default();
    let app_secret = secret(env, "THREADS_APP_SECRET")?;
    let payload = verify_signed_request(&signed, &app_secret)
        .ok_or_else(|| ApiFailure::unauthorized("signed_request tidak valid"))?;
    let user_id = payload["user_id"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| payload["user_id"].as_i64().map(|id| id.to_string()))
        .unwrap_or_default();
    let now = Utc::now().timestamp();
    if let Some(account) = load_account(db).await? {
        if account.threads_user_id == user_id {
            if deletion {
                db.prepare(
                    "UPDATE threads_accounts SET token_ciphertext='',revoked_at=?1,updated_at=?1 WHERE id='primary'",
                )
                .bind(&[d1_i64(now)?])?
                .run()
                .await?;
            } else {
                db.prepare(
                    "UPDATE threads_accounts SET revoked_at=?1,updated_at=?1 WHERE id='primary'",
                )
                .bind(&[d1_i64(now)?])?
                .run()
                .await?;
            }
            db.prepare(
                "UPDATE threads_autopost_jobs SET state='paused_auth',updated_at=?1 \
                 WHERE state IN ('queued','validating','creating_children','children_ready','creating_parent','parent_ready','retryable_failed','quota_deferred')",
            )
            .bind(&[d1_i64(now)?])?
            .run()
            .await?;
        }
    }
    if deletion {
        output(
            200,
            &json!({
                "url": format!("{origin}/api/threads/data-deletion/status"),
                "confirmation_code": hash_mcp_token(&user_id)[..16].to_owned(),
            }),
        )
    } else {
        output(200, &json!({"ok": true}))
    }
}

// ---------------------------------------------------------------------------
// Enqueue + status
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct MediaAssetRow {
    kind: String,
    content_type: String,
    byte_size: i64,
    sha256: String,
}

async fn enqueue(
    req: &mut Request,
    env: &Env,
    db: &D1Database,
    origin: &str,
) -> Result<Response, ApiFailure> {
    let operator = content_media::require_operator(req, env, db).await?;
    if !operator.can_publish() {
        return Err(ApiFailure::forbidden(
            "Hanya operator penerbit/admin yang dapat mengantre Threads",
        ));
    }
    let body_bytes = req.bytes().await?;
    if body_bytes.len() > 65536 {
        return Err(ApiFailure::bad_request("Payload antrean terlalu besar"));
    }
    let args: Value =
        serde_json::from_slice(&body_bytes).map_err(|_| ApiFailure::bad_request("JSON tidak valid"))?;
    let caption = args["caption"]
        .as_str()
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .ok_or_else(|| ApiFailure::bad_request("caption wajib diisi"))?
        .to_owned();
    if caption.chars().count() > 500 {
        return Err(ApiFailure::bad_request(
            "Caption Threads maksimal 500 karakter",
        ));
    }
    let media_input = args["media"].as_array().cloned().unwrap_or_default();
    if media_input.len() > 20 {
        return Err(ApiFailure::bad_request("Carousel Threads maksimal 20 media"));
    }
    // Resolve media references to public URLs; media_id entries are checked
    // against the registry (kind, type, Threads size limits) and made public.
    let mut media: Vec<Value> = Vec::new();
    let mut media_hashes: Vec<String> = Vec::new();
    for item in &media_input {
        let kind = item["kind"].as_str().unwrap_or("");
        if !matches!(kind, "image" | "video") {
            return Err(ApiFailure::bad_request("media.kind harus image atau video"));
        }
        let (url, sha256, media_id) = if let Some(media_id) = item["media_id"].as_str() {
            let row = db
                .prepare("SELECT kind,content_type,byte_size,sha256 FROM media_assets WHERE id=?1")
                .bind(&[d1_str(media_id)])?
                .first::<MediaAssetRow>(None)
                .await?
                .ok_or_else(|| ApiFailure::not_found("media_id tidak ditemukan"))?;
            if kind == "image"
                && (row.kind != "image" && row.kind != "poster"
                    || !matches!(row.content_type.as_str(), "image/jpeg" | "image/png")
                    || row.byte_size > 8 * 1024 * 1024)
            {
                return Err(ApiFailure::bad_request(
                    "Slide Threads harus JPEG/PNG maksimal 8MB dari registry media",
                ));
            }
            if kind == "video"
                && (row.kind != "video"
                    || !matches!(row.content_type.as_str(), "video/mp4" | "video/quicktime"))
            {
                return Err(ApiFailure::bad_request(
                    "Video Threads harus MP4/MOV dari registry media",
                ));
            }
            db.prepare("UPDATE media_assets SET public=1 WHERE id=?1")
                .bind(&[d1_str(media_id)])?
                .run()
                .await?;
            (
                content_media::media_url(origin, media_id),
                row.sha256,
                Some(media_id.to_owned()),
            )
        } else if let Some(url) = item["url"].as_str() {
            if !url.starts_with("https://") {
                return Err(ApiFailure::bad_request("media.url harus HTTPS publik"));
            }
            (url.to_owned(), String::new(), None)
        } else {
            return Err(ApiFailure::bad_request("Setiap media wajib media_id atau url"));
        };
        let cover_url = if let Some(cover_id) = item["cover_media_id"].as_str() {
            db.prepare("UPDATE media_assets SET public=1 WHERE id=?1")
                .bind(&[d1_str(cover_id)])?
                .run()
                .await?;
            Some(content_media::media_url(origin, cover_id))
        } else {
            item["cover_url"].as_str().map(str::to_owned)
        };
        media_hashes.push(if sha256.is_empty() { url.clone() } else { sha256.clone() });
        media.push(json!({
            "kind": kind, "url": url, "cover_url": cover_url,
            "media_id": media_id, "sha256": sha256,
            "feature_key": item["feature_key"],
        }));
    }
    let video_count = media.iter().filter(|m| m["kind"] == "video").count();
    if video_count > 0 && media.len() != 1 {
        return Err(ApiFailure::bad_request(
            "Video Threads/Reels harus satu-satunya media dalam job",
        ));
    }
    let format = match (media.len(), video_count) {
        (0, _) => "text",
        (1, 1) => "reels_video",
        (1, _) => "image",
        _ => "carousel",
    };
    if let Some(requested) = args["format"].as_str() {
        if requested != format {
            return Err(ApiFailure::bad_request(format!(
                "format {requested} tidak cocok dengan media (terdeteksi {format}); ikuti jadwal format slot"
            )));
        }
    }
    let feature_keys = content_media::parse_feature_keys(&args)?;
    let qa = args.get("qa").cloned().unwrap_or_else(|| json!({}));
    if format == "reels_video" {
        content_media::validate_video_qa(&qa)?;
    }
    let backing =
        content_media::verify_feature_gate(db, &feature_keys, &caption, &qa).await?;
    let scenario_key = args["scenario_key"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 200)
        .map(str::to_owned);
    let slot = args["slot"].as_str().unwrap_or("");
    let idempotency_key = args["idempotency_key"]
        .as_str()
        .filter(|k| !k.trim().is_empty() && k.len() <= 200)
        .map(str::to_owned)
        .unwrap_or_else(|| {
            content_media::sha256_hex(
                format!("{slot}|{caption}|{}", media_hashes.join(",")).as_bytes(),
            )
        });
    if let Some(existing) = job_by_idempotency(db, &idempotency_key).await? {
        return output(200, &json!({"job": existing, "existing": true}));
    }
    // Dedupe rotation: never run the same scenario twice in a row.
    if let Some(scenario) = &scenario_key {
        let last_scenario = db
            .prepare(
                "SELECT scenario_key FROM threads_autopost_jobs \
                 WHERE state <> 'terminal_failed' ORDER BY created_at DESC LIMIT 1",
            )
            .first::<Option<String>>(Some("scenario_key"))
            .await?
            .flatten();
        if last_scenario.as_deref() == Some(scenario.as_str()) {
            return Err(ApiFailure::conflict(format!(
                "Skenario '{scenario}' baru saja dipakai; rotasikan ke fitur/sudut lain agar tidak mengulang berurutan"
            )));
        }
    }
    let mut asset_ids: Vec<Value> = backing
        .iter()
        .filter_map(|b| b["feature_asset_id"].as_str().map(|id| json!(id)))
        .collect();
    for item in &media {
        if let Some(id) = item["media_id"].as_str() {
            asset_ids.push(json!(id));
        }
    }
    let id = new_uuid_v7();
    let now = Utc::now().timestamp();
    let voiceover_status = if format == "reels_video" {
        "present"
    } else {
        "not_applicable"
    };
    db.prepare(
        "INSERT INTO threads_autopost_jobs(id,idempotency_key,caption,format,scenario_key,asset_ids,voiceover_status,subtitle_status,media_json,feature_keys,qa_json,state,created_at,updated_at) \
         VALUES(?1,?2,?3,?4,?5,?6,?7,?7,?8,?9,?10,'queued',?11,?11)",
    )
    .bind(&[
        d1_str(&id),
        d1_str(&idempotency_key),
        d1_str(&caption),
        d1_str(format),
        d1_opt_str(scenario_key.as_deref()),
        d1_str(&json!(asset_ids).to_string()),
        d1_str(voiceover_status),
        d1_str(&json!(media).to_string()),
        d1_str(&json!(feature_keys).to_string()),
        d1_str(&qa.to_string()),
        d1_i64(now)?,
    ])?
    .run()
    .await?;
    let job = job_by_id(db, &id).await?;
    output(201, &json!({"job": job, "existing": false}))
}

async fn job_by_idempotency(db: &D1Database, key: &str) -> Result<Option<Value>, ApiFailure> {
    Ok(db
        .prepare("SELECT * FROM threads_autopost_jobs WHERE idempotency_key=?1")
        .bind(&[d1_str(key)])?
        .first::<Value>(None)
        .await?)
}

async fn job_by_id(db: &D1Database, id: &str) -> Result<Value, ApiFailure> {
    db.prepare("SELECT * FROM threads_autopost_jobs WHERE id=?1")
        .bind(&[d1_str(id)])?
        .first::<Value>(None)
        .await?
        .ok_or_else(|| ApiFailure::not_found("Job Threads tidak ditemukan"))
}

async fn retry_job(
    req: &mut Request,
    env: &Env,
    db: &D1Database,
    id: &str,
) -> Result<Response, ApiFailure> {
    let operator = content_media::require_operator(req, env, db).await?;
    if !operator.can_publish() {
        return Err(ApiFailure::forbidden("Hanya operator penerbit/admin"));
    }
    let body: Value = req.json().await.unwrap_or_else(|_| json!({}));
    let job = job_by_id(db, id).await?;
    let state = job["state"].as_str().unwrap_or("");
    let allowed = match state {
        "retryable_failed" | "quota_deferred" | "paused_auth" | "terminal_failed" => true,
        // A publish call whose outcome is unknown must never be blindly
        // retried: the operator first confirms it did not appear on Threads.
        "unknown_publish" => body["confirm_not_published"].as_bool() == Some(true),
        _ => false,
    };
    if !allowed {
        return Err(ApiFailure::conflict(format!(
            "Job berstatus {state} tidak dapat diantre ulang{}",
            if state == "unknown_publish" {
                " tanpa confirm_not_published=true setelah memeriksa akun Threads"
            } else {
                ""
            }
        )));
    }
    let now = Utc::now().timestamp();
    db.prepare(
        "UPDATE threads_autopost_jobs SET state='queued',attempts=0,next_attempt_at=?1,lease_until=0,updated_at=?1 WHERE id=?2",
    )
    .bind(&[d1_i64(now)?, d1_str(id)])?
    .run()
    .await?;
    output(200, &json!({"job": job_by_id(db, id).await?}))
}

// ---------------------------------------------------------------------------
// Dispatcher state machine
// ---------------------------------------------------------------------------

#[derive(Deserialize, Clone)]
struct JobRow {
    id: String,
    caption: String,
    format: String,
    media_json: String,
    state: String,
    child_container_ids: String,
    parent_container_id: Option<String>,
    attempts: i64,
}

async fn set_job_state(
    db: &D1Database,
    id: &str,
    state: &str,
    last_error: Option<&str>,
    next_attempt_at: i64,
) -> Result<(), ApiFailure> {
    let now = Utc::now().timestamp();
    db.prepare(
        "UPDATE threads_autopost_jobs SET state=?1,last_error=?2,next_attempt_at=?3,lease_until=0,updated_at=?4 WHERE id=?5",
    )
    .bind(&[
        d1_str(state),
        d1_opt_str(last_error),
        d1_i64(next_attempt_at)?,
        d1_i64(now)?,
        d1_str(id),
    ])?
    .run()
    .await?;
    Ok(())
}

struct ThreadsClient {
    user_id: String,
    token: String,
}

impl ThreadsClient {
    async fn create_container(
        &self,
        params: Vec<(&str, String)>,
    ) -> Result<String, ThreadsError> {
        let form: Vec<(&str, &str)> = params.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let body = http_call(
            Method::Post,
            &format!("{GRAPH}/v1.0/{}/threads", self.user_id),
            Some(&form),
            Some(&self.token),
            15000,
        )
        .await?;
        body["id"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| ThreadsError::Transport("Container Threads tanpa id".into()))
    }

    async fn container_status(&self, container_id: &str) -> Result<String, ThreadsError> {
        let body = http_call(
            Method::Get,
            &format!("{GRAPH}/v1.0/{container_id}?fields=status,error_message"),
            None,
            Some(&self.token),
            10000,
        )
        .await?;
        Ok(body["status"].as_str().unwrap_or("IN_PROGRESS").to_owned())
    }

    /// Poll until FINISHED. Ok(false) means still processing after the budget;
    /// the caller persists ids and resumes on the next dispatch.
    async fn wait_finished(&self, container_id: &str) -> Result<bool, ThreadsError> {
        for attempt in 0..6 {
            match self.container_status(container_id).await?.as_str() {
                "FINISHED" => return Ok(true),
                "ERROR" | "EXPIRED" => {
                    return Err(ThreadsError::Http(
                        400,
                        json!({"error": {"message": format!("Container {container_id} ERROR/EXPIRED"), "code": 0}}),
                    ))
                }
                _ => {
                    if attempt < 5 {
                        Delay::from(std::time::Duration::from_secs(5)).await;
                    }
                }
            }
        }
        Ok(false)
    }
}

async fn process_job(env: &Env, db: &D1Database, job: &JobRow) -> Result<(), ApiFailure> {
    let now = Utc::now().timestamp();
    let account = load_account(db).await?;
    let Some(account) = account.filter(|a| {
        a.revoked_at.is_none() && !a.token_ciphertext.is_empty() && a.token_expires_at > now
    }) else {
        return set_job_state(
            db,
            &job.id,
            "paused_auth",
            Some("Akun Threads belum terhubung atau token kedaluwarsa; hubungkan ulang"),
            now + 3600,
        )
        .await;
    };
    let token = match decrypt_token(env, &account.threads_user_id, &account.token_ciphertext).await
    {
        Ok(token) => token,
        Err(error) => {
            return set_job_state(db, &job.id, "paused_auth", Some(&error.message), now + 3600)
                .await
        }
    };
    let client = ThreadsClient {
        user_id: account.threads_user_id.clone(),
        token,
    };
    let media: Vec<Value> = serde_json::from_str(&job.media_json).unwrap_or_default();
    let result = run_job(db, &client, job, &media).await;
    match result {
        Ok(()) => Ok(()),
        Err(error) => {
            let state = if job.state == "publishing" || error.1 {
                // The publish call itself may have succeeded server-side.
                "unknown_publish"
            } else {
                classify(&error.0, job.attempts)
            };
            let next = match state {
                "quota_deferred" | "paused_auth" => now + 3600,
                "retryable_failed" => now + (60_i64 << job.attempts.min(6)).min(3600),
                _ => now,
            };
            set_job_state(db, &job.id, state, Some(&error.0.message()), next).await
        }
    }
}

/// Returns Err((error, publish_outcome_unknown)).
async fn run_job(
    db: &D1Database,
    client: &ThreadsClient,
    job: &JobRow,
    media: &[Value],
) -> Result<(), (ThreadsError, bool)> {
    let now = Utc::now().timestamp();
    // Quota: 250 posts / 24h per account.
    let quota = http_call(
        Method::Get,
        &format!(
            "{GRAPH}/v1.0/{}/threads_publishing_limit?fields=quota_usage,config",
            client.user_id
        ),
        None,
        Some(&client.token),
        10000,
    )
    .await
    .map_err(|e| (e, false))?;
    let usage = quota["data"][0]["quota_usage"].as_i64().unwrap_or(0);
    let limit = quota["data"][0]["config"]["quota_total"]
        .as_i64()
        .unwrap_or(250);
    if usage >= limit {
        set_job_state(
            db,
            &job.id,
            "quota_deferred",
            Some(&format!("Kuota Threads {usage}/{limit} tercapai")),
            now + 3600,
        )
        .await
        .map_err(|e| (ThreadsError::Transport(e.message), false))?;
        return Ok(());
    }

    let is_carousel = media.len() > 1;
    let mut child_ids: Vec<Option<String>> =
        serde_json::from_str(&job.child_container_ids).unwrap_or_default();
    child_ids.resize(media.len(), None);
    let mut parent_id = job.parent_container_id.clone();

    if is_carousel {
        set_job_state(db, &job.id, "creating_children", None, now)
            .await
            .map_err(|e| (ThreadsError::Transport(e.message), false))?;
        for (index, item) in media.iter().enumerate() {
            if child_ids[index].is_none() {
                let id = client
                    .create_container(vec![
                        ("media_type", "IMAGE".into()),
                        ("image_url", item["url"].as_str().unwrap_or("").into()),
                        ("is_carousel_item", "true".into()),
                    ])
                    .await
                    .map_err(|e| (e, false))?;
                child_ids[index] = Some(id);
                persist_children(db, &job.id, &child_ids).await?;
            }
            let container = child_ids[index].clone().unwrap_or_default();
            match client.wait_finished(&container).await {
                Ok(true) => {}
                Ok(false) => {
                    return defer(db, job, "Container anak masih diproses Threads").await;
                }
                Err(error) => {
                    // Expired/errored child containers are recreated once per
                    // dispatch; the persisted id is cleared so resume rebuilds.
                    child_ids[index] = None;
                    persist_children(db, &job.id, &child_ids).await?;
                    return Err((error, false));
                }
            }
        }
        set_job_state(db, &job.id, "children_ready", None, now)
            .await
            .map_err(|e| (ThreadsError::Transport(e.message), false))?;
    }

    if parent_id.is_none() {
        set_job_state(db, &job.id, "creating_parent", None, now)
            .await
            .map_err(|e| (ThreadsError::Transport(e.message), false))?;
        let params: Vec<(&str, String)> = if is_carousel {
            vec![
                ("media_type", "CAROUSEL".into()),
                (
                    "children",
                    child_ids
                        .iter()
                        .filter_map(|id| id.clone())
                        .collect::<Vec<_>>()
                        .join(","),
                ),
                ("text", job.caption.clone()),
            ]
        } else if media.len() == 1 && media[0]["kind"] == "video" {
            let mut params = vec![
                ("media_type", "VIDEO".into()),
                ("video_url", media[0]["url"].as_str().unwrap_or("").into()),
                ("text", job.caption.clone()),
            ];
            if let Some(cover) = media[0]["cover_url"].as_str() {
                params.push(("cover_url", cover.into()));
            }
            params
        } else if media.len() == 1 {
            vec![
                ("media_type", "IMAGE".into()),
                ("image_url", media[0]["url"].as_str().unwrap_or("").into()),
                ("text", job.caption.clone()),
            ]
        } else {
            vec![
                ("media_type", "TEXT".into()),
                ("text", job.caption.clone()),
            ]
        };
        let id = client
            .create_container(params)
            .await
            .map_err(|e| (e, false))?;
        parent_id = Some(id.clone());
        db.prepare(
            "UPDATE threads_autopost_jobs SET parent_container_id=?1,updated_at=?2 WHERE id=?3",
        )
        .bind(&[d1_str(&id), d1_i64(Utc::now().timestamp())?, d1_str(&job.id)])
        .map_err(|e| (ThreadsError::Transport(e.message), false))?
        .run()
        .await
        .map_err(|e| (ThreadsError::Transport(e.to_string()), false))?;
    }
    let parent = parent_id.unwrap_or_default();
    match client.wait_finished(&parent).await {
        Ok(true) => {}
        Ok(false) => return defer(db, job, "Container induk masih diproses Threads").await,
        Err(error) => {
            db.prepare(
                "UPDATE threads_autopost_jobs SET parent_container_id=NULL,updated_at=?1 WHERE id=?2",
            )
            .bind(&[d1_i64(Utc::now().timestamp())?, d1_str(&job.id)])
            .map_err(|e| (ThreadsError::Transport(e.message), false))?
            .run()
            .await
            .map_err(|e| (ThreadsError::Transport(e.to_string()), false))?;
            return Err((error, false));
        }
    }
    set_job_state(db, &job.id, "parent_ready", None, now)
        .await
        .map_err(|e| (ThreadsError::Transport(e.message), false))?;

    // Persist `publishing` before the call: if the Worker dies or the call
    // times out, the job lands in unknown_publish instead of reposting.
    set_job_state(db, &job.id, "publishing", None, now)
        .await
        .map_err(|e| (ThreadsError::Transport(e.message), false))?;
    let published = http_call(
        Method::Post,
        &format!("{GRAPH}/v1.0/{}/threads_publish", client.user_id),
        Some(&[("creation_id", parent.as_str())]),
        Some(&client.token),
        20000,
    )
    .await;
    let published = match published {
        Ok(body) => body,
        Err(ThreadsError::Transport(message)) => {
            return Err((ThreadsError::Transport(message), true));
        }
        Err(error) => return Err((error, false)),
    };
    let published_id = published["id"].as_str().unwrap_or("").to_owned();
    let permalink = if published_id.is_empty() {
        None
    } else {
        http_call(
            Method::Get,
            &format!("{GRAPH}/v1.0/{published_id}?fields=permalink"),
            None,
            Some(&client.token),
            10000,
        )
        .await
        .ok()
        .and_then(|body| body["permalink"].as_str().map(str::to_owned))
    };
    db.prepare(
        "UPDATE threads_autopost_jobs SET state='published',published_id=?1,published_url=?2,last_error=NULL,lease_until=0,updated_at=?3 WHERE id=?4",
    )
    .bind(&[
        d1_opt_str(Some(published_id.as_str()).filter(|s| !s.is_empty())),
        d1_opt_str(permalink.as_deref()),
        d1_i64(Utc::now().timestamp())?,
        d1_str(&job.id),
    ])
    .map_err(|e| (ThreadsError::Transport(e.message), false))?
    .run()
    .await
    .map_err(|e| (ThreadsError::Transport(e.to_string()), false))?;
    Ok(())
}

async fn persist_children(
    db: &D1Database,
    job_id: &str,
    child_ids: &[Option<String>],
) -> Result<(), (ThreadsError, bool)> {
    db.prepare(
        "UPDATE threads_autopost_jobs SET child_container_ids=?1,updated_at=?2 WHERE id=?3",
    )
    .bind(&[
        d1_str(&json!(child_ids).to_string()),
        d1_i64(Utc::now().timestamp())?,
        d1_str(job_id),
    ])
    .map_err(|e| (ThreadsError::Transport(e.message), false))?
    .run()
    .await
    .map_err(|e| (ThreadsError::Transport(e.to_string()), false))?;
    Ok(())
}

async fn defer(
    db: &D1Database,
    job: &JobRow,
    reason: &str,
) -> Result<(), (ThreadsError, bool)> {
    set_job_state(
        db,
        &job.id,
        "retryable_failed",
        Some(reason),
        Utc::now().timestamp() + 300,
    )
    .await
    .map_err(|e| (ThreadsError::Transport(e.message), false))
}

/// Claim and process due jobs. Called from the */5 cron and the manual
/// dispatch endpoint. One job's failure never blocks the others.
pub async fn dispatch(env: &Env, db: &D1Database) -> Result<Value, ApiFailure> {
    if let Err(error) = refresh_token_if_needed(env, db).await {
        worker::console_error!("Threads token refresh failed: {}", error.message);
    }
    let now = Utc::now().timestamp();
    let due = db
        .prepare(
            "SELECT id,caption,format,media_json,state,child_container_ids,parent_container_id,attempts \
             FROM threads_autopost_jobs \
             WHERE state IN ('queued','validating','creating_children','children_ready','creating_parent','parent_ready','retryable_failed','quota_deferred','paused_auth') \
             AND next_attempt_at<=?1 AND lease_until<?1 \
             ORDER BY created_at LIMIT 3",
        )
        .bind(&[d1_i64(now)?])?
        .all()
        .await?
        .results::<JobRow>()?;
    let mut processed = Vec::new();
    for mut job in due {
        // Lease claim: only the dispatcher that flips the lease processes it.
        let claimed = db
            .prepare(
                "UPDATE threads_autopost_jobs SET lease_until=?1,attempts=attempts+1,updated_at=?2 \
                 WHERE id=?3 AND lease_until<?2 RETURNING id",
            )
            .bind(&[d1_i64(now + 900)?, d1_i64(now)?, d1_str(&job.id)])?
            .first::<String>(Some("id"))
            .await?;
        if claimed.is_none() {
            continue;
        }
        job.attempts += 1;
        if let Err(error) = process_job(env, db, &job).await {
            worker::console_error!("Threads job {} failed: {}", job.id, error.message);
            let _ = set_job_state(
                db,
                &job.id,
                "retryable_failed",
                Some(&error.message),
                Utc::now().timestamp() + 300,
            )
            .await;
        }
        processed.push(json!({"id": job.id, "job": job_by_id(db, &job.id).await?}));
    }
    Ok(json!({"processed": processed}))
}

pub async fn cron_tick(env: &Env) {
    if let Ok(db) = env.d1("DB") {
        if let Err(error) = dispatch(env, &db).await {
            worker::console_error!("Threads dispatch failed: {}", error.message);
        }
    }
}

pub async fn handle(
    req: &mut Request,
    env: &Env,
    path: &str,
    origin: &str,
) -> Result<Response, ApiFailure> {
    let origin = content_media::public_origin(env, origin);
    let db = env.d1("DB")?;
    match (req.method(), path) {
        (Method::Get, "/api/threads/oauth/start") => oauth_start(req, env, &db).await,
        (Method::Get, "/api/threads/oauth/callback") => oauth_callback(req, env, &db).await,
        (Method::Post, "/api/threads/deauthorize") => {
            signed_callback(req, env, &db, false, &origin).await
        }
        (Method::Post, "/api/threads/data-deletion") => {
            signed_callback(req, env, &db, true, &origin).await
        }
        (Method::Get, "/api/threads/data-deletion/status") => {
            output(200, &json!({"status": "data token Threads dihapus dari sistem"}))
        }
        (Method::Post, "/api/threads/jobs") => enqueue(req, env, &db, &origin).await,
        (Method::Get, "/api/threads/jobs") => {
            let operator = content_media::require_operator(req, env, &db).await?;
            if !operator.can_publish() {
                return Err(ApiFailure::forbidden("Hanya operator penerbit/admin"));
            }
            let rows = db
                .prepare("SELECT * FROM threads_autopost_jobs ORDER BY created_at DESC LIMIT 50")
                .all()
                .await?
                .results::<Value>()?;
            let account = load_account(&db).await?.map(|a| {
                json!({
                    "username": a.username,
                    "token_expires_at": a.token_expires_at,
                    "revoked": a.revoked_at.is_some(),
                })
            });
            output(200, &json!({"account": account, "jobs": rows}))
        }
        (Method::Post, "/api/threads/dispatch") => {
            let operator = content_media::require_operator(req, env, &db).await?;
            if !operator.can_publish() {
                return Err(ApiFailure::forbidden("Hanya operator penerbit/admin"));
            }
            output(200, &dispatch(env, &db).await?)
        }
        (Method::Get, p) if p.starts_with("/api/threads/jobs/") => {
            let operator = content_media::require_operator(req, env, &db).await?;
            if !operator.can_publish() {
                return Err(ApiFailure::forbidden("Hanya operator penerbit/admin"));
            }
            output(
                200,
                &json!({"job": job_by_id(&db, p.trim_start_matches("/api/threads/jobs/")).await?}),
            )
        }
        (Method::Post, p) if p.starts_with("/api/threads/jobs/") && p.ends_with("/retry") => {
            let id = p
                .trim_start_matches("/api/threads/jobs/")
                .trim_end_matches("/retry");
            retry_job(req, env, &db, id).await
        }
        _ => Err(ApiFailure::not_found("Rute Threads tidak tersedia")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_request_verification() {
        let secret = "test-app-secret";
        let payload = URL_SAFE_NO_PAD.encode(br#"{"user_id":"12345","algorithm":"HMAC-SHA256"}"#);
        let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(payload.as_bytes());
        let signature = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
        let signed = format!("{signature}.{payload}");
        let parsed = verify_signed_request(&signed, secret).unwrap();
        assert_eq!(parsed["user_id"], "12345");
        assert!(verify_signed_request(&signed, "wrong-secret").is_none());
        assert!(verify_signed_request("garbage", secret).is_none());
    }

    #[test]
    fn error_classification() {
        let auth = ThreadsError::Http(401, json!({"error":{"code":190}}));
        assert_eq!(classify(&auth, 1), "paused_auth");
        let quota = ThreadsError::Http(429, json!({"error":{"code":32}}));
        assert_eq!(classify(&quota, 1), "quota_deferred");
        let other = ThreadsError::Http(500, json!({}));
        assert_eq!(classify(&other, 1), "retryable_failed");
        assert_eq!(classify(&other, MAX_ATTEMPTS), "terminal_failed");
    }
}
