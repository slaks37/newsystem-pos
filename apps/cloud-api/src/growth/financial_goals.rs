use std::collections::{BTreeMap, BTreeSet};

use chrono::{Days, NaiveDate};
use newsystem_pos_domain::{gross_margin_bps, normalize_financial_goal};
use newsystem_pos_finance::accounts;
use newsystem_pos_security::SessionClaims;
use newsystem_pos_shared_types::{
    new_uuid_v7, now_utc_rfc3339, CreateFinancialGoal, FinancialGoal, FinancialGoalCompletion,
    FinancialGoalMetric, FinancialMeasurement,
};
use serde::{Deserialize, Serialize};
use worker::{D1Database, D1PreparedStatement, D1Result};

use crate::{
    db::{d1_i64, d1_str, ApiFailure},
    growth_score::{amount, known_sale_cost, utc_start, CONFIRMED},
};

use super::{first, parse_id};

const SELECT_GOAL: &str = "SELECT t.id,t.label,t.metric,t.target_value,t.starts_on,t.due_on,
    t.baseline_start,t.baseline_end,t.archived_at,c.measured_value,c.measured_through,c.recorded_at
    FROM growth_financial_goals t LEFT JOIN growth_financial_goal_completions c
       ON c.goal_id=t.id AND c.merchant_id=t.merchant_id
    WHERE t.merchant_id=?1";
const ACTIVE_LIMIT: i64 = 12;

#[derive(Deserialize)]
struct GoalRow {
    id: String,
    label: String,
    metric: FinancialGoalMetric,
    target_value: i64,
    starts_on: String,
    due_on: String,
    baseline_start: String,
    baseline_end: String,
    archived_at: Option<String>,
    measured_value: Option<i64>,
    measured_through: Option<String>,
    recorded_at: Option<String>,
}

impl From<GoalRow> for FinancialGoal {
    fn from(row: GoalRow) -> Self {
        let completion = row
            .measured_value
            .zip(row.measured_through)
            .zip(row.recorded_at)
            .map(
                |((measured_value, measured_through), recorded_at)| FinancialGoalCompletion {
                    measured_value,
                    measured_through,
                    recorded_at,
                },
            );
        Self {
            id: row.id,
            label: row.label,
            metric: row.metric,
            target_value: row.target_value,
            starts_on: row.starts_on,
            due_on: row.due_on,
            baseline_start: row.baseline_start,
            baseline_end: row.baseline_end,
            archived_at: row.archived_at,
            baseline: FinancialMeasurement::default(),
            progress: FinancialMeasurement::default(),
            measured_through: None,
            completion,
        }
    }
}

pub(super) fn stored_date(value: &str) -> Result<NaiveDate, ApiFailure> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|_| ApiFailure::internal("Tanggal indikator tidak valid"))
}

#[derive(Deserialize)]
pub(super) struct MarginEvidence {
    pub(super) net_sales: Option<String>,
    pub(super) cogs: Option<String>,
    pub(super) sales: u64,
    pub(super) with_cost: u64,
}

fn margin(result: &D1Result) -> Result<FinancialMeasurement, ApiFailure> {
    let row = first::<MarginEvidence>(result)?
        .ok_or_else(|| ApiFailure::internal("Bukti margin tidak tersedia"))?;
    Ok(FinancialMeasurement {
        value: gross_margin_bps(
            amount(row.net_sales)?,
            amount(row.cogs)?,
            row.sales,
            row.with_cost,
        ),
        total_records: row.sales,
        verified_records: row.with_cost,
    })
}

pub(super) fn margin_query(
    db: &D1Database,
    merchant: &str,
    from: NaiveDate,
    through: NaiveDate,
) -> Result<D1PreparedStatement, ApiFailure> {
    let has_cost = known_sale_cost();
    Ok(db
        .prepare(format!(
            "WITH sales AS (
             SELECT grand_total_idr-tax_idr AS net_sales, total_cogs_idr, ({has_cost}) AS has_cost
             FROM sales_transactions s
             WHERE merchant_id=?1 AND accepted_at>=?2 AND accepted_at<?3 AND {CONFIRMED}
         )
         SELECT CAST(SUM(net_sales) AS TEXT) AS net_sales,
            CAST(SUM(CASE WHEN has_cost THEN total_cogs_idr END) AS TEXT) AS cogs,
            COUNT(*) AS sales, COUNT(CASE WHEN has_cost THEN 1 END) AS with_cost FROM sales"
        ))
        .bind(&[
            d1_str(merchant),
            d1_str(&utc_start(from)),
            d1_str(&utc_start(through + Days::new(1))),
        ])?)
}

