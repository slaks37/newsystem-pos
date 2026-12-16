use newsystem_pos_platform_intelligence::{PlatformRole, PlatformSessionClaims};
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsValue;
use worker::{D1Database, Env, Request, Response};

use crate::db::ApiFailure;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JourneyEvent {
    event: String,
    #[serde(default)]
    detail: String,
}

impl JourneyEvent {
    fn is_valid(&self) -> bool {
        match self.event.as_str() {
            "first_chapter" => self.detail == "beginning",
            "chapter_view" => matches!(
                self.detail.as_str(),
                "starter"
                    | "builder"
                    | "grower"
                    | "scaler"
                    | "expander"
                    | "academy"
                    | "investment"
                    | "purpose"
                    | "future"
            ),
            "industry_selected" => matches!(
                self.detail.as_str(),
                "food_beverage" | "retail" | "minimarket" | "laundry" | "carwash" | "salon"
            ),
            "homepage_view"
            | "simulator_started"
            | "simulator_completed"
            | "demo_started"
            | "demo_completed"
            | "signup_started" => self.detail.is_empty(),
            _ => false,
        }
    }
}

pub async fn record(
    db: &D1Database,
    env: &Env,
    req: &mut Request,
    origin: &str,
) -> Result<Response, ApiFailure> {
    let headers = req.headers();
    if headers.get("Origin")?.as_deref() != Some(origin)
        || headers
            .get("Sec-Fetch-Site")?
            .is_some_and(|site| site != "same-origin")
    {
        return Err(ApiFailure::forbidden("Asal peristiwa tidak diterima"));
    }
    if headers.get("Sec-GPC")?.as_deref() == Some("1")
        || headers.get("DNT")?.as_deref() == Some("1")
    {
        return Ok(Response::empty()?.with_status(204));
    }
    if !headers
        .get("Content-Type")?
        .is_some_and(|kind| kind == "application/json")
        || !headers
            .get("Content-Length")?
            .and_then(|length| length.parse::<usize>().ok())
            .is_some_and(|length| (1..=220).contains(&length))
    {
        return Err(ApiFailure::bad_request(
            "Ukuran atau format peristiwa tidak valid",
        ));
    }
    let key = format!("journey:{}", crate::platform_auth::edge_source_key(req)?);
    if !env
        .rate_limiter("PLATFORM_AUTH_SOURCE")?
        .limit(key)
        .await?
        .success
    {
        return Ok(Response::empty()?.with_status(204));
    }
    let event: JourneyEvent = req
        .json()
        .await
        .map_err(|_| ApiFailure::bad_request("Format peristiwa tidak valid"))?;
    if !event.is_valid() {
        return Err(ApiFailure::bad_request("Peristiwa tidak dikenal"));
    }
    db.prepare(
        "INSERT INTO journey_daily_counts (day_wib,event,detail,count)
         VALUES (date('now','+7 hours'),?1,?2,1)
         ON CONFLICT(day_wib,event,detail) DO UPDATE SET count=count+1",
    )
    .bind(&[
        JsValue::from_str(&event.event),
        JsValue::from_str(&event.detail),
    ])?
    .run()
    .await?;
    Ok(Response::empty()?.with_status(204))
}

#[derive(Deserialize, Serialize)]
pub struct EventCount {
    event: String,
    detail: String,
    count: i64,
}

#[derive(Deserialize, Serialize)]
struct Activation {
    signup_completed: i64,
    first_product: i64,
    first_real_sale: i64,
}

#[derive(Serialize)]
pub struct JourneySummary {
    days: u32,
    engagement: Vec<EventCount>,
    activation: Activation,
}

pub async fn summary(
    db: &D1Database,
    actor: &PlatformSessionClaims,
) -> Result<JourneySummary, ApiFailure> {
    if !matches!(
        actor.role,
        PlatformRole::PlatformOwner | PlatformRole::MarketingAdmin
    ) {
        return Err(ApiFailure::forbidden(
            "Ringkasan perjalanan tersedia bagi admin pemasaran",
        ));
    }
    let results = db.batch(vec![
        db.prepare(
            "SELECT event,detail,SUM(count) AS count FROM journey_daily_counts
             WHERE day_wib >= date('now','+7 hours','-29 days') GROUP BY event,detail
             ORDER BY event,detail",
        ),
        db.prepare(
            "WITH activation AS (
                SELECT m.created_at,
                    (SELECT MIN(p.created_at) FROM products p WHERE p.merchant_id=m.id) AS first_product,
                    (SELECT MIN(s.accepted_at) FROM sales_transactions s WHERE s.merchant_id=m.id) AS first_sale
                FROM merchants m
             )
             SELECT COALESCE(SUM(date(created_at,'+7 hours') >= cutoff),0) AS signup_completed,
                    COALESCE(SUM(date(first_product,'+7 hours') >= cutoff),0) AS first_product,
                    COALESCE(SUM(date(first_sale,'+7 hours') >= cutoff),0) AS first_real_sale
             FROM activation, (SELECT date('now','+7 hours','-29 days') AS cutoff)",
        ),
    ]).await?;
    let engagement = results[0].results::<EventCount>()?;
    let activation = results[1]
        .results::<Activation>()?
        .into_iter()
        .next()
        .ok_or_else(|| ApiFailure::internal("Ringkasan aktivasi belum tersedia"))?;
    Ok(JourneySummary {
        days: 30,
        engagement,
        activation,
    })
}
