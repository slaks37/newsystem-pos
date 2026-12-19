//! Self-hosted content media (R2), the verified real-feature asset registry,
//! and the QA gate that holds feature-claiming content until a real
//! screenshot/recording of that feature is registered and verified.
//!
//! Rule (owner, 2026-12-19): whenever narration, a scene, or a slide needs a
//! real NewSystem POS feature, the content must use a real feature
//! image/screenshot/recording — never generic or invented UI. Carousel,
//! video, and blog all draw from the same registry.

use crate::{
    db::{d1_i64, d1_opt_str, d1_str, ApiFailure},
    json_response,
};
use chrono::Utc;
use newsystem_pos_mcp_tools::hash_mcp_token;
use newsystem_pos_platform_intelligence::PlatformRole;
use newsystem_pos_security::constant_time_eq;
use newsystem_pos_shared_types::new_uuid_v7;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use worker::{D1Database, Env, Method, Request, Response};

pub const FEATURE_KEYS: [&str; 6] = [
    "menu_photo_to_products",
    "receipt_photo_stock",
    "offline_cashier",
    "stock_opname",
    "hpp_calculator",
    "team_roles_outlets",
];

const IMAGE_MAX_BYTES: usize = 8 * 1024 * 1024;
const VIDEO_MAX_BYTES: usize = 64 * 1024 * 1024;

pub fn handles(path: &str) -> bool {
    path.starts_with("/media/")
        || path == "/api/v1/media/upload"
        || path == "/api/v1/feature-assets"
        || path.starts_with("/api/v1/feature-assets/")
}

pub fn public_origin(env: &Env, origin: &str) -> String {
    if env
        .var("APP_ENV")
        .is_ok_and(|mode| mode.to_string() == "production")
    {
        "https://pos.newsystem.space".into()
    } else {
        origin.to_owned()
    }
}

pub fn media_url(origin: &str, id: &str) -> String {
    format!("{origin}/media/{id}")
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Platform-role capability mapping shared by Blog MCP, media, and Threads.
/// Mirrors ecosystem_api::platform_to_marketing_role.
pub fn role_can_create_draft(role: PlatformRole) -> bool {
    matches!(
        role,
        PlatformRole::PlatformOwner
            | PlatformRole::MarketingAdmin
            | PlatformRole::ContentEditor
            | PlatformRole::ContentWriter
    )
}

pub fn role_can_publish(role: PlatformRole) -> bool {
    matches!(
        role,
        PlatformRole::PlatformOwner
            | PlatformRole::MarketingAdmin
            | PlatformRole::ContentEditor
            | PlatformRole::ContentPublisher
    )
}

pub struct Operator {
    pub platform_user_id: Option<String>,
    pub role: Option<PlatformRole>,
    pub via_admin_token: bool,
}

impl Operator {
    pub fn can_create_draft(&self) -> bool {
        self.via_admin_token || self.role.is_some_and(role_can_create_draft)
    }
    pub fn can_publish(&self) -> bool {
        self.via_admin_token || self.role.is_some_and(role_can_publish)
    }
    pub fn actor_label(&self) -> String {
        self.platform_user_id
            .clone()
            .unwrap_or_else(|| "admin-api-token".into())
    }
}

/// Authenticate an internal operator: either the ADMIN_API_TOKEN secret in
/// X-Admin-Token (automation) or a platform session Bearer token obtained via
/// the existing platform login + MFA flow.
pub async fn require_operator(
    req: &Request,
    env: &Env,
    db: &D1Database,
) -> Result<Operator, ApiFailure> {
    if let Some(given) = req.headers().get("X-Admin-Token")? {
        let configured = env
            .secret("ADMIN_API_TOKEN")
            .map(|s| s.to_string())
            .ok()
            .filter(|s| s.len() >= 32)
            .ok_or_else(|| ApiFailure::not_found("Token admin belum dikonfigurasi"))?;
        if constant_time_eq(
            hash_mcp_token(&given).as_bytes(),
            hash_mcp_token(&configured).as_bytes(),
        ) {
            return Ok(Operator {
                platform_user_id: None,
                role: None,
                via_admin_token: true,
            });
        }
        return Err(ApiFailure::unauthorized("Token admin tidak valid"));
    }
    let secret = crate::token_secret(env)?;
    let actor = crate::platform_auth::authenticate_platform(db, req, &secret).await?;
    Ok(Operator {
        platform_user_id: Some(actor.claims.platform_user_id),
        role: Some(actor.claims.role),
        via_admin_token: false,
    })
}

fn valid_feature_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 64
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// Feature phrases that, when present in copy/caption/narration, mean the
/// content is claiming/showing that feature and therefore needs a verified
/// real asset for it. Deliberately specific phrases to limit false positives.
pub fn detected_feature_keys(text: &str) -> Vec<&'static str> {
    let lower = text.to_lowercase();
    let rules: [(&str, &[&str]); 6] = [
        (
            "menu_photo_to_products",
            &["foto menu", "upload menu", "unggah menu", "scan menu", "pindai menu"],
        ),
        (
            "receipt_photo_stock",
            &[
                "foto nota",
                "nota kulakan",
                "scan nota",
                "pindai nota",
                "foto struk belanja",
            ],
        ),
        (
            "offline_cashier",
            &["kasir offline", "offline-first", "tanpa internet", "tetap jalan offline"],
        ),
        ("stock_opname", &["stok opname", "stock opname"]),
        (
            "hpp_calculator",
            &["hitung hpp", "kalkulator hpp", "hpp otomatis", "hitung harga pokok"],
        ),
        (
            "team_roles_outlets",
            &[
                "peran tim",
                "multi outlet",
                "banyak outlet",
                "kelola outlet",
                "hak akses karyawan",
            ],
        ),
    ];
    rules
        .iter()
        .filter(|(_, phrases)| phrases.iter().any(|p| lower.contains(p)))
        .map(|(key, _)| *key)
        .collect()
}