pub(super) async fn margin_for(
    db: &D1Database,
    merchant: &str,
    from: NaiveDate,
    through: NaiveDate,
) -> Result<FinancialMeasurement, ApiFailure> {
    margin(&margin_query(db, merchant, from, through)?.all().await?)
}

#[derive(Deserialize)]
struct CashMove {
    day: String,
    net: String,
    records: u64,
}

pub(super) async fn cash_at(
    db: &D1Database,
    merchant: &str,
    dates: BTreeSet<NaiveDate>,
) -> Result<BTreeMap<NaiveDate, FinancialMeasurement>, ApiFailure> {
    let (Some(first_day), Some(last_day)) = (dates.first(), dates.last()) else {
        return Ok(BTreeMap::new());
    };
    let result = cash_query(db, merchant, *first_day, *last_day)?
        .all()
        .await?;
    cash_from_result(&result, dates)
}

pub(super) fn cash_query(
    db: &D1Database,
    merchant: &str,
    first_day: NaiveDate,
    last_day: NaiveDate,
) -> Result<D1PreparedStatement, ApiFailure> {
    // Group all postings before the first requested day into one opening balance.
    Ok(db.prepare(
        "SELECT CASE WHEN j.created_at<?2 THEN '' ELSE date(j.created_at,'+7 hours') END AS day,
            CAST(SUM(l.debit_idr-l.credit_idr) AS TEXT) AS net,COUNT(*) AS records
         FROM journal_entries j JOIN journal_lines l ON l.journal_entry_id=j.id
             AND l.merchant_id=j.merchant_id AND l.outlet_id=j.outlet_id
         WHERE j.merchant_id=?1 AND j.created_at<?3 AND l.account_code IN (?4,?5)
         GROUP BY day ORDER BY day"
    ).bind(&[
        d1_str(merchant), d1_str(&utc_start(first_day)), d1_str(&utc_start(last_day + Days::new(1))),
        d1_str(accounts::CASH_OUTLET), d1_str(accounts::BANK_SETTLEMENT)
    ])?)
}

