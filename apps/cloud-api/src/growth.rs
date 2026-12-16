mod business_baseline;
mod business_metrics;
mod financial_goals;
mod operations;
mod outcome_goals;
mod outlets;
mod progression;

use chrono::{Days, FixedOffset, Utc};
use newsystem_pos_domain::normalize_growth_target;
use newsystem_pos_security::SessionClaims;
use newsystem_pos_shared_types::{
    new_uuid_v7, now_utc_rfc3339, CreateGrowthTarget, GrowthProfile, GrowthTarget,
    GrowthTargetArchive, Role,
};
use serde::Deserialize;
use uuid::Uuid;
use worker::{D1Database, D1Result, Method, Request, Response};

use crate::db::{d1_i64, d1_str, ApiFailure};
use crate::json_response;

const PROFILE: &str = "/api/v1/growth/profile";
const TARGETS: &str = "/api/v1/growth/targets";
const FINANCIAL_GOALS: &str = "/api/v1/growth/financial-goals";
const OUTCOME_GOALS: &str = "/api/v1/growth/outcome-goals";
const TARGET_ROWS: &str =
    "SELECT t.id, t.label, t.target_idr, t.starts_on, t.due_on, t.baseline_start, t.baseline_end,
            CAST(t.baseline_idr AS TEXT) AS baseline_idr, t.created_at, t.archived_at,
            (SELECT CAST(SUM(net_sales_idr) AS TEXT) FROM growth_daily_sales d
             WHERE d.merchant_id = t.merchant_id AND d.sale_day BETWEEN t.starts_on AND t.due_on) AS progress_idr
     FROM growth_targets t WHERE t.merchant_id = ?1";

#[derive(Deserialize)]
struct MetricRow {
    confirmed_sales: i64,
    confirmed_sale_days: i64,
    last_sale_day: Option<String>,
    net_sales_idr: Option<String>,
}

#[derive(Deserialize)]
struct TargetRow {
    id: String,
    label: String,
    target_idr: i64,
    starts_on: String,
    due_on: String,
    baseline_start: String,
    baseline_end: String,
    baseline_idr: Option<String>,
    progress_idr: Option<String>,
    created_at: String,
    archived_at: Option<String>,
}

fn money(value: Option<String>) -> Result<Option<i64>, ApiFailure> {
    value
        .map(|amount| {
            amount
                .parse()
                .map_err(|_| ApiFailure::internal("Nilai omzet tidak valid"))
        })
        .transpose()
}

impl TryFrom<TargetRow> for GrowthTarget {
    type Error = ApiFailure;

    fn try_from(row: TargetRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: row.id,
            label: row.label,
            target_idr: row.target_idr,
            starts_on: row.starts_on,
            due_on: row.due_on,
            baseline_start: row.baseline_start,
            baseline_end: row.baseline_end,
            baseline_idr: money(row.baseline_idr)?,
            progress_idr: money(row.progress_idr)?,
            created_at: row.created_at,
            archived_at: row.archived_at,
        })
    }
}

pub fn is_route(path: &str) -> bool {
    path.starts_with("/api/v1/growth/")
}

