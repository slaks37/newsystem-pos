use chrono::{Days, NaiveDate};
use newsystem_pos_domain::{
    gross_margin_bps, operating_profit_evidence, BASELINE_MINIMUM_SALES, BASELINE_MINIMUM_SALE_DAYS,
};
use newsystem_pos_security::SessionClaims;
use newsystem_pos_shared_types::{
    now_utc_rfc3339, BusinessBaseline, BusinessCondition, BusinessPriority,
    GrowthBusinessWorkspace, OwnerBaselineContext, SaveBusinessBaseline,
};
use serde::Deserialize;
use worker::D1Database;

use crate::{
    db::{d1_i64, d1_str, ApiFailure},
    growth_score::{evidence_from_results, evidence_queries},
};

use super::{
    business_metrics::{recent_retention_from_result, recent_retention_query},
    encode_growth,
    financial_goals::{cash_from_result, cash_query},
    first, outcome_goals, parse_id,
};

const RULE_VERSION: i64 = 1;
const SELECT_BASELINE: &str =
    "SELECT idempotency_key,rule_version,period_end,recorded_at,verified_json,owner_context_json
     FROM growth_business_baselines WHERE merchant_id=?1";

#[derive(Deserialize)]
struct BusinessRoster {
    registered_outlets: u64,
    active_staff: u64,
    revenue: i64,
    gross_margin: i64,
    cash_reserve: i64,
    operating_profit: i64,
    customer_retention: i64,
}

async fn condition(
    db: &D1Database,
    merchant: &str,
    today: NaiveDate,
) -> Result<BusinessCondition, ApiFailure> {
    // Read all source tables at the same D1 snapshot, including later refunds and expense corrections.
    let end_date = today - Days::new(1);
    let mut statements = evidence_queries(db, merchant, 30, today)?;
    let sources = statements.len();
    let roster_query = db.prepare(
        "SELECT
            (SELECT COUNT(*) FROM outlets WHERE merchant_id=?1) AS registered_outlets,
            (SELECT COUNT(*) FROM users WHERE merchant_id=?1 AND active=1 AND role<>'owner') AS active_staff,
            EXISTS(SELECT 1 FROM growth_targets WHERE merchant_id=?1 AND archived_at IS NULL AND due_on>=?2) AS revenue,
            EXISTS(SELECT 1 FROM growth_financial_goals WHERE merchant_id=?1 AND archived_at IS NULL
                AND due_on>=?2 AND metric='gross_margin') AS gross_margin,
            EXISTS(SELECT 1 FROM growth_financial_goals WHERE merchant_id=?1 AND archived_at IS NULL
                AND due_on>=?2 AND metric='cash_reserve') AS cash_reserve,
            EXISTS(SELECT 1 FROM growth_outcome_goals WHERE merchant_id=?1 AND archived_at IS NULL
                AND due_on>=?2 AND metric='operating_profit') AS operating_profit,
            EXISTS(SELECT 1 FROM growth_outcome_goals WHERE merchant_id=?1 AND archived_at IS NULL
                AND due_on>=?2 AND metric='customer_retention') AS customer_retention"
    ).bind(&[d1_str(merchant),d1_str(&today.to_string())])?;

    statements.extend([
        cash_query(db, merchant, end_date, end_date)?,
        recent_retention_query(db, merchant, today)?,
        roster_query,
    ]);
    let results = db.batch(statements).await?;
    let evidence = evidence_from_results(&results[..sources], 30, today)?;
    let cash = cash_from_result(&results[sources], [end_date].into())?
        .get(&end_date)
        .and_then(|proof| proof.value);
    let retention = recent_retention_from_result(&results[sources + 1], today)?;
    let roster = first::<BusinessRoster>(&results[sources + 2])?
        .ok_or_else(|| ApiFailure::internal("Profil usaha tidak tersedia"))?;
    let active_priorities = [
        (roster.revenue, BusinessPriority::Revenue),
        (roster.gross_margin, BusinessPriority::GrossMargin),
        (roster.cash_reserve, BusinessPriority::CashReserve),
        (roster.operating_profit, BusinessPriority::OperatingProfit),
        (
            roster.customer_retention,
            BusinessPriority::CustomerRetention,
        ),
    ]
    .into_iter()
    .filter_map(|(active, kind)| (active == 1).then_some(kind))
    .collect();
    Ok(BusinessCondition {
        period_start: evidence.period_start,
        period_end: evidence.period_end,
        evaluated_at: now_utc_rfc3339(),
        latest_sale_at: evidence.latest_confirmed_sale,
        sale_days: evidence.sales_days,
        gross_margin_bps: gross_margin_bps(
            evidence.net_sales_idr,
            evidence.cost_idr,
            evidence.sales_count,
            evidence.costed_sales,
        ),
        operating_profit: operating_profit_evidence(
            evidence.net_sales_idr,
            evidence.cost_idr,
            evidence.expenses_idr,
            evidence.sales_count,
            evidence.costed_sales,
            evidence.posted_expenses,
        ),
        cash_reserve_idr: cash,
        registered_outlets: roster.registered_outlets,
        active_staff: roster.active_staff,
        recorded_sales: evidence.recorded_sales,
        reconciled_sales: evidence.reconciled_sales,
        stocktake_lines: evidence.stocktake_lines,
        matching_stocktake_lines: evidence.matching_stocktake_lines,
        retention,
        active_priorities,
    })
}

