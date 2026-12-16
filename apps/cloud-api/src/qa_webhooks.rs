use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chrono::Utc;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use wasm_bindgen::JsValue;
use worker::{Env, Method, Request, Response, Result};

use crate::{db::ApiFailure, failure_response, json_response};

pub const RECEIVER_PREFIX: &str = "/__qa/webhook-receiver/";

#[derive(Deserialize, Serialize)]
struct Receiver {
    #[serde(skip_serializing)]
    signing_key: String,
    response_code: u16,
    attempts: u32,
    last_delivery: Option<String>,
    last_event: Option<String>,
}

#[derive(Deserialize)]
struct ConfigureReceiver {
    signing_key: String,
    response_code: u16,
}

pub async fn receiver(mut req: Request, env: &Env) -> Result<Response> {
    let path = req.path();
    let id = path.strip_prefix(RECEIVER_PREFIX).unwrap_or_default();
    if id.len() != 36
        || !id.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
    {
        return Response::error("Not found", 404);
    }
    let db = env.d1("DB")?;
    let key = JsValue::from_str(id);
    if req.method() == Method::Put {
        let settings: ConfigureReceiver = req.json().await?;
        if URL_SAFE_NO_PAD
            .decode(&settings.signing_key)
            .map_or(true, |decoded| decoded.len() != 32)
            || !matches!(settings.response_code, 204 | 503)
        {
            return Response::error("Invalid receiver settings", 400);
        }
        db.prepare("INSERT INTO qa_webhook_receivers (id, signing_key, response_code) VALUES (?1, ?2, ?3)
            ON CONFLICT(id) DO UPDATE SET signing_key = excluded.signing_key, response_code = excluded.response_code")
            .bind(&[key, JsValue::from_str(&settings.signing_key), JsValue::from_f64(f64::from(settings.response_code))])?
            .run().await?;
        return Response::empty().map(|response| response.with_status(204));
    }
    if req.method() == Method::Delete {
        db.prepare("DELETE FROM qa_webhook_receivers WHERE id = ?1")
            .bind(&[key])?
            .run()
            .await?;
        return Response::empty().map(|response| response.with_status(204));
    }
    let signed_request = req.method() == Method::Post;
    if signed_request
        && !req
            .headers()
            .get("X-NewSystem-Signature")?
            .is_some_and(|value| value.len() == 46 && value.starts_with("v1="))
    {
        return Response::error("Not found", 404);
    }
    let Some(receiver) = db
        .prepare(
            "SELECT signing_key, response_code, attempts, last_delivery, last_event
        FROM qa_webhook_receivers WHERE id = ?1",
        )
        .bind(std::slice::from_ref(&key))?
        .first::<Receiver>(None)
        .await?
    else {
        return Response::error("Not found", 404);
    };
    if req.method() == Method::Get {
        return json_response(200, &receiver);
    }
    if !signed_request {
        return Response::error("Method not allowed", 405);
    }
    let Some(timestamp) = req.headers().get("X-NewSystem-Timestamp")? else {
        return Response::error("Not found", 404);
    };
    let Some(delivery) = req.headers().get("X-NewSystem-Delivery")? else {
        return Response::error("Not found", 404);
    };
    let signature = req
        .headers()
        .get("X-NewSystem-Signature")?
        .unwrap_or_default();
    if !timestamp
        .parse::<i64>()
        .is_ok_and(|time| Utc::now().timestamp().abs_diff(time) <= 120)
        || !signature.starts_with("v1=")
        || delivery.len() > 160
    {
        return Response::error("Not found", 404);
    }
    let body = req.bytes().await?;
    if body.len() > 8192 {
        return Response::error("Request too large", 413);
    }
    let mut mac = Hmac::<Sha256>::new_from_slice(receiver.signing_key.as_bytes())
        .map_err(|_| worker::Error::RustError("Invalid fixture key".into()))?;
    mac.update(format!("{timestamp}.{delivery}.").as_bytes());
    mac.update(&body);
    let expected = format!("v1={}", URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()));
    if !newsystem_pos_security::constant_time_eq(expected.as_bytes(), signature.as_bytes()) {
        return Response::error("Not found", 404);
    }
    let Ok(event) = serde_json::from_slice::<serde_json::Value>(&body) else {
        return Response::error("Invalid event envelope", 400);
    };
    let Some(event_type) = event.get("type").and_then(serde_json::Value::as_str) else {
        return Response::error("Missing event type", 400);
    };
    let mut response = Response::empty()?.with_status(receiver.response_code);
    if event_type == "webhook.verification" {
        if let Some(challenge) = event.get("challenge").and_then(serde_json::Value::as_str) {
            response = response.with_status(204);
            response
                .headers_mut()
                .set("X-NewSystem-Verify", challenge)?;
        }
    } else {
        db.prepare("UPDATE qa_webhook_receivers SET attempts = attempts + 1, last_delivery = ?1, last_event = ?2 WHERE id = ?3")
            .bind(&[JsValue::from_str(&delivery), JsValue::from_str(event_type), key])?.run().await?;
    }
    Ok(response)
}

pub async fn tick(env: &Env) -> Result<Response> {
    let db = env.d1("DB")?;
    match crate::webhooks::tick(&db, env).await {
        Ok(()) => json_response(200, &serde_json::json!({"ok": true})),
        Err(_) => failure_response(ApiFailure::internal("QA delivery cycle failed")),
    }
}