pub async fn handle(
    request: &mut Request,
    db: &D1Database,
    claims: &SessionClaims,
    path: &str,
    method: &Method,
) -> Result<Response, ApiFailure> {
    if claims.role != Role::Owner {
        return Err(ApiFailure::forbidden(
            "Ruang Naik Kelas tersedia untuk pemilik usaha",
        ));
    }

    match (method, path) {
        (&Method::Get, "/api/v1/growth/score")
        | (&Method::Post, "/api/v1/growth/score/snapshot") => {
            let score =
                crate::growth_score::evaluate(db, &claims.merchant_id, method == &Method::Post)
                    .await?;
            Ok(json_response(200, &score)?)
        }
        (&Method::Get, "/api/v1/growth/progression")
        | (&Method::Post, "/api/v1/growth/progression/refresh") => {
            let result =
                progression::evaluate(db, &claims.merchant_id, method == &Method::Post).await?;
            Ok(json_response(200, &result)?)
        }
        (&Method::Post, FINANCIAL_GOALS) => {
            let input = request
                .json()
                .await
                .map_err(|_| ApiFailure::bad_request("Data target keuangan tidak valid"))?;
            let today = crate::growth_score::business_today();
            let (created, goal) = financial_goals::create(db, claims, today, input).await?;
            Ok(json_response(if created { 201 } else { 200 }, &goal)?)
        }
        (&Method::Post, path)
            if path.starts_with("/api/v1/growth/financial-goals/")
                && path.ends_with("/archive") =>
        {
            let id = path
                .strip_prefix("/api/v1/growth/financial-goals/")
                .and_then(|rest| rest.strip_suffix("/archive"))
                .ok_or_else(|| ApiFailure::not_found("Target tidak ditemukan"))?;
            financial_goals::archive(
                db,
                &claims.merchant_id,
                id,
                crate::growth_score::business_today(),
            )
            .await?;
            Ok(json_response(200, &GrowthTargetArchive { archived: true })?)
        }
        (&Method::Get, "/api/v1/growth/business")
        | (&Method::Post, "/api/v1/growth/business/verify") => {
            let data = business_baseline::workspace(
                db,
                &claims.merchant_id,
                crate::growth_score::business_today(),
                method == &Method::Post,
            )
            .await?;
            Ok(json_response(200, &data)?)
        }
        (&Method::Post, "/api/v1/growth/baseline") => {
            let input = request
                .json()
                .await
                .map_err(|_| ApiFailure::bad_request("Data baseline tidak valid"))?;
            let (created, baseline) =
                business_baseline::save(db, claims, crate::growth_score::business_today(), input)
                    .await?;
            Ok(json_response(if created { 201 } else { 200 }, &baseline)?)
        }
        (&Method::Get, "/api/v1/growth/customer-retention") => {
            let report = business_metrics::recent_retention(
                db,
                &claims.merchant_id,
                crate::growth_score::business_today(),
            )
            .await?;
            Ok(json_response(200, &report)?)
        }
        (&Method::Get, "/api/v1/growth/operations")
        | (&Method::Post, "/api/v1/growth/operations/verify") => {
            let data = operations::workspace(
                db,
                &claims.merchant_id,
                crate::growth_score::business_today(),
                method == &Method::Post,
            )
            .await?;
            Ok(json_response(200, &data)?)
        }
        (&Method::Post, "/api/v1/growth/operation-goals") => {
            let input = request
                .json()
                .await
                .map_err(|_| ApiFailure::bad_request("Data target operasional tidak valid"))?;
            let (created, goal) =
                operations::create(db, claims, crate::growth_score::business_today(), input)
                    .await?;
            Ok(json_response(if created { 201 } else { 200 }, &goal)?)
        }
        (&Method::Post, path)
            if path.starts_with("/api/v1/growth/operation-goals/")
                && path.ends_with("/archive") =>
        {
            let id = path
                .strip_prefix("/api/v1/growth/operation-goals/")
                .and_then(|tail| tail.strip_suffix("/archive"))
                .ok_or_else(|| ApiFailure::not_found("Target tidak ditemukan"))?;
            operations::archive(
                db,
                &claims.merchant_id,
                id,
                crate::growth_score::business_today(),
            )
            .await?;
            Ok(json_response(200, &GrowthTargetArchive { archived: true })?)
        }
        (&Method::Get, "/api/v1/growth/outlets") => Ok(json_response(
            200,
            &outlets::list(db, &claims.merchant_id).await?,
        )?),
        (&Method::Post, "/api/v1/growth/outlets") => {
            let input = request
                .json()
                .await
                .map_err(|_| ApiFailure::bad_request("Data outlet tidak valid"))?;
            let (created, outlet) = outlets::create(db, claims, input).await?;
            Ok(json_response(if created { 201 } else { 200 }, &outlet)?)
        }
        (&Method::Post, OUTCOME_GOALS) => {
            let input = request.json().await.map_err(|_| {
                ApiFailure::bad_request("Data target laba atau retensi tidak valid")
            })?;
            let (created, goal) =
                outcome_goals::create(db, claims, crate::growth_score::business_today(), input)
                    .await?;
            Ok(json_response(if created { 201 } else { 200 }, &goal)?)
        }
        (&Method::Post, path)
            if path.starts_with("/api/v1/growth/outcome-goals/") && path.ends_with("/archive") =>
        {
            let id = path
                .strip_prefix("/api/v1/growth/outcome-goals/")
                .and_then(|suffix| suffix.strip_suffix("/archive"))
                .ok_or_else(|| ApiFailure::not_found("Target tidak ditemukan"))?;
            outcome_goals::archive(
                db,
                &claims.merchant_id,
                id,
                crate::growth_score::business_today(),
            )
            .await?;
            Ok(json_response(200, &GrowthTargetArchive { archived: true })?)
        }
        (&Method::Get, PROFILE) => {
            json_response(200, &profile(db, &claims.merchant_id).await?).map_err(ApiFailure::from)
        }
        (&Method::Post, TARGETS) => {
            let input = request
                .json()
                .await
                .map_err(|_| ApiFailure::bad_request("Data target tidak valid"))?;
            let (created, target) = create_target(db, claims, input).await?;
            json_response(if created { 201 } else { 200 }, &target).map_err(ApiFailure::from)
        }
        (&Method::Post, path) if path.starts_with(TARGETS) && path.ends_with("/archive") => {
            let id = path
                .strip_prefix("/api/v1/growth/targets/")
                .and_then(|rest| rest.strip_suffix("/archive"))
                .ok_or_else(|| ApiFailure::not_found("Target tidak ditemukan"))?;
            archive_target(db, &claims.merchant_id, id).await?;
            json_response(200, &GrowthTargetArchive { archived: true }).map_err(ApiFailure::from)
        }
        _ => Err(ApiFailure::not_found("Halaman Naik Kelas tidak ditemukan")),
    }
}

