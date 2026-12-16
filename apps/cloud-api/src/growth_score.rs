pub mod rules;

use chrono::{Days, FixedOffset, NaiveDate, TimeZone, Utc};
use newsystem_pos_domain::{evaluate_score, score_changes};
use newsystem_pos_shared_types::{
    new_uuid_v7, now_utc_rfc3339, GrowthScoreProfile, ScoreEvidence, ScoreHistoryPoint, ScoreReport,
};
use serde::{de::DeserializeOwned, Deserialize};
use sha2::{Digest, Sha256};
use worker::{D1Database, D1PreparedStatement, D1Result};

use crate::db::{d1_i64, d1_str, ApiFailure};

pub(crate) const CONFIRMED: &str =
    "status='COMPLETED' AND payment_method='CASH' AND payment_verification='PAID_VERIFIED' AND reconciliation_required=0";

#[derive(Deserialize)]
struct SalesDays {
    current_count: u64,
    current_days: u64,
    prior_count: u64,
    prior_days: u64,
    current_net: Option<String>,
    prior_net: Option<String>,
}

#[derive(Deserialize)]
struct TransactionEvidence {
    recorded_sales: u64,
    reconciled_sales: u64,
    costed_sales: u64,
    cost_idr: Option<String>,
    latest_confirmed_sale: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct ExpenseEvidence {
    pub(crate) entries: u64,
    pub(crate) amount_idr: Option<String>,
}

#[derive(Deserialize)]
struct CountEvidence {
    total: u64,
    verified: u64,
}

#[derive(Deserialize)]
struct CustomerEvidence {
    customer_sales: u64,
    identified_customers: u64,
    repeat_customers: u64,
    crm_contacts: u64,
    members: u64,
}

fn row<T: DeserializeOwned>(result: &D1Result) -> Result<T, ApiFailure> {
    result
        .results::<T>()?
        .into_iter()
        .next()
        .ok_or_else(|| ApiFailure::internal("Sumber indikator tidak tersedia"))
}

pub(crate) fn amount(value: Option<String>) -> Result<Option<i64>, ApiFailure> {
    value
        .map(|value| {
            value
                .parse()
                .map_err(|_| ApiFailure::internal("Nilai indikator tidak valid"))
        })
        .transpose()
}

pub(crate) fn business_today() -> NaiveDate {
    let wib = FixedOffset::east_opt(7 * 3600).expect("valid WIB offset");
    Utc::now().with_timezone(&wib).date_naive()
}

pub(crate) fn utc_start(day: NaiveDate) -> String {
    let wib = FixedOffset::east_opt(7 * 3600).expect("valid WIB offset");
    wib.from_local_datetime(&day.and_hms_opt(0, 0, 0).expect("valid midnight"))
        .single()
        .expect("fixed GMT+7 offset")
        .with_timezone(&Utc)
        .to_rfc3339()
}

pub(crate) fn known_sale_cost() -> String {
    format!("{CONFIRMED} AND EXISTS (
        SELECT 1 FROM sales_transaction_items i WHERE i.transaction_id=s.id AND i.merchant_id=s.merchant_id
    ) AND NOT EXISTS (
        SELECT 1 FROM sales_transaction_items i WHERE i.transaction_id=s.id
            AND i.merchant_id=s.merchant_id AND i.unit_cost_idr=0
    )")
}

pub(crate) fn expense_evidence_query(
    db: &D1Database,
    merchant: &str,
    start: NaiveDate,
    end_exclusive: NaiveDate,
) -> Result<D1PreparedStatement, ApiFailure> {
    Ok(db
        .prepare(
            "SELECT COUNT(*) AS entries,CAST(SUM(e.amount_idr) AS TEXT) AS amount_idr
         FROM operating_expenses e LEFT JOIN expense_reversals r ON r.expense_id=e.id
         WHERE e.merchant_id=?1 AND e.recorded_at>=?2 AND e.recorded_at<?3 AND r.id IS NULL",
        )
        .bind(&[
            d1_str(merchant),
            d1_str(&utc_start(start)),
            d1_str(&utc_start(end_exclusive)),
        ])?)
}

fn score_dates(days: u16, today: NaiveDate) -> (NaiveDate, NaiveDate, NaiveDate, NaiveDate) {
    let window = Days::new(u64::from(days));
    let start = today - window;
    (
        start,
        today - Days::new(1),
        start - window,
        start - Days::new(1),
    )
}

pub(crate) fn evidence_queries(
    db: &D1Database,
    merchant: &str,
    days: u16,
    today: NaiveDate,
) -> Result<Vec<D1PreparedStatement>, ApiFailure> {
    let (start, end, previous_start, _) = score_dates(days, today);
    let scope = [
        d1_str(merchant),
        d1_str(&utc_start(start)),
        d1_str(&utc_start(today)),
    ];
    let confirmed_cost = known_sale_cost();
    Ok(vec![
        db.prepare(
            "SELECT COALESCE(SUM(CASE WHEN sale_day>=?3 THEN sale_count END),0) AS current_count,
                COUNT(CASE WHEN sale_day>=?3 AND sale_count>0 THEN 1 END) AS current_days,
                COALESCE(SUM(CASE WHEN sale_day<?3 THEN sale_count END),0) AS prior_count,
                COUNT(CASE WHEN sale_day<?3 AND sale_count>0 THEN 1 END) AS prior_days,
                CAST(SUM(CASE WHEN sale_day>=?3 THEN net_sales_idr END) AS TEXT) AS current_net,
                CAST(SUM(CASE WHEN sale_day<?3 THEN net_sales_idr END) AS TEXT) AS prior_net
             FROM growth_daily_sales WHERE merchant_id=?1 AND sale_day BETWEEN ?2 AND ?4"
        ).bind(&[d1_str(merchant),d1_str(&previous_start.to_string()),d1_str(&start.to_string()),d1_str(&end.to_string())])?,
        db.prepare(format!(
            "WITH entries AS (
                SELECT total_cogs_idr,accepted_at,
                       ({CONFIRMED}) AS confirmed,
                       (reconciliation_required=0 AND ((status='COMPLETED' AND payment_verification='PAID_VERIFIED')
                           OR (status='REFUNDED' AND payment_verification='REFUNDED'))) AS reconciled,
                       ({confirmed_cost}) AS costed
                FROM sales_transactions s WHERE merchant_id=?1 AND accepted_at>=?2 AND accepted_at<?3
                  AND payment_method='CASH'
             )
             SELECT COUNT(*) AS recorded_sales,COUNT(CASE WHEN reconciled THEN 1 END) AS reconciled_sales,
                    COUNT(CASE WHEN costed THEN 1 END) AS costed_sales,
                    CAST(SUM(CASE WHEN costed THEN total_cogs_idr END) AS TEXT) AS cost_idr,
                    MAX(CASE WHEN confirmed THEN accepted_at END) AS latest_confirmed_sale
             FROM entries"
        )).bind(&scope)?,
        expense_evidence_query(db, merchant, start, today)?,
        db.prepare(
            "SELECT COUNT(*) AS total,COUNT(CASE WHEN q.value=l.book_milli THEN 1 END) AS verified
             FROM stocktakes s JOIN stocktake_postings p ON p.stocktake_id=s.id AND p.action='APPLIED'
             JOIN stocktake_lines l ON l.stocktake_id=s.id
             JOIN json_each(s.counted_json) q ON q.key=l.product_id
             WHERE s.merchant_id=?1 AND p.created_at>=?2 AND p.created_at<?3"
        ).bind(&scope)?,
        db.prepare(format!(
            "WITH customers_seen AS (
                SELECT customer_id,COUNT(*) AS purchases
                FROM sales_transactions WHERE merchant_id=?1 AND accepted_at>=?2 AND accepted_at<?3
                   AND customer_id IS NOT NULL AND {CONFIRMED} GROUP BY customer_id
             )
             SELECT COALESCE(SUM(purchases),0) AS customer_sales,COUNT(*) AS identified_customers,
                   COUNT(CASE WHEN purchases>1 THEN 1 END) AS repeat_customers,
                   (SELECT COUNT(*) FROM customers WHERE merchant_id=?1) AS crm_contacts,
                   (SELECT COUNT(*) FROM customers WHERE merchant_id=?1 AND member_code IS NOT NULL) AS members
             FROM customers_seen"
        )).bind(&scope)?,
        db.prepare(
            "SELECT COUNT(*) AS total,COUNT(CASE WHEN p.quiz_passed=1 THEN 1 END) AS verified
             FROM users u JOIN academy_progress p ON p.learner_id=u.id
             WHERE u.merchant_id=?1 AND p.updated_at>=?2 AND p.updated_at<?3 AND p.quiz_score_pct IS NOT NULL"
        ).bind(&scope)?,
    ])
}