pub fn parse_feature_keys(args: &Value) -> Result<Vec<String>, ApiFailure> {
    let Some(items) = args.get("feature_keys") else {
        return Ok(vec![]);
    };
    let items = items
        .as_array()
        .ok_or_else(|| ApiFailure::bad_request("feature_keys harus berupa array"))?;
    if items.len() > 12 {
        return Err(ApiFailure::bad_request("feature_keys terlalu banyak"));
    }
    let mut keys = Vec::new();
    for item in items {
        let key = item
            .as_str()
            .filter(|k| valid_feature_key(k))
            .ok_or_else(|| ApiFailure::bad_request("feature_keys tidak valid"))?;
        if !keys.iter().any(|k: &String| k == key) {
            keys.push(key.to_owned());
        }
    }
    Ok(keys)
}

/// Validate the QA attestation shape shared by publish / attach / enqueue.
/// Returns the attestation object for audit storage.
pub fn validate_qa_attestation(qa: &Value, feature_keys: &[String]) -> Result<(), ApiFailure> {
    let required_true = [
        "claims_checked",
        "tutorial_terms_checked",
        "sources_checked",
        "feature_assets_checked",
        "no_fake_ui",
    ];
    for field in required_true {
        if qa.get(field).and_then(Value::as_bool) != Some(true) {
            return Err(ApiFailure::bad_request(format!(
                "QA belum lengkap: qa.{field} harus true setelah pemeriksaan nyata"
            )));
        }
    }
    if feature_keys.is_empty() && qa.get("no_feature_claims").and_then(Value::as_bool) != Some(true)
    {
        return Err(ApiFailure::bad_request(
            "Deklarasikan feature_keys fitur yang diklaim/ditampilkan, atau qa.no_feature_claims=true bila konten tidak mengklaim fitur apa pun",
        ));
    }
    Ok(())
}

/// Video QA: voiceover and subtitles are mandatory; a slideshow of
/// illustrations ("slop") without a clear voiceover fails QA, and any feature
/// scene must be a real screenshot/recording, never generic/fake UI.
pub fn validate_video_qa(qa: &Value) -> Result<(), ApiFailure> {
    for field in [
        "voiceover_present",
        "voiceover_clear",
        "subtitles_present",
        "not_illustration_slideshow",
        "real_feature_scenes",
        "cover_checked",
        "duration_checked",
    ] {
        if qa.get(field).and_then(Value::as_bool) != Some(true) {
            return Err(ApiFailure::bad_request(format!(
                "QA video gagal: qa.{field} harus true. Video wajib voiceover jelas + subtitle, bukan slideshow ilustrasi; scene fitur wajib screenshot/rekaman asli NewSystem POS."
            )));
        }
    }
    Ok(())
}