pub(super) fn cash_from_result(
    result: &D1Result,
    dates: BTreeSet<NaiveDate>,
) -> Result<BTreeMap<NaiveDate, FinancialMeasurement>, ApiFailure> {
    let moves = result.results::<CashMove>()?;
    let invalid = || ApiFailure::internal("Saldo kas tercatat melewati rentang yang didukung");
    let mut by_day = BTreeMap::new();
    let mut pending = moves.iter().peekable();
    let mut balance = 0_i128;
    let mut records = 0_u64;
    for date in dates {
        let label = date.to_string();
        while let Some(row) = pending.next_if(|row| row.day <= label) {
            balance += row.net.parse::<i128>().map_err(|_| invalid())?;
            records = records.checked_add(row.records).ok_or_else(invalid)?;
        }
        let value = if records > 0 {
            Some(i64::try_from(balance).map_err(|_| invalid())?)
        } else {
            None
        };
        by_day.insert(
            date,
            FinancialMeasurement {
                value,
                total_records: records,
                verified_records: records,
            },
        );
    }
    Ok(by_day)
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Window {
    start: NaiveDate,
    end: NaiveDate,
}

impl Window {
    fn from_strings(start: &str, end: &str) -> Result<Self, ApiFailure> {
        Ok(Self {
            start: stored_date(start)?,
            end: stored_date(end)?,
        })
    }
}

async fn measure(
    db: &D1Database,
    merchant: &str,
    today: NaiveDate,
    goals: &mut [FinancialGoal],
) -> Result<(), ApiFailure> {
    let mut cash_dates = BTreeSet::new();
    let mut margin_windows = BTreeSet::new();
    let mut windows = Vec::with_capacity(goals.len());
    for goal in goals.iter() {
        let baseline = Window::from_strings(&goal.baseline_start, &goal.baseline_end)?;
        let baseline = (baseline.end < today).then_some(baseline);
        let current = Window::from_strings(&goal.starts_on, &goal.due_on)?;
        let current = (current.start <= today).then_some(Window {
            end: current.end.min(today),
            ..current
        });
        for window in [baseline, current].into_iter().flatten() {
            match goal.metric {
                FinancialGoalMetric::GrossMargin => {
                    margin_windows.insert(window);
                }
                FinancialGoalMetric::CashReserve => {
                    cash_dates.insert(window.end);
                }
            }
        }
        windows.push((baseline, current));
    }
    let cash = cash_at(db, merchant, cash_dates).await?;
    let mut margins = BTreeMap::new();
    if !margin_windows.is_empty() {
        let statements = margin_windows
            .iter()
            .map(|window| margin_query(db, merchant, window.start, window.end))
            .collect::<Result<Vec<_>, _>>()?;
        for (window, result) in margin_windows.into_iter().zip(db.batch(statements).await?) {
            margins.insert(window, margin(&result)?);
        }
    }
    for (goal, (baseline, current)) in goals.iter_mut().zip(windows) {
        let read = |window: Option<Window>| {
            window
                .and_then(|window| match goal.metric {
                    FinancialGoalMetric::GrossMargin => margins.get(&window),
                    FinancialGoalMetric::CashReserve => cash.get(&window.end),
                })
                .copied()
                .unwrap_or_default()
        };
        goal.baseline = read(baseline);
        goal.progress = read(current);
        goal.measured_through = current.map(|range| range.end.to_string());
    }
    Ok(())
}

pub(super) async fn list(
    db: &D1Database,
    merchant: &str,
    today: NaiveDate,
) -> Result<(Vec<FinancialGoal>, Vec<FinancialGoal>), ApiFailure> {
    let results = db.batch(vec![
        db.prepare(format!("{SELECT_GOAL} AND t.archived_at IS NULL ORDER BY t.created_at DESC,t.id DESC LIMIT ?2"))
            .bind(&[d1_str(merchant), d1_i64(ACTIVE_LIMIT)?])?,
        db.prepare(format!("{SELECT_GOAL} AND t.archived_at IS NOT NULL ORDER BY t.archived_at DESC,t.id DESC LIMIT 20"))
            .bind(&[d1_str(merchant)])?,
    ]).await?;
    let mut active = results[0]
        .results::<GoalRow>()?
        .into_iter()
        .map(FinancialGoal::from)
        .collect::<Vec<_>>();
    let archived = results[1]
        .results::<GoalRow>()?
        .into_iter()
        .map(FinancialGoal::from)
        .collect();
    measure(db, merchant, today, &mut active).await?;
    Ok((active, archived))
}

pub(super) async fn create(
    db: &D1Database,
    claims: &SessionClaims,
    today: NaiveDate,
    mut input: CreateFinancialGoal,
) -> Result<(bool, FinancialGoal), ApiFailure> {
    let period = normalize_financial_goal(&mut input)?;
    let key = parse_id(&input.idempotency_key)?;
    let merchant = &claims.merchant_id;
    let rows = db.batch(vec![
        db.prepare(
            "INSERT INTO growth_financial_goals(id,merchant_id,created_by,idempotency_key,label,
                metric,target_value,starts_on,due_on,baseline_start,baseline_end,created_at)
             SELECT ?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12
             WHERE (SELECT COUNT(*) FROM growth_financial_goals WHERE merchant_id=?2 AND archived_at IS NULL)<?13
             ON CONFLICT(merchant_id,idempotency_key) DO NOTHING"
        ).bind(&[
            d1_str(&new_uuid_v7()),d1_str(merchant),d1_str(&claims.user_id),d1_str(&key),
            d1_str(&input.label),d1_str(input.metric.code()),d1_i64(input.target_value)?,
            d1_str(&input.starts_on),d1_str(&input.due_on),d1_str(&period.baseline_start.to_string()),
            d1_str(&period.baseline_end.to_string()),d1_str(&now_utc_rfc3339()),d1_i64(ACTIVE_LIMIT)?,
        ])?,
        db.prepare(format!("{SELECT_GOAL} AND t.idempotency_key=?2"))
            .bind(&[d1_str(merchant),d1_str(&key)])?,
    ]).await?;
    let row = first::<GoalRow>(&rows[1])?.ok_or_else(|| {
        ApiFailure::conflict(
            "Arsipkan target sebelum menambah lebih dari 12 target margin dan kas aktif",
        )
    })?;
    if row.label != input.label
        || row.metric != input.metric
        || row.target_value != input.target_value
        || row.starts_on != input.starts_on
        || row.due_on != input.due_on
    {
        return Err(ApiFailure::conflict(
            "Kunci permintaan sudah dipakai untuk target berbeda",
        ));
    }
    let created = rows[0].meta()?.and_then(|meta| meta.changes) == Some(1);
    let mut goal = FinancialGoal::from(row);
    if goal.archived_at.is_none() {
        measure(db, merchant, today, std::slice::from_mut(&mut goal)).await?;
    }
    Ok((created, goal))
}

