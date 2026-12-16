//! Durable delivery of a minimal event envelope from the committed POS outbox.
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chrono::Utc;
use hmac::{Hmac, Mac};
use newsystem_pos_security::{constant_time_eq, random_bytes, SessionClaims};
use newsystem_pos_shared_types::{new_uuid_v7, now_utc_rfc3339, Role};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use wasm_bindgen::JsValue;
use worker::{
    AbortSignal, D1Database, Env, Fetch, Headers, Method, Request, RequestInit, RequestRedirect,
    Response, Url,
};

use crate::{crypto::encrypt_or_decrypt_secret, db::ApiFailure};

const MAX_ATTEMPTS: i64 = 6;
const OUTBOX_TYPES: [(&str, &str); 6] = [
    ("SaleCompleted", "transaction.completed"),
    ("SaleRefunded", "transaction.refunded"),
    ("ProductCreated", "product.created"),
    ("InventoryAdjusted", "inventory.updated"),
    ("InventoryCountApplied", "inventory.updated"),
    ("PurchaseReceived", "inventory.updated"),
];

fn s(value: &str) -> JsValue {
    JsValue::from_str(value)
}
fn n(value: i64) -> JsValue {
    JsValue::from_f64(value as f64)
}

fn manage(claims: &SessionClaims) -> Result<(), ApiFailure> {
    if !matches!(claims.role, Role::Owner | Role::Admin) {
        return Err(ApiFailure::forbidden(
            "Pengelola usaha harus menyetujui webhook cabang",
        ));
    }
    Ok(())
}

fn approved_url(env: &Env, raw: &str) -> Result<Url, ApiFailure> {
    let deny = || ApiFailure::forbidden("Tujuan webhook tidak disetujui");
    if raw.len() > 512 {
        return Err(deny());
    }
    let url = Url::parse(raw).map_err(|_| deny())?;
    let explicitly_local = env
        .var("APP_ENV")
        .is_ok_and(|value| value.to_string() == "development")
        && url.scheme() == "http"
        && url.host_str() == Some("127.0.0.1");
    let public_https = url.scheme() == "https"
        && url.domain().is_some_and(|host| {
            host.contains('.')
                && !host.ends_with('.')
                && ![".local", ".localhost", ".internal", ".test"]
                    .iter()
                    .any(|suffix| host.ends_with(suffix))
        });
    if !(public_https || explicitly_local)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(deny());
    }
    let configured = env
        .var("WEBHOOK_ALLOWED_ORIGINS")
        .map_err(|_| deny())?
        .to_string();
    let origin = url.origin().ascii_serialization();
    if !configured
        .split_whitespace()
        .any(|approved| approved == origin)
    {
        return Err(deny());
    }
    Ok(url)
}

fn key(env: &Env) -> Result<[u8; 32], ApiFailure> {
    let value = env
        .secret("WEBHOOK_ENCRYPTION_SECRET")
        .ok()
        .map(|value| value.to_string())
        .filter(|value| value.len() >= 32)
        .ok_or_else(|| ApiFailure::not_found("Webhook belum tersedia"))?;
    Ok(Sha256::digest(value).into())
}

async fn new_signing_secret(env: &Env, id: &str) -> Result<(String, String), ApiFailure> {
    let raw = URL_SAFE_NO_PAD.encode(
        random_bytes::<32>().map_err(|_| ApiFailure::internal("Kunci webhook tidak tersedia"))?,
    );
    let nonce =
        random_bytes::<12>().map_err(|_| ApiFailure::internal("Kunci webhook tidak tersedia"))?;
    let encrypted = encrypt_or_decrypt_secret(true, &key(env)?, &nonce, id, raw.as_bytes())
        .await
        .map_err(|_| ApiFailure::internal("Kunci webhook tidak dapat disimpan"))?;
    Ok((
        raw,
        URL_SAFE_NO_PAD.encode([nonce.as_slice(), &encrypted].concat()),
    ))
}