/// The real-feature QA gate. Fails (holding the content) when:
/// - copy mentions a feature phrase whose feature_key was not declared, or
/// - a declared feature_key has no verified real screenshot/recording in the
///   registry. Generic illustration is never an acceptable substitute.
/// Returns the registry asset ids backing each declared key, for audit.
pub async fn verify_feature_gate(
    db: &D1Database,
    feature_keys: &[String],
    text: &str,
    qa: &Value,
) -> Result<Vec<Value>, ApiFailure> {
    validate_qa_attestation(qa, feature_keys)?;
    for detected in detected_feature_keys(text) {
        if !feature_keys.iter().any(|k| k == detected) {
            return Err(ApiFailure::conflict(format!(
                "QA ditahan: konten menyebut fitur '{detected}' tetapi feature_keys tidak mendeklarasikannya. Deklarasikan dan lampirkan aset fitur asli terverifikasi, atau ubah materinya."
            )));
        }
    }
    let mut backing = Vec::new();
    for key in feature_keys {
        let asset_id = db
            .prepare(
                "SELECT id FROM feature_assets WHERE feature_key=?1 \
                 AND verified_at IS NOT NULL AND sha256 IS NOT NULL \
                 AND (media_id IS NOT NULL OR file_path IS NOT NULL) \
                 ORDER BY verified_at DESC LIMIT 1",
            )
            .bind(&[d1_str(key)])?
            .first::<String>(Some("id"))
            .await?;
        let Some(asset_id) = asset_id else {
            return Err(ApiFailure::conflict(format!(
                "QA ditahan: belum ada aset fitur asli terverifikasi untuk '{key}'. Rekam screenshot/rekaman fitur asli dari aplikasi, daftarkan di registry feature-assets, verifikasi, lalu coba lagi. Ilustrasi UI generik tidak boleh menggantikannya."
            )));
        };
        backing.push(json!({"feature_key": key, "feature_asset_id": asset_id}));
    }
    Ok(backing)
}

fn extension_for(content_type: &str) -> Option<&'static str> {
    match content_type {
        "image/jpeg" => Some("jpg"),
        "image/png" => Some("png"),
        "image/webp" => Some("webp"),
        "video/mp4" => Some("mp4"),
        "video/quicktime" => Some("mov"),
        "text/vtt" => Some("vtt"),
        _ => None,
    }
}

fn kind_allows(kind: &str, content_type: &str) -> bool {
    match kind {
        "image" | "poster" => matches!(content_type, "image/jpeg" | "image/png" | "image/webp"),
        "video" => matches!(content_type, "video/mp4" | "video/quicktime"),
        "captions" => content_type == "text/vtt",
        _ => false,
    }
}

