use chrono::{Days, NaiveDate};
use newsystem_pos_domain::{
    operating_profit_evidence, retention_bps, RETENTION_MINIMUM_COHORT, RETENTION_MINIMUM_LINK_BPS,
};
use newsystem_pos_shared_types::{CustomerRetention, OutcomeMeasurement, OutcomeMetric};
use serde::Deserialize;
use worker::{D1Database, D1PreparedStatement, D1Result};

use crate::{
    db::{d1_str, ApiFailure},
    growth_score::{amount, expense_evidence_query, utc_start, ExpenseEvidence, CONFIRMED},
};

use super::{
    financial_goals::{margin_query, MarginEvidence},
    first,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct OutcomeWindow {
    pub metric: OutcomeMetric,
    pub from: NaiveDate,
    pub through: NaiveDate,
    pub comparison_days: u64,
}

#[derive(Deserialize)]
struct CohortRow {
    cohort_customers: u64,
    returning_customers: u64,
    cohort_sales: u64,
    cohort_linked_sales: u64,
    followup_sales: u64,
    followup_linked_sales: u64,
}

fn retention_query(
    db: &D1Database,
    merchant: &str,
    cohort_start: NaiveDate,
    from: NaiveDate,
    through: NaiveDate,
) -> Result<D1PreparedStatement, ApiFailure> {
    Ok(db.prepare(format!(
        "WITH purchases AS MATERIALIZED (
             SELECT customer_id,accepted_at<?3 AS in_cohort
             FROM sales_transactions
             WHERE merchant_id=?1 AND accepted_at>=?2 AND accepted_at<?4
               AND grand_total_idr>tax_idr AND {CONFIRMED}
         ), participants AS (
             SELECT MAX(in_cohort) AS purchased_before, MAX(NOT in_cohort) AS purchased_again
             FROM purchases WHERE customer_id IS NOT NULL GROUP BY customer_id
         )
         SELECT COUNT(CASE WHEN in_cohort THEN 1 END) AS cohort_sales,
             COUNT(CASE WHEN in_cohort AND customer_id IS NOT NULL THEN 1 END) AS cohort_linked_sales,
             COUNT(CASE WHEN NOT in_cohort THEN 1 END) AS followup_sales,
             COUNT(CASE WHEN NOT in_cohort AND customer_id IS NOT NULL THEN 1 END) AS followup_linked_sales,
             (SELECT COUNT(*) FROM participants WHERE purchased_before) AS cohort_customers,
             (SELECT COUNT(*) FROM participants WHERE purchased_before AND purchased_again) AS returning_customers
         FROM purchases"
    )).bind(&[
        d1_str(merchant),d1_str(&utc_start(cohort_start)),d1_str(&utc_start(from)),
        d1_str(&utc_start(through + Days::new(1))),
    ])?)
}

fn retention(
    result: &D1Result,
    cohort_start: NaiveDate,
    from: NaiveDate,
    through: NaiveDate,
) -> Result<CustomerRetention, ApiFailure> {
    let evidence = first::<CohortRow>(result)?
        .ok_or_else(|| ApiFailure::internal("Bukti retensi tidak tersedia"))?;
    let mut report = CustomerRetention {
        cohort_start: cohort_start.to_string(),
        cohort_end: (from - Days::new(1)).to_string(),
        followup_start: from.to_string(),
        followup_end: through.to_string(),
        cohort_customers: evidence.cohort_customers,
        returning_customers: evidence.returning_customers,
        cohort_sales: evidence.cohort_sales,
        cohort_linked_sales: evidence.cohort_linked_sales,
        followup_sales: evidence.followup_sales,
        followup_linked_sales: evidence.followup_linked_sales,
        minimum_cohort: RETENTION_MINIMUM_COHORT,
        minimum_link_bps: RETENTION_MINIMUM_LINK_BPS,
        retention_bps: None,
    };
    report.retention_bps = retention_bps(&report);
    Ok(report)
}

fn recent_dates(today: NaiveDate) -> (NaiveDate, NaiveDate, NaiveDate) {
    let start = today - Days::new(30);
    (start - Days::new(30), start, today - Days::new(1))
}

pub(super) fn recent_retention_query(
    db: &D1Database,
    merchant: &str,
    today: NaiveDate,
) -> Result<D1PreparedStatement, ApiFailure> {
    let (cohort, start, end) = recent_dates(today);
    retention_query(db, merchant, cohort, start, end)
}

pub(super) fn recent_retention_from_result(
    result: &D1Result,
    today: NaiveDate,
) -> Result<CustomerRetention, ApiFailure> {
    let (cohort, start, end) = recent_dates(today);
    retention(result, cohort, start, end)
}

pub(super) async fn recent_retention(
    db: &D1Database,
    merchant: &str,
    today: NaiveDate,
) -> Result<CustomerRetention, ApiFailure> {
    let result = recent_retention_query(db, merchant, today)?.all().await?;
    recent_retention_from_result(&result, today)
}

impl OutcomeWindow {
    pub(super) fn prepare(
        self,
        db: &D1Database,
        merchant: &str,
        statements: &mut Vec<D1PreparedStatement>,
    ) -> Result<(), ApiFailure> {
        match self.metric {
            OutcomeMetric::OperatingProfit => {
                statements.push(margin_query(db, merchant, self.from, self.through)?);
                statements.push(expense_evidence_query(
                    db,
                    merchant,
                    self.from,
                    self.through + Days::new(1),
                )?);
            }
            OutcomeMetric::CustomerRetention => statements.push(retention_query(
                db,
                merchant,
                self.from - Days::new(self.comparison_days),
                self.from,
                self.through,
            )?),
        }
        Ok(())
    }

    pub(super) fn read(
        self,
        mut results: impl Iterator<Item = D1Result>,
    ) -> Result<OutcomeMeasurement, ApiFailure> {
        let missing = || ApiFailure::internal("Bukti target usaha tidak tersedia");
        let result = results.next().ok_or_else(missing)?;
        match self.metric {
            OutcomeMetric::OperatingProfit => {
                let sales = first::<MarginEvidence>(&result)?.ok_or_else(missing)?;
                let expenses = first::<ExpenseEvidence>(&results.next().ok_or_else(missing)?)?
                    .ok_or_else(missing)?;
                Ok(OutcomeMeasurement::OperatingProfit(
                    operating_profit_evidence(
                        amount(sales.net_sales)?,
                        amount(sales.cogs)?,
                        amount(expenses.amount_idr)?,
                        sales.sales,
                        sales.with_cost,
                        expenses.entries,
                    ),
                ))
            }
            OutcomeMetric::CustomerRetention => {
                Ok(OutcomeMeasurement::CustomerRetention(retention(
                    &result,
                    self.from - Days::new(self.comparison_days),
                    self.from,
                    self.through,
                )?))
            }
        }
    }
}