async fn send(
    env: &Env,
    sub: &Subscription,
    delivery_id: &str,
    body: &str,
) -> Result<Response, ApiFailure> {
    let target = approved_url(env, &sub.url)?;
    let cipher = URL_SAFE_NO_PAD
        .decode(&sub.secret_cipher)
        .ok()
        .filter(|value| value.len() == 71)
        .ok_or_else(|| ApiFailure::internal("Kunci webhook tidak valid"))?;
    let (nonce, encrypted) = cipher.split_at(12);
    let secret = encrypt_or_decrypt_secret(false, &key(env)?, nonce, &sub.id, encrypted)
        .await
        .map_err(|_| ApiFailure::internal("Kunci webhook tidak tersedia"))?;
    let timestamp = Utc::now().timestamp().to_string();
    let mut mac = Hmac::<Sha256>::new_from_slice(&secret)
        .map_err(|_| ApiFailure::internal("Kunci webhook tidak valid"))?;
    mac.update(format!("{timestamp}.{delivery_id}.").as_bytes());
    mac.update(body.as_bytes());
    let signature = format!("v1={}", URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()));
    let headers = Headers::new();
    headers.set("Content-Type", "application/json")?;
    headers.set("X-NewSystem-Delivery", delivery_id)?;
    headers.set("X-NewSystem-Timestamp", &timestamp)?;
    headers.set("X-NewSystem-Signature", &signature)?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_body(Some(body.into()))
        .with_headers(headers)
        .with_redirect(RequestRedirect::Manual);
    let request = Request::new_with_init(target.as_str(), &init)?;
    let signal = AbortSignal::from(web_sys::AbortSignal::timeout_with_u32(4000));
    Fetch::Request(request)
        .send_with_signal(&signal)
        .await
        .map_err(|_| ApiFailure::internal("Tujuan webhook tidak merespons"))
}

#[derive(Deserialize)]
pub struct RegisterWebhook {
    url: String,
    events: Vec<String>,
}

#[derive(Deserialize, Serialize)]
struct Subscription {
    id: String,
    url: String,
    events: String,
    #[serde(skip_serializing)]
    secret_cipher: String,
    merchant_id: String,
    outlet_id: String,
    cursor_seq: i64,
    verified_at: Option<String>,
    disabled_at: Option<String>,
}