async fn upload_media(
    req: &mut Request,
    env: &Env,
    db: &D1Database,
    origin: &str,
) -> Result<Response, ApiFailure> {
    let operator = require_operator(req, env, db).await?;
    if !operator.can_create_draft() && !operator.can_publish() {
        return Err(ApiFailure::forbidden(
            "Peran Anda tidak boleh mengunggah media konten",
        ));
    }
    let query: HashMap<String, String> = req.url()?.query_pairs().into_owned().collect();
    let kind = query.get("kind").map(String::as_str).unwrap_or("");
    let content_type = query
        .get("content_type")
        .map(String::as_str)
        .unwrap_or("")
        .to_owned();
    let ext = extension_for(&content_type)
        .filter(|_| kind_allows(kind, &content_type))
        .ok_or_else(|| {
            ApiFailure::bad_request(
                "kind/content_type tidak didukung (image|poster: jpeg/png/webp, video: mp4/quicktime, captions: text/vtt)",
            )
        })?;
    let bytes = req.bytes().await?;
    let limit = if kind == "video" {
        VIDEO_MAX_BYTES
    } else {
        IMAGE_MAX_BYTES
    };
    if bytes.is_empty() || bytes.len() > limit {
        return Err(ApiFailure::bad_request(format!(
            "Ukuran media harus 1..={limit} byte untuk kind {kind}"
        )));
    }
    let parse_i64 = |key: &str| query.get(key).and_then(|v| v.parse::<i64>().ok());
    let width = parse_i64("width");
    let height = parse_i64("height");
    let duration = query
        .get("duration_seconds")
        .and_then(|v| v.parse::<f64>().ok());
    if kind == "video" {
        // Vertical short-form contract: 9:16, 15-30 seconds when metadata is
        // supplied. Metadata is required so QA can be checked server-side.
        let (Some(w), Some(h), Some(d)) = (width, height, duration) else {
            return Err(ApiFailure::bad_request(
                "Video wajib menyertakan width, height, dan duration_seconds",
            ));
        };
        if w <= 0 || h <= 0 || (w * 16 - h * 9).abs() > 16 {
            return Err(ApiFailure::bad_request("Video harus vertikal 9:16"));
        }
        if !(5.0..=90.0).contains(&d) {
            return Err(ApiFailure::bad_request(
                "Durasi video harus 5-90 detik (target editorial 15-30 detik)",
            ));
        }
    }
    let bucket = env.bucket("MEDIA").map_err(|_| {
        ApiFailure {
            status: 503,
            code: "MEDIA_NOT_CONFIGURED",
            message: "Bucket R2 MEDIA belum dikonfigurasi; buat bucket dan binding r2_buckets terlebih dahulu".into(),
        }
    })?;
    let id = new_uuid_v7();
    let r2_key = format!("media/{id}.{ext}");
    let sha256 = sha256_hex(&bytes);
    let byte_size = bytes.len() as i64;
    bucket
        .put(r2_key.clone(), bytes)
        .execute()
        .await
        .map_err(|_| ApiFailure::internal("Gagal menyimpan media ke R2"))?;
    let public = query.get("public").is_some_and(|v| v == "1" || v == "true");
    let now = Utc::now().timestamp();
    db.prepare(
        "INSERT INTO media_assets(id,kind,content_type,byte_size,sha256,r2_key,width,height,duration_seconds,public,created_by,created_at) \
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
    )
    .bind(&[
        d1_str(&id),
        d1_str(kind),
        d1_str(&content_type),
        d1_i64(byte_size)?,
        d1_str(&sha256),
        d1_str(&r2_key),
        width.map(d1_i64).transpose()?.unwrap_or(wasm_bindgen::JsValue::NULL),
        height.map(d1_i64).transpose()?.unwrap_or(wasm_bindgen::JsValue::NULL),
        duration.map(wasm_bindgen::JsValue::from_f64).unwrap_or(wasm_bindgen::JsValue::NULL),
        d1_i64(i64::from(public))?,
        d1_str(&operator.actor_label()),
        d1_i64(now)?,
    ])?
    .run()
    .await?;
    json_response(
        201,
        &json!({
            "id": id, "kind": kind, "content_type": content_type,
            "byte_size": byte_size, "sha256": sha256, "public": public,
            "url": media_url(origin, &id),
        }),
    )
    .map_err(ApiFailure::from)
}

#[derive(Deserialize)]
struct MediaRow {
    kind: String,
    content_type: String,
    byte_size: i64,
    sha256: String,
    r2_key: String,
    public: i64,
}

fn parse_range(header: &str, total: i64) -> Option<(i64, i64)> {
    let spec = header.strip_prefix("bytes=")?;
    let (start, end) = spec.split_once('-')?;
    if start.is_empty() {
        let suffix: i64 = end.parse().ok()?;
        if suffix <= 0 {
            return None;
        }
        return Some(((total - suffix).max(0), total - 1));
    }
    let start: i64 = start.parse().ok()?;
    let end: i64 = if end.is_empty() {
        total - 1
    } else {
        end.parse().ok()?
    };
    if start < 0 || start >= total || end < start {
        return None;
    }
    Some((start, end.min(total - 1)))
}

async fn serve_media(
    req: &Request,
    env: &Env,
    db: &D1Database,
    id: &str,
) -> Result<Response, ApiFailure> {
    let row = db
        .prepare(
            "SELECT kind,content_type,byte_size,sha256,r2_key,public FROM media_assets WHERE id=?1",
        )
        .bind(&[d1_str(id)])?
        .first::<MediaRow>(None)
        .await?
        .filter(|row| row.public == 1)
        .ok_or_else(|| ApiFailure::not_found("Media tidak ditemukan"))?;
    let range = req
        .headers()
        .get("Range")?
        .and_then(|h| parse_range(&h, row.byte_size));
    let bucket = env.bucket("MEDIA").map_err(|_| ApiFailure {
        status: 503,
        code: "MEDIA_NOT_CONFIGURED",
        message: "Bucket R2 MEDIA belum dikonfigurasi".into(),
    })?;
    let mut get = bucket.get(row.r2_key.clone());
    if let Some((start, end)) = range {
        get = get.range(worker::r2::Range::OffsetWithLength {
            offset: start as u64,
            length: (end - start + 1) as u64,
        });
    }
    let object = get
        .execute()
        .await
        .map_err(|_| ApiFailure::internal("Gagal membaca media"))?
        .ok_or_else(|| ApiFailure::not_found("Media tidak ditemukan"))?;
    let body = object
        .body()
        .ok_or_else(|| ApiFailure::internal("Media kosong"))?
        .response_body()
        .map_err(|_| ApiFailure::internal("Gagal membaca media"))?;
    let mut response = Response::from_body(body)?.with_status(if range.is_some() { 206 } else { 200 });
    let headers = response.headers_mut();
    headers.set("Content-Type", &row.content_type)?;
    headers.set("ETag", &format!("\"{}\"", row.sha256))?;
    headers.set("Accept-Ranges", "bytes")?;
    headers.set("Cache-Control", "public, max-age=31536000, immutable")?;
    headers.set("X-Content-Type-Options", "nosniff")?;
    if let Some((start, end)) = range {
        headers.set(
            "Content-Range",
            &format!("bytes {start}-{end}/{}", row.byte_size),
        )?;
        headers.set("Content-Length", &(end - start + 1).to_string())?;
    } else {
        headers.set("Content-Length", &row.byte_size.to_string())?;
    }
    Ok(response)
}

