use crate::DomainError;
use chrono::{Datelike, Days, NaiveDate};
use newsystem_pos_shared_types::{
    CreateFinancialGoal, CreateGrowthTarget, CreateOperationGoal, CreateOutcomeGoal,
    CustomerRetention, FinancialGoalMetric, OperatingProfitEvidence, OperationMetric,
    OutcomeMetric,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrowthPeriod {
    pub starts_on: NaiveDate,
    pub due_on: NaiveDate,
    pub baseline_start: NaiveDate,
    pub baseline_end: NaiveDate,
}

pub fn normalize_growth_target(
    request: &mut CreateGrowthTarget,
) -> Result<GrowthPeriod, DomainError> {
    normalize_goal_label(&mut request.label)?;
    if !(1..=1_000_000_000_000).contains(&request.target_idr) {
        return Err(DomainError::Validation(
            "Target omzet harus antara Rp1 dan Rp1 triliun".into(),
        ));
    }
    growth_period(&request.starts_on, &request.due_on)
}

pub fn normalize_financial_goal(
    request: &mut CreateFinancialGoal,
) -> Result<GrowthPeriod, DomainError> {
    normalize_goal_label(&mut request.label)?;
    let (maximum, message) = match request.metric {
        FinancialGoalMetric::GrossMargin => {
            (10_000, "Target margin kotor harus antara 0,01% dan 100%")
        }
        FinancialGoalMetric::CashReserve => (
            1_000_000_000_000,
            "Target cadangan kas harus antara Rp1 dan Rp1 triliun",
        ),
    };
    if !(1..=maximum).contains(&request.target_value) {
        return Err(DomainError::Validation(message.into()));
    }
    let mut period = growth_period(&request.starts_on, &request.due_on)?;
    if request.metric == FinancialGoalMetric::CashReserve {
        period.baseline_start = period.baseline_end;
    }
    Ok(period)
}

pub const BASELINE_MINIMUM_SALE_DAYS: u64 = 5;
pub const BASELINE_MINIMUM_SALES: u64 = 10;
pub const RETENTION_MINIMUM_COHORT: u64 = 3;
pub const RETENTION_MINIMUM_LINK_BPS: u64 = 3_500;

pub fn normalize_outcome_goal(
    request: &mut CreateOutcomeGoal,
) -> Result<GrowthPeriod, DomainError> {
    normalize_goal_label(&mut request.label)?;
    let (maximum, message) = match request.metric {
        OutcomeMetric::OperatingProfit => (
            1_000_000_000_000,
            "Target laba operasional harus antara Rp1 dan Rp1 triliun",
        ),
        OutcomeMetric::CustomerRetention => (10_000, "Target retensi harus antara 0,01% dan 100%"),
    };
    if !(1..=maximum).contains(&request.target_value) {
        return Err(DomainError::Validation(message.into()));
    }
    growth_period(&request.starts_on, &request.due_on)
}

pub fn normalize_operation_goal(
    request: &mut CreateOperationGoal,
) -> Result<GrowthPeriod, DomainError> {
    normalize_goal_label(&mut request.label)?;
    if !(1..=10_000).contains(&request.target_value) {
        let message = match request.metric {
            OperationMetric::StockAccuracy => "Target akurasi stok harus antara 0,01% dan 100%",
            OperationMetric::OutletExpansion => "Target ekspansi harus antara 1 dan 10.000 outlet",
            OperationMetric::TeamTraining => "Target pelatihan harus antara 1 dan 10.000 staf",
        };
        return Err(DomainError::Validation(message.into()));
    }
    growth_period(&request.starts_on, &request.due_on)
}

pub fn stock_accuracy(eligible: u64, checked: u64, matching: u64) -> (u64, Option<i64>) {
    // Cover at least 30% of the catalogue and three products when available.
    let coverage = (u128::from(eligible) * 3).div_ceil(10) as u64;
    let minimum = coverage.max(eligible.min(3));
    let accuracy =
        (eligible > 0 && checked >= minimum && checked <= eligible && matching <= checked)
            .then(|| (u128::from(matching) * 10_000 / u128::from(checked)) as i64);
    (minimum, accuracy)
}

pub fn operating_profit_evidence(
    net_sales_idr: Option<i64>,
    cogs_idr: Option<i64>,
    expenses_idr: Option<i64>,
    confirmed_sales: u64,
    sales_with_hpp: u64,
    expense_records: u64,
) -> OperatingProfitEvidence {
    let cogs_idr = cogs_idr.filter(|_| confirmed_sales > 0 && confirmed_sales == sales_with_hpp);
    let expenses_idr = expenses_idr.filter(|_| expense_records > 0);
    let amount_idr = net_sales_idr
        .filter(|value| *value > 0)
        .zip(cogs_idr)
        .zip(expenses_idr)
        .and_then(|((sales, cost), expenses)| {
            i64::try_from(i128::from(sales) - i128::from(cost) - i128::from(expenses)).ok()
        });
    OperatingProfitEvidence {
        amount_idr,
        net_sales_idr,
        cogs_idr,
        expenses_idr,
        confirmed_sales,
        sales_with_hpp,
        expense_records,
    }
}

pub fn retention_bps(observed: &CustomerRetention) -> Option<i64> {
    let adequate = |linked, total| {
        total > 0
            && u128::from(linked) * 10_000
                >= u128::from(total) * u128::from(observed.minimum_link_bps)
    };
    if observed.cohort_customers < observed.minimum_cohort
        || observed.returning_customers > observed.cohort_customers
        || !adequate(observed.cohort_linked_sales, observed.cohort_sales)
        || !adequate(observed.followup_linked_sales, observed.followup_sales)
    {
        return None;
    }
    i64::try_from(
        (u128::from(observed.returning_customers) * 10_000)
            .checked_div(u128::from(observed.cohort_customers))?,
    )
    .ok()
}

fn normalize_goal_label(label: &mut String) -> Result<(), DomainError> {
    *label = label.trim().to_owned();
    if label.is_empty() || label.chars().count() > 80 {
        return Err(DomainError::Validation(
            "Nama target wajib berisi 1–80 karakter".into(),
        ));
    }
    Ok(())
}

fn growth_period(starts_on: &str, due_on: &str) -> Result<GrowthPeriod, DomainError> {
    let invalid_period = || {
        DomainError::Validation(
            "Gunakan periode WIB antara 1 dan 366 hari dengan tanggal yang valid".into(),
        )
    };
    let parse_date = |value: &str| {
        NaiveDate::parse_from_str(value, "%Y-%m-%d")
            .ok()
            .filter(|date| (2000..=2100).contains(&date.year()) && date.to_string() == value)
            .ok_or_else(invalid_period)
    };
    let starts_on = parse_date(starts_on)?;
    let due_on = parse_date(due_on)?;
    let days = (due_on - starts_on).num_days() + 1;
    if !(1..=366).contains(&days) {
        return Err(invalid_period());
    }
    Ok(GrowthPeriod {
        starts_on,
        due_on,
        baseline_start: starts_on - Days::new(days as u64),
        baseline_end: starts_on - Days::new(1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_accuracy_requires_coverage_and_preserves_verified_zero() {
        assert_eq!(stock_accuracy(0, 0, 0), (0, None));
        assert_eq!(stock_accuracy(2, 1, 1), (2, None));
        assert_eq!(stock_accuracy(21, 6, 6), (7, None));
        assert_eq!(stock_accuracy(21, 7, 0), (7, Some(0)));
        assert_eq!(stock_accuracy(21, 7, 6), (7, Some(8571)));
        assert_eq!(stock_accuracy(2, 3, 3), (2, None));
    }

    #[test]
    fn operational_profit_requires_complete_hpp_and_posted_expenses() {
        let read = |hpp, expenses, entries| {
            operating_profit_evidence(Some(100_000), Some(45_000), expenses, 3, hpp, entries)
                .amount_idr
        };
        assert_eq!(read(2, Some(20_000), 1), None);
        assert_eq!(read(3, None, 0), None);
        assert_eq!(read(3, Some(20_000), 1), Some(35_000));
        assert_eq!(read(3, Some(70_000), 1), Some(-15_000));
    }

    #[test]
    fn retention_counts_a_measured_zero_and_requires_link_coverage_in_both_periods() {
        let mut proof = CustomerRetention {
            cohort_start: String::new(),
            cohort_end: String::new(),
            followup_start: String::new(),
            followup_end: String::new(),
            cohort_customers: 3,
            returning_customers: 0,
            cohort_sales: 10,
            cohort_linked_sales: 4,
            followup_sales: 10,
            followup_linked_sales: 4,
            minimum_cohort: RETENTION_MINIMUM_COHORT,
            minimum_link_bps: RETENTION_MINIMUM_LINK_BPS,
            retention_bps: None,
        };
        assert_eq!(retention_bps(&proof), Some(0));
        proof.returning_customers = 2;
        assert_eq!(retention_bps(&proof), Some(6_666));
        proof.followup_linked_sales = 3;
        assert_eq!(retention_bps(&proof), None);
        proof.followup_linked_sales = 4;
        proof.cohort_customers = 2;
        assert_eq!(retention_bps(&proof), None);
    }

    #[test]
    fn normalizes_label_and_preserves_comparable_calendar_periods() {
        let mut input = CreateGrowthTarget {
            idempotency_key: "example".into(),
            label: " Target Desember ".into(),
            target_idr: 1_000_000,
            starts_on: "2026-12-01".into(),
            due_on: "2026-12-31".into(),
        };
        let period = normalize_growth_target(&mut input).unwrap();
        assert_eq!(input.label, "Target Desember");
        assert_eq!(period.baseline_start.to_string(), "2026-10-31");
        assert_eq!(period.baseline_end.to_string(), "2026-11-30");
        input.due_on = "2028-01-01".into();
        assert!(normalize_growth_target(&mut input).is_err());
        input.due_on = "2026-11-30".into();
        assert!(normalize_growth_target(&mut input).is_err());
        input.due_on = "2026-02-31".into();
        assert!(normalize_growth_target(&mut input).is_err());
    }
}