async fn profile(db: &D1Database, merchant_id: &str) -> Result<GrowthProfile, ApiFailure> {
    let wib = FixedOffset::east_opt(7 * 60 * 60).expect("Valid WIB offset");
    let through = Utc::now().with_timezone(&wib).date_naive();
    let from = through - Days::new(29);
    let results = db.batch(vec![
        db.prepare(
            "SELECT COALESCE(SUM(sale_count),0) AS confirmed_sales,
                    COUNT(CASE WHEN sale_count > 0 THEN 1 END) AS confirmed_sale_days,
                    MAX(CASE WHEN sale_count > 0 THEN sale_day END) AS last_sale_day,
                    CAST(SUM(net_sales_idr) AS TEXT) AS net_sales_idr
             FROM growth_daily_sales WHERE merchant_id = ?1 AND sale_day BETWEEN ?2 AND ?3",
        ).bind(&[d1_str(merchant_id), d1_str(&from.to_string()), d1_str(&through.to_string())])?,
        db.prepare(
            "SELECT evidence_sale_id, earned_at, rule_version, xp FROM growth_xp_ledger
             WHERE merchant_id = ?1 AND rule_code = 'first-sale'",
        ).bind(&[d1_str(merchant_id)])?,
        db.prepare(format!("{TARGET_ROWS} AND t.archived_at IS NULL ORDER BY t.created_at DESC, t.id DESC LIMIT 20"))
            .bind(&[d1_str(merchant_id)])?,
    ]).await?;

    let row = first::<MetricRow>(&results[0])?
        .ok_or_else(|| ApiFailure::internal("Ringkasan pertumbuhan tidak tersedia"))?;
    Ok(GrowthProfile {
        period_start: from.to_string(),
        period_end: through.to_string(),
        confirmed_sales: row.confirmed_sales,
        confirmed_sale_days: row.confirmed_sale_days,
        last_sale_day: row.last_sale_day,
        net_sales_idr: money(row.net_sales_idr)?,
        first_sale: first(&results[1])?,
        targets: results[2]
            .results::<TargetRow>()?
            .into_iter()
            .map(GrowthTarget::try_from)
            .collect::<Result<_, _>>()?,
    })
}