#[derive(Deserialize)]
struct RegisterFeatureAsset {
    feature_key: String,
    media_id: Option<String>,
    file_path: Option<String>,
    asset_kind: String,
    source: String,
    #[serde(default)]
    verified: bool,
    source_video: Option<String>,
    start_ms: Option<i64>,
    end_ms: Option<i64>,
    variant_key: Option<String>,
    experiment_id: Option<String>,
}

async fn list_feature_assets(db: &D1Database, origin: &str) -> Result<Response, ApiFailure> {
    let rows = db
        .prepare(
            "SELECT f.id,f.feature_key,f.media_id,f.file_path,f.asset_kind,f.source,f.sha256, \
             f.verified_at,f.verified_by,m.kind AS media_kind,m.content_type \
             FROM feature_assets f LEFT JOIN media_assets m ON m.id=f.media_id \
             ORDER BY f.feature_key, f.created_at DESC LIMIT 200",
        )
        .all()
        .await?
        .results::<Value>()?;
    let known: Vec<Value> = FEATURE_KEYS
        .iter()
        .map(|key| {
            let verified = rows.iter().any(|r| {
                r["feature_key"].as_str() == Some(key) && !r["verified_at"].is_null()
            });
            json!({"feature_key": key, "has_verified_asset": verified})
        })
        .collect();
    json_response(
        200,
        &json!({"known_feature_keys": known, "assets": rows, "media_base": format!("{origin}/media/")}),
    )
    .map_err(ApiFailure::from)
}

async fn register_feature_asset(
    req: &mut Request,
    env: &Env,
    db: &D1Database,
    origin: &str,
) -> Result<Response, ApiFailure> {
    let operator = require_operator(req, env, db).await?;
    if !operator.can_publish() {
        return Err(ApiFailure::forbidden(
            "Hanya peran penerbit/admin yang dapat mendaftarkan aset fitur",
        ));
    }
    let body: RegisterFeatureAsset = req
        .json()
        .await
        .map_err(|_| ApiFailure::bad_request("Data aset fitur tidak valid"))?;
    if !valid_feature_key(&body.feature_key)
        || !matches!(body.asset_kind.as_str(), "screenshot" | "recording")
        || body.source.trim().is_empty()
        || body.source.len() > 500
        || (body.media_id.is_none() && body.file_path.is_none())
    {
        return Err(ApiFailure::bad_request(
            "feature_key, asset_kind (screenshot|recording), source, dan media_id/file_path wajib valid",
        ));
    }
    // Resolve the hash from the media registry when a media_id is given, and
    // make the asset public so carousel/video/blog can reference the same file.
    let mut sha256: Option<String> = None;
    if let Some(media_id) = &body.media_id {
        sha256 = db
            .prepare("SELECT sha256 FROM media_assets WHERE id=?1")
            .bind(&[d1_str(media_id)])?
            .first::<String>(Some("sha256"))
            .await?;
        if sha256.is_none() {
            return Err(ApiFailure::not_found("media_id tidak ditemukan"));
        }
        db.prepare("UPDATE media_assets SET public=1 WHERE id=?1")
            .bind(&[d1_str(media_id)])?
            .run()
            .await?;
    }
    let id = new_uuid_v7();
    let now = Utc::now().timestamp();
    let verified_at = body.verified.then_some(now);
    let verified_by = body.verified.then(|| operator.actor_label());
    db.prepare(
        "INSERT INTO feature_assets(id,feature_key,media_id,file_path,asset_kind,source,sha256,verified_at,verified_by,source_video,start_ms,end_ms,variant_key,experiment_id,created_at) \
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
    )
    .bind(&[
        d1_str(&id),
        d1_str(&body.feature_key),
        d1_opt_str(body.media_id.as_deref()),
        d1_opt_str(body.file_path.as_deref()),
        d1_str(&body.asset_kind),
        d1_str(body.source.trim()),
        d1_opt_str(sha256.as_deref()),
        verified_at.map(d1_i64).transpose()?.unwrap_or(wasm_bindgen::JsValue::NULL),
        d1_opt_str(verified_by.as_deref()),
        d1_opt_str(body.source_video.as_deref()),
        body.start_ms.map(d1_i64).transpose()?.unwrap_or(wasm_bindgen::JsValue::NULL),
        body.end_ms.map(d1_i64).transpose()?.unwrap_or(wasm_bindgen::JsValue::NULL),
        d1_opt_str(body.variant_key.as_deref()),
        d1_opt_str(body.experiment_id.as_deref()),
        d1_i64(now)?,
    ])?
    .run()
    .await?;
    json_response(
        201,
        &json!({
            "id": id, "feature_key": body.feature_key, "asset_kind": body.asset_kind,
            "source_video": body.source_video, "start_ms": body.start_ms, "end_ms": body.end_ms,
            "variant_key": body.variant_key, "experiment_id": body.experiment_id,
            "media_id": body.media_id,
            "url": body.media_id.as_deref().map(|m| media_url(origin, m)),
            "sha256": sha256, "verified": body.verified,
        }),
    )
    .map_err(ApiFailure::from)
}