#[derive(Serialize)]
struct Achievement<'a> {
    id: &'a str,
    measured_value: i64,
    measured_through: &'a str,
}

pub(super) fn attained(goal: &FinancialGoal) -> Option<&str> {
    goal.progress
        .value
        .filter(|value| *value >= goal.target_value)?;
    goal.measured_through.as_deref()
}

pub(super) fn record_completions(
    db: &D1Database,
    merchant: &str,
    goals: &[FinancialGoal],
    now: &str,
) -> Result<Option<D1PreparedStatement>, ApiFailure> {
    let rows = goals
        .iter()
        .filter(|goal| goal.completion.is_none() && goal.archived_at.is_none())
        .filter_map(|goal| {
            Some(Achievement {
                id: &goal.id,
                measured_value: goal.progress.value?,
                measured_through: attained(goal)?,
            })
        })
        .collect::<Vec<_>>();
    if rows.is_empty() {
        return Ok(None);
    }
    let evidence = serde_json::to_string(&rows)
        .map_err(|_| ApiFailure::internal("Bukti target tidak dapat disimpan"))?;
    Ok(Some(db.prepare(
        "INSERT INTO growth_financial_goal_completions(goal_id,merchant_id,measured_value,measured_through,recorded_at)
         SELECT t.id,t.merchant_id,row.value->>'measured_value',row.value->>'measured_through',?3
         FROM json_each(?2) row JOIN growth_financial_goals t ON t.id=row.value->>'id' AND t.merchant_id=?1
         WHERE t.archived_at IS NULL AND row.value->>'measured_value'>=t.target_value
           AND row.value->>'measured_through' BETWEEN t.starts_on AND t.due_on
         ON CONFLICT(goal_id) DO NOTHING"
    ).bind(&[d1_str(merchant),d1_str(&evidence),d1_str(now)])?))
}

pub(super) async fn archive(
    db: &D1Database,
    merchant: &str,
    raw_id: &str,
    today: NaiveDate,
) -> Result<(), ApiFailure> {
    let id = parse_id(raw_id)?;
    let row = db
        .prepare(format!("{SELECT_GOAL} AND t.id=?2"))
        .bind(&[d1_str(merchant), d1_str(&id)])?
        .first::<GoalRow>(None)
        .await?
        .ok_or_else(|| ApiFailure::not_found("Target tidak ditemukan"))?;
    if row.archived_at.is_some() {
        return Ok(());
    }
    let mut goal = FinancialGoal::from(row);
    let range = std::slice::from_mut(&mut goal);
    measure(db, merchant, today, range).await?;
    let now = now_utc_rfc3339();
    let mut statements = record_completions(db, merchant, range, &now)?
        .into_iter()
        .collect::<Vec<_>>();
    statements.push(
        db.prepare(
            "UPDATE growth_financial_goals SET archived_at=COALESCE(archived_at,?3)
         WHERE merchant_id=?1 AND id=?2",
        )
        .bind(&[d1_str(merchant), d1_str(&id), d1_str(&now)])?,
    );
    db.batch(statements).await?;
    Ok(())
}

#[derive(Deserialize)]
struct CompletionRow {
    goal_id: String,
    measured_value: i64,
    measured_through: String,
    recorded_at: String,
}

pub(super) async fn refresh_completions(
    db: &D1Database,
    merchant: &str,
    goals: &mut [FinancialGoal],
) -> Result<(), ApiFailure> {
    let ids = goals
        .iter()
        .filter(|goal| goal.completion.is_none() && attained(goal).is_some())
        .map(|goal| goal.id.as_str())
        .collect::<Vec<_>>();
    if ids.is_empty() {
        return Ok(());
    }
    let encoded = serde_json::to_string(&ids)
        .map_err(|_| ApiFailure::internal("Riwayat target tidak tersedia"))?;
    let mut records = db.prepare(
        "SELECT goal_id,measured_value,measured_through,recorded_at FROM growth_financial_goal_completions
         WHERE merchant_id=?1 AND goal_id IN (SELECT value FROM json_each(?2))"
    ).bind(&[d1_str(merchant),d1_str(&encoded)])?.all().await?.results::<CompletionRow>()?
        .into_iter().map(|row| (row.goal_id, FinancialGoalCompletion {
            measured_value: row.measured_value, measured_through: row.measured_through, recorded_at: row.recorded_at,
        })).collect::<BTreeMap<_, _>>();
    for goal in goals {
        if let Some(record) = records.remove(&goal.id) {
            goal.completion = Some(record);
        }
    }
    Ok(())
}