pub(crate) fn evidence_from_results(
    results: &[D1Result],
    days: u16,
    today: NaiveDate,
) -> Result<ScoreEvidence, ApiFailure> {
    let (start, end, previous_start, previous_end) = score_dates(days, today);
    let sales: SalesDays = row(&results[0])?;
    let tx: TransactionEvidence = row(&results[1])?;
    let expenses: ExpenseEvidence = row(&results[2])?;
    let inventory: CountEvidence = row(&results[3])?;
    let customers: CustomerEvidence = row(&results[4])?;
    let learning: CountEvidence = row(&results[5])?;
    Ok(ScoreEvidence {
        period_start: start.to_string(),
        period_end: end.to_string(),
        baseline_start: previous_start.to_string(),
        baseline_end: previous_end.to_string(),
        latest_confirmed_sale: tx.latest_confirmed_sale,
        net_sales_idr: amount(sales.current_net)?,
        baseline_sales_idr: amount(sales.prior_net)?,
        cost_idr: amount(tx.cost_idr)?,
        expenses_idr: amount(expenses.amount_idr)?,
        sales_count: sales.current_count,
        sales_days: sales.current_days,
        baseline_count: sales.prior_count,
        baseline_days: sales.prior_days,
        costed_sales: tx.costed_sales,
        posted_expenses: expenses.entries,
        stocktake_lines: inventory.total,
        matching_stocktake_lines: inventory.verified,
        recorded_sales: tx.recorded_sales,
        reconciled_sales: tx.reconciled_sales,
        customer_sales: customers.customer_sales,
        identified_customers: customers.identified_customers,
        repeat_customers: customers.repeat_customers,
        crm_contacts: customers.crm_contacts,
        members: customers.members,
        academy_quizzes: learning.total,
        academy_passes: learning.verified,
    })
}