#[derive(Deserialize)]
struct BaselineRow {
    idempotency_key: String,
    rule_version: i64,
    period_end: String,
    recorded_at: String,
    verified_json: String,
    owner_context_json: String,
}

impl TryFrom<BaselineRow> for BusinessBaseline {
    type Error = ApiFailure;

    fn try_from(row: BaselineRow) -> Result<Self, Self::Error> {
        let invalid = |_| ApiFailure::internal("Baseline usaha tersimpan tidak valid");
        Ok(Self {
            rule_version: row.rule_version,
            recorded_at: row.recorded_at,
            verified: serde_json::from_str(&row.verified_json).map_err(invalid)?,
            owner_context: serde_json::from_str(&row.owner_context_json).map_err(invalid)?,
        })
    }
}

async fn stored(db: &D1Database, merchant: &str) -> Result<Option<BaselineRow>, ApiFailure> {
    Ok(db
        .prepare(SELECT_BASELINE)
        .bind(&[d1_str(merchant)])?
        .first::<BaselineRow>(None)
        .await?)
}

fn replay(
    row: BaselineRow,
    key: &str,
    period_end: &str,
    context: &OwnerBaselineContext,
) -> Result<BusinessBaseline, ApiFailure> {
    if row.idempotency_key != key || row.period_end != period_end {
        return Err(ApiFailure::conflict("Baseline awal usaha sudah tercatat"));
    }
    let result = BusinessBaseline::try_from(row)?;
    if result.owner_context != *context {
        return Err(ApiFailure::conflict(
            "Kunci permintaan sudah dipakai untuk baseline berbeda",
        ));
    }
    Ok(result)
}

pub(super) async fn save(
    db: &D1Database,
    claims: &SessionClaims,
    today: NaiveDate,
    mut body: SaveBusinessBaseline,
) -> Result<(bool, BusinessBaseline), ApiFailure> {
    let merchant = &claims.merchant_id;
    let key = parse_id(&body.idempotency_key)?;
    body.owner_context.note = body
        .owner_context
        .note
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    if body
        .owner_context
        .note
        .as_deref()
        .is_some_and(|value| value.chars().count() > 500)
    {
        return Err(ApiFailure::bad_request(
            "Catatan pemilik maksimal 500 karakter",
        ));
    }
    if let Some(existing) = stored(db, merchant).await? {
        return Ok((
            false,
            replay(existing, &key, &body.period_end, &body.owner_context)?,
        ));
    }
    if body.period_end != (today - Days::new(1)).to_string() {
        return Err(ApiFailure::conflict(
            "Periode baseline berubah. Muat ulang kondisi usaha.",
        ));
    }
    let verified = condition(db, merchant, today).await?;
    if verified.sale_days < BASELINE_MINIMUM_SALE_DAYS
        || verified.operating_profit.confirmed_sales < BASELINE_MINIMUM_SALES
    {
        return Err(ApiFailure::conflict(
            "Baseline memerlukan 10 transaksi terkonfirmasi pada minimal 5 hari berbeda",
        ));
    }
    let now = now_utc_rfc3339();
    let batch = db.batch(vec![
        db.prepare(
            "INSERT INTO growth_business_baselines(merchant_id,created_by,idempotency_key,rule_version,
                period_end,recorded_at,verified_json,owner_context_json)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8)
             ON CONFLICT(merchant_id) DO NOTHING"
        ).bind(&[
            d1_str(merchant),d1_str(&claims.user_id),d1_str(&key),d1_i64(RULE_VERSION)?,
            d1_str(&body.period_end),d1_str(&now),d1_str(&encode_growth(&verified)?),
            d1_str(&encode_growth(&body.owner_context)?),
        ])?,
        db.prepare(SELECT_BASELINE).bind(&[d1_str(merchant)])?,
    ]).await?;
    let row = first::<BaselineRow>(&batch[1])?
        .ok_or_else(|| ApiFailure::internal("Baseline usaha belum tercatat"))?;
    let created = batch[0].meta()?.and_then(|meta| meta.changes) == Some(1);
    Ok((
        created,
        replay(row, &key, &body.period_end, &body.owner_context)?,
    ))
}

pub(super) async fn workspace(
    db: &D1Database,
    merchant: &str,
    today: NaiveDate,
    record: bool,
) -> Result<GrowthBusinessWorkspace, ApiFailure> {
    let current = condition(db, merchant, today).await?;
    let baseline = stored(db, merchant)
        .await?
        .map(BusinessBaseline::try_from)
        .transpose()?;
    let (mut goals, archived_goals) = outcome_goals::list(db, merchant, today).await?;
    if record {
        outcome_goals::verify(db, merchant, &mut goals).await?;
    }
    Ok(GrowthBusinessWorkspace {
        today: today.to_string(),
        baseline_minimum_days: BASELINE_MINIMUM_SALE_DAYS,
        baseline_minimum_sales: BASELINE_MINIMUM_SALES,
        current,
        baseline,
        goals,
        archived_goals,
    })
}