pub async fn handle(
    req: &mut Request,
    env: &Env,
    path: &str,
    origin: &str,
) -> Result<Response, ApiFailure> {
    let origin = public_origin(env, origin);
    let db = env.d1("DB")?;
    match (req.method(), path) {
        (Method::Post, "/api/v1/media/upload") => {
            upload_media(req, env, &db, &origin).await
        }
        (Method::Get, "/api/v1/feature-assets") => list_feature_assets(&db, &origin).await,
        (Method::Post, "/api/v1/feature-assets") => {
            register_feature_asset(req, env, &db, &origin).await
        }
        (Method::Get | Method::Head, p) if p.starts_with("/media/") => {
            serve_media(req, env, &db, p.trim_start_matches("/media/")).await
        }
        _ => Err(ApiFailure::not_found("Rute media tidak tersedia")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_feature_phrases() {
        assert_eq!(
            detected_feature_keys("Upload foto menu, produk langsung jadi"),
            vec!["menu_photo_to_products"]
        );
        assert_eq!(
            detected_feature_keys("Foto nota kulakan lalu konfirmasi stok"),
            vec!["receipt_photo_stock"]
        );
        assert!(detected_feature_keys("Tips mengatur etalase toko").is_empty());
        assert_eq!(
            detected_feature_keys("Stok opname dan kasir offline"),
            vec!["offline_cashier", "stock_opname"]
        );
    }

    #[test]
    fn qa_attestation_requires_all_checks() {
        let ok = json!({"claims_checked":true,"sources_checked":true,
            "feature_assets_checked":true,"no_fake_ui":true});
        assert!(validate_qa_attestation(&ok, &["stock_opname".into()]).is_ok());
        assert!(validate_qa_attestation(&ok, &[]).is_err());
        let no_claims = json!({"claims_checked":true,"sources_checked":true,
            "feature_assets_checked":true,"no_fake_ui":true,"no_feature_claims":true});
        assert!(validate_qa_attestation(&no_claims, &[]).is_ok());
        let missing = json!({"claims_checked":true});
        assert!(validate_qa_attestation(&missing, &["stock_opname".into()]).is_err());
    }

    #[test]
    fn range_parsing() {
        assert_eq!(parse_range("bytes=0-99", 1000), Some((0, 99)));
        assert_eq!(parse_range("bytes=500-", 1000), Some((500, 999)));
        assert_eq!(parse_range("bytes=-100", 1000), Some((900, 999)));
        assert_eq!(parse_range("bytes=1000-", 1000), None);
        assert_eq!(parse_range("items=0-1", 1000), None);
    }

    #[test]
    fn feature_key_format() {
        assert!(valid_feature_key("menu_photo_to_products"));
        assert!(!valid_feature_key("Menu Photo"));
        assert!(!valid_feature_key(""));
    }
}