pub(crate) async fn load_evidence(
    db: &D1Database,
    merchant: &str,
    days: u16,
    today: NaiveDate,
) -> Result<ScoreEvidence, ApiFailure> {
    let results = db
        .batch(evidence_queries(db, merchant, days, today)?)
        .await?;
    evidence_from_results(&results, days, today)
}

#[derive(Deserialize)]
struct StoredSnapshot {
    sequence: i64,
    evidence_hash: String,
    report_json: String,
}

pub async fn evaluate(
    db: &D1Database,
    merchant: &str,
    save: bool,
) -> Result<GrowthScoreProfile, ApiFailure> {
    for _ in 0..3 {
        let rule = rules::active(db).await?;
        let evidence =
            load_evidence(db, merchant, rule.rules.window_days, business_today()).await?;
        let evidence_json = serde_json::to_string(&evidence)
            .map_err(|_| ApiFailure::internal("Bukti penilaian tidak dapat disimpan"))?;
        let fingerprint = format!("{:x}", Sha256::digest(evidence_json.as_bytes()));
        let latest = db
            .prepare(
                "SELECT sequence,evidence_hash,report_json FROM growth_score_snapshots
             WHERE merchant_id=?1 ORDER BY sequence DESC LIMIT 1",
            )
            .bind(&[d1_str(merchant)])?
            .first::<StoredSnapshot>(None)
            .await?;
        let previous = latest
            .as_ref()
            .map(|row| deserialize_report(&row.report_json))
            .transpose()?;
        let same_evidence = latest
            .as_ref()
            .zip(previous.as_ref())
            .is_some_and(|(row, report)| {
                report.rule_version == rule.version && row.evidence_hash == fingerprint
            });
        let report = match previous {
            Some(saved) if same_evidence => saved,
            previous => {
                let mut decision =
                    evaluate_score(rule.version, now_utc_rfc3339(), &rule.rules, evidence)?;
                if let Some(previous) = previous {
                    decision.changes = score_changes(&decision, &previous);
                }
                let sequence = latest.as_ref().map_or(0, |row| row.sequence);
                if save && !save_snapshot(db, merchant, sequence, &fingerprint, &decision).await? {
                    continue;
                }
                decision
            }
        };
        let history = db
            .prepare(
                "SELECT rule_version,period_end,assessed_at,score,coverage_pct
             FROM growth_score_snapshots WHERE merchant_id=?1 ORDER BY sequence DESC LIMIT 30",
            )
            .bind(&[d1_str(merchant)])?
            .all()
            .await?
            .results::<ScoreHistoryPoint>()?;
        return Ok(GrowthScoreProfile { report, history });
    }
    Err(ApiFailure::conflict(
        "Skor berubah saat disimpan. Muat ulang dan coba lagi.",
    ))
}

async fn save_snapshot(
    db: &D1Database,
    merchant: &str,
    previous_sequence: i64,
    fingerprint: &str,
    report: &ScoreReport,
) -> Result<bool, ApiFailure> {
    let encoded = serde_json::to_string(report)
        .map_err(|_| ApiFailure::internal("Hasil penilaian tidak dapat disimpan"))?;
    let score = report
        .score
        .map(|value| d1_i64(i64::from(value)))
        .transpose()?;
    let inserted = db.prepare(
        "INSERT INTO growth_score_snapshots (id,merchant_id,sequence,rule_version,period_end,
            assessed_at,score,coverage_pct,evidence_hash,report_json)
         SELECT ?1,?2,?3+1,?4,?5,?6,?7,?8,?9,?10
         WHERE EXISTS (SELECT 1 FROM active_growth_score_rule WHERE singleton=1 AND version=?4)
            AND COALESCE((SELECT MAX(sequence) FROM growth_score_snapshots WHERE merchant_id=?2),0)=?3
         RETURNING id"
    )
    .bind(&[
        d1_str(&new_uuid_v7()),
        d1_str(merchant),
        d1_i64(previous_sequence)?,
        d1_i64(report.rule_version)?,
        d1_str(&report.evidence.period_end),
        d1_str(&report.assessed_at),
        score.unwrap_or(wasm_bindgen::JsValue::NULL),
        d1_i64(i64::from(report.coverage_pct))?,
        d1_str(fingerprint),
        d1_str(&encoded),
    ])?
    .first::<String>(Some("id"))
    .await?;
    Ok(inserted.is_some())
}

fn deserialize_report(encoded: &str) -> Result<ScoreReport, ApiFailure> {
    serde_json::from_str(encoded)
        .map_err(|_| ApiFailure::internal("Hasil penilaian tersimpan tidak dapat dibaca"))
}
