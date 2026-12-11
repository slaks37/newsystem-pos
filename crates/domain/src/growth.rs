use crate::DomainError;
use chrono::{Datelike, Days, NaiveDate};
use karsa_shared_types::{CreateFinancialGoal, CreateGrowthTarget, FinancialGoalMetric};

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