pub async fn register(
    db: &D1Database,
    env: &Env,
    claims: &SessionClaims,
    req: RegisterWebhook,
) -> Result<serde_json::Value, ApiFailure> {
    manage(claims)?;
    let url = approved_url(env, &req.url)?;
    if req.events.is_empty()
        || req.events.len() > OUTBOX_TYPES.len()
        || req
            .events
            .iter()
            .any(|event| !OUTBOX_TYPES.iter().any(|(_, name)| event == name))
    {
        return Err(ApiFailure::bad_request("Pilih jenis event yang tersedia"));
    }
    let id = new_uuid_v7();
    let (secret, cipher) = new_signing_secret(env, &id).await?;
    let events = req.events.join(" ");
    db.prepare("INSERT INTO webhook_subscriptions (id, merchant_id, outlet_id, url, events, secret_cipher, cursor_seq, created_at)
        SELECT ?1, ?2, ?3, ?4, ?5, ?6, last_seq, ?7 FROM outlet_sync_state
        WHERE merchant_id = ?2 AND outlet_id = ?3 AND
            (SELECT COUNT(*) FROM webhook_subscriptions WHERE merchant_id = ?2 AND outlet_id = ?3 AND disabled_at IS NULL) < 10
        RETURNING id")
        .bind(&[s(&id),s(&claims.merchant_id),s(&claims.outlet_id),s(url.as_str()),s(&events),s(&cipher),s(&now_utc_rfc3339())])?
        .first::<String>(Some("id")).await?.ok_or_else(|| ApiFailure::conflict("Batas webhook cabang tercapai atau cabang belum siap"))?;
    Ok(serde_json::json!({"id": id, "signing_secret": secret, "verified": false}))
}

async fn by_id(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
) -> Result<Subscription, ApiFailure> {
    manage(claims)?;
    db.prepare(
        "SELECT * FROM webhook_subscriptions WHERE id = ?1 AND merchant_id = ?2 AND outlet_id = ?3",
    )
    .bind(&[s(id), s(&claims.merchant_id), s(&claims.outlet_id)])?
    .first::<Subscription>(None)
    .await?
    .ok_or_else(|| ApiFailure::not_found("Webhook tidak ditemukan di cabang ini"))
}

pub async fn controls(
    db: &D1Database,
    env: &Env,
    claims: &SessionClaims,
    id: &str,
    action: &str,
) -> Result<serde_json::Value, ApiFailure> {
    let sub = by_id(db, claims, id).await?;
    if action == "history" {
        let result = db
            .prepare(
                "SELECT id,event_id,event_type,status,attempts,due_at,last_http_status,updated_at
            FROM webhook_deliveries WHERE subscription_id = ?1 ORDER BY updated_at DESC LIMIT 100",
            )
            .bind(&[s(id)])?
            .all()
            .await?
            .results::<serde_json::Value>()?;
        return Ok(serde_json::json!({"subscription":sub,"deliveries":result}));
    }
    if sub.disabled_at.is_some() {
        return Err(ApiFailure::conflict("Webhook sudah dinonaktifkan"));
    }
    match action {
        "verify" => {
            let now = Utc::now().timestamp();
            let available = db
                .prepare(
                    "UPDATE webhook_subscriptions SET verify_after = ?1 WHERE id = ?2
                AND disabled_at IS NULL AND verify_after <= ?3 RETURNING id",
                )
                .bind(&[n(now + 60), s(id), n(now)])?
                .first::<String>(Some("id"))
                .await?;
            if available.is_none() {
                return Err(ApiFailure {
                    status: 429,
                    code: "RATE_LIMITED",
                    message: "Tunggu sebelum mengulang verifikasi webhook".into(),
                });
            }
            let challenge = new_uuid_v7();
            let body = serde_json::json!({"schema_version":1,"type":"webhook.verification","challenge":challenge}).to_string();
            let response = send(env, &sub, &challenge, &body).await?;
            let echo = response
                .headers()
                .get("X-NewSystem-Verify")?
                .unwrap_or_default();
            if !(200..300).contains(&response.status_code())
                || !constant_time_eq(echo.as_bytes(), challenge.as_bytes())
            {
                return Err(ApiFailure::conflict(
                    "Tujuan tidak mengonfirmasi verifikasi webhook",
                ));
            }
            db.prepare(
                "UPDATE webhook_subscriptions SET verified_at = ?1 WHERE id = ?2
                AND disabled_at IS NULL AND secret_cipher = ?3 RETURNING id",
            )
            .bind(&[s(&now_utc_rfc3339()), s(id), s(&sub.secret_cipher)])?
            .first::<String>(Some("id"))
            .await?
            .ok_or_else(|| ApiFailure::conflict("Pengaturan webhook telah berubah"))?;
            Ok(serde_json::json!({"verified":true}))
        }
        "rotate" => {
            let (secret, cipher) = new_signing_secret(env, id).await?;
            db.prepare(
                "UPDATE webhook_subscriptions SET secret_cipher = ?1 WHERE id = ?2
                AND disabled_at IS NULL AND secret_cipher = ?3 RETURNING id",
            )
            .bind(&[s(&cipher), s(id), s(&sub.secret_cipher)])?
            .first::<String>(Some("id"))
            .await?
            .ok_or_else(|| ApiFailure::conflict("Pengaturan webhook telah berubah"))?;
            Ok(serde_json::json!({"signing_secret":secret}))
        }
        "disable" => {
            db.prepare("UPDATE webhook_subscriptions SET disabled_at = ?1 WHERE id = ?2 AND disabled_at IS NULL")
                .bind(&[s(&now_utc_rfc3339()),s(id)])?.run().await?;
            Ok(serde_json::json!({"disabled":true}))
        }
        _ => Err(ApiFailure::not_found("Operasi webhook tidak tersedia")),
    }
}

pub async fn redeliver(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
    delivery_id: &str,
) -> Result<serde_json::Value, ApiFailure> {
    let sub = by_id(db, claims, id).await?;
    if sub.disabled_at.is_some() || sub.verified_at.is_none() {
        return Err(ApiFailure::conflict("Webhook belum aktif"));
    }
    db.prepare("UPDATE webhook_deliveries SET status = 'pending', attempts = 0, due_at = ?1, updated_at = ?2
        WHERE subscription_id = ?3 AND id = ?4 AND status = 'dead' RETURNING id")
        .bind(&[n(Utc::now().timestamp()),s(&now_utc_rfc3339()),s(id),s(delivery_id)])?
        .first::<String>(Some("id")).await?.ok_or_else(|| ApiFailure::not_found("Pengiriman gagal permanen tidak ditemukan"))?;
    Ok(serde_json::json!({"queued":true,"delivery_id":delivery_id}))
}

async fn fan_out(db: &D1Database, now: i64) -> Result<(), ApiFailure> {
    #[derive(Deserialize)]
    struct Event {
        event_id: String,
        entity_id: String,
        event_type: String,
        outlet_seq: i64,
        accepted_at: String,
    }
    let due = db.prepare("SELECT * FROM webhook_subscriptions WHERE verified_at IS NOT NULL AND disabled_at IS NULL
        AND scan_after <= ?1 ORDER BY scan_after, id LIMIT 4").bind(&[n(now)])?.all().await?.results::<Subscription>()?;
    for sub in due {
        let events = db
            .prepare(
                "SELECT event_id,entity_id,event_type,outlet_seq,accepted_at
            FROM event_outbox WHERE merchant_id = ?1 AND outlet_id = ?2 AND outlet_seq > ?3
            ORDER BY outlet_seq LIMIT 25",
            )
            .bind(&[s(&sub.merchant_id), s(&sub.outlet_id), n(sub.cursor_seq)])?
            .all()
            .await?
            .results::<Event>()?;
        let mut statements = Vec::new();
        let latest = events
            .last()
            .map_or(sub.cursor_seq, |event| event.outlet_seq);
        for event in events {
            let Some((_, event_type)) = OUTBOX_TYPES
                .iter()
                .find(|(internal, _)| *internal == event.event_type)
            else {
                continue;
            };
            if !sub
                .events
                .split_ascii_whitespace()
                .any(|name| name == *event_type)
            {
                continue;
            }
            let payload =
                serde_json::json!({"schema_version":1,"type":event_type,"event_id":event.event_id,
                "entity_id":event.entity_id,"merchant_id":sub.merchant_id,"outlet_id":sub.outlet_id,
                "outlet_seq":event.outlet_seq,"occurred_at":event.accepted_at})
                .to_string();
            statements.push(db.prepare("INSERT INTO webhook_deliveries
                (id,subscription_id,event_id,event_type,payload,status,due_at,updated_at)
                VALUES (?1,?2,?3,?4,?5,'pending',?6,?7) ON CONFLICT(subscription_id,event_id) DO NOTHING")
                .bind(&[s(&new_uuid_v7()),s(&sub.id),s(&event.event_id),s(event_type),s(&payload),n(now),s(&now_utc_rfc3339())])?);
        }
        statements.push(db.prepare("UPDATE webhook_subscriptions SET cursor_seq = MAX(cursor_seq, ?1), scan_after = ?2 WHERE id = ?3")
            .bind(&[n(latest),n(now+60),s(&sub.id)])?);
        db.batch(statements).await?;
    }
    Ok(())
}

pub async fn tick(db: &D1Database, env: &Env) -> Result<(), ApiFailure> {
    if key(env).is_err() || env.var("WEBHOOK_ALLOWED_ORIGINS").is_err() {
        return Ok(());
    }
    #[derive(Deserialize)]
    struct Delivery {
        id: String,
        subscription_id: String,
        payload: String,
    }
    let now = Utc::now().timestamp();
    fan_out(db, now).await?;
    let due = db.prepare("SELECT d.id,d.subscription_id,d.payload FROM webhook_deliveries d
        JOIN webhook_subscriptions w ON w.id=d.subscription_id
        WHERE d.status IN ('pending','sending') AND d.due_at <= ?1 AND w.disabled_at IS NULL AND w.verified_at IS NOT NULL
        ORDER BY d.due_at,d.id LIMIT 5").bind(&[n(now)])?.all().await?.results::<Delivery>()?;
    for item in due {
        let lease = new_uuid_v7();
        let attempt = db
            .prepare(
                "UPDATE webhook_deliveries SET
            status = CASE WHEN attempts >= ?1 THEN 'dead' ELSE 'sending' END, attempts = attempts+1,
            due_at = ?2, lease = ?3, updated_at = ?4
            WHERE id = ?5 AND status IN ('pending','sending') AND due_at <= ?6 RETURNING attempts",
            )
            .bind(&[
                n(MAX_ATTEMPTS),
                n(now + 60),
                s(&lease),
                s(&now_utc_rfc3339()),
                s(&item.id),
                n(now),
            ])?
            .first::<i64>(Some("attempts"))
            .await?;
        let Some(attempt) = attempt.filter(|number| *number <= MAX_ATTEMPTS) else {
            continue;
        };
        let sub = db.prepare("SELECT * FROM webhook_subscriptions WHERE id = ?1 AND verified_at IS NOT NULL AND disabled_at IS NULL")
            .bind(&[s(&item.subscription_id)])?.first::<Subscription>(None).await?;
        let mut status = "dead";
        let mut http = JsValue::NULL;
        if let Some(sub) = sub {
            if approved_url(env, &sub.url).is_ok() {
                status = if attempt < MAX_ATTEMPTS {
                    "pending"
                } else {
                    "dead"
                };
                if let Ok(response) = send(env, &sub, &item.id, &item.payload).await {
                    let code = response.status_code();
                    http = n(i64::from(code));
                    if (200..300).contains(&code) {
                        status = "delivered";
                    } else if code != 429 && code < 500 {
                        status = "dead";
                    }
                }
            }
        }
        let retry_at = now + 30 * (1 << attempt.min(5));
        db.prepare(
            "UPDATE webhook_deliveries SET status = ?1, due_at = ?2, last_http_status = ?3,
            lease = NULL, updated_at = ?4 WHERE id = ?5 AND lease = ?6",
        )
        .bind(&[
            s(status),
            n(retry_at),
            http,
            s(&now_utc_rfc3339()),
            s(&item.id),
            s(&lease),
        ])?
        .run()
        .await?;
    }
    Ok(())
}