fn encode_growth<T: serde::Serialize + ?Sized>(evidence: &T) -> Result<String, ApiFailure> {
    serde_json::to_string(evidence)
        .map_err(|_| ApiFailure::internal("Bukti perkembangan tidak dapat disimpan"))
}

fn first<T: serde::de::DeserializeOwned>(result: &D1Result) -> Result<Option<T>, ApiFailure> {
    Ok(result.results::<T>()?.into_iter().next())
}

async fn create_target(
    db: &D1Database,
    claims: &SessionClaims,
    mut request: CreateGrowthTarget,
) -> Result<(bool, GrowthTarget), ApiFailure> {
    let period = normalize_growth_target(&mut request)
        .map_err(|error| ApiFailure::bad_request(error.to_string()))?;
    let key = parse_id(&request.idempotency_key)?;
    let results = db.batch(vec![
        db.prepare(
            "INSERT INTO growth_targets (id, merchant_id, created_by, idempotency_key, label,
                 target_idr, starts_on, due_on, baseline_start, baseline_end, baseline_idr, created_at)
             SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10,
                 (SELECT SUM(net_sales_idr) FROM growth_daily_sales
                  WHERE merchant_id = ?2 AND sale_day BETWEEN ?9 AND ?10), ?11
             WHERE (SELECT COUNT(*) FROM growth_targets WHERE merchant_id = ?2 AND archived_at IS NULL) < 20
             ON CONFLICT (merchant_id, idempotency_key) DO NOTHING",
        ).bind(&[
            d1_str(&new_uuid_v7()), d1_str(&claims.merchant_id), d1_str(&claims.user_id),
            d1_str(&key), d1_str(&request.label), d1_i64(request.target_idr)?,
            d1_str(&period.starts_on.to_string()), d1_str(&period.due_on.to_string()),
            d1_str(&period.baseline_start.to_string()), d1_str(&period.baseline_end.to_string()),
            d1_str(&now_utc_rfc3339()),
        ])?,
        db.prepare(format!("{TARGET_ROWS} AND t.idempotency_key = ?2 LIMIT 1"))
            .bind(&[d1_str(&claims.merchant_id), d1_str(&key)])?,
    ]).await?;
    let target = first::<TargetRow>(&results[1])?.ok_or_else(|| {
        ApiFailure::conflict("Arsipkan target sebelum menambah lebih dari 20 target aktif")
    })?;
    if target.label != request.label
        || target.target_idr != request.target_idr
        || target.starts_on != request.starts_on
        || target.due_on != request.due_on
    {
        return Err(ApiFailure::conflict(
            "Kunci permintaan sudah dipakai untuk target berbeda",
        ));
    }
    let created = results[0].meta()?.and_then(|meta| meta.changes) == Some(1);
    Ok((created, GrowthTarget::try_from(target)?))
}

fn parse_id(raw: &str) -> Result<String, ApiFailure> {
    Uuid::parse_str(raw)
        .map(|id| id.to_string())
        .map_err(|_| ApiFailure::bad_request("Gunakan UUID yang valid"))
}

async fn archive_target(db: &D1Database, merchant_id: &str, id: &str) -> Result<(), ApiFailure> {
    db.prepare(
        "UPDATE growth_targets SET archived_at = COALESCE(archived_at, ?3)
         WHERE merchant_id = ?1 AND id = ?2 RETURNING id",
    )
    .bind(&[
        d1_str(merchant_id),
        d1_str(&parse_id(id)?),
        d1_str(&now_utc_rfc3339()),
    ])?
    .first::<String>(Some("id"))
    .await?
    .ok_or_else(|| ApiFailure::not_found("Target tidak ditemukan"))?;
    Ok(())
}
