use crate::CalculatorError;
use serde::{Deserialize, Serialize};

const MAX_INPUT_IDR: i64 = 1_000_000_000_000;

fn validate_money(amounts: &[i64]) -> Result<(), CalculatorError> {
    if amounts
        .iter()
        .any(|amount| !(0..=MAX_INPUT_IDR).contains(amount))
    {
        return Err(invalid("Masukkan nilai antara Rp0 dan Rp1 triliun"));
    }
    Ok(())
}

fn invalid(message: &str) -> CalculatorError {
    CalculatorError::InvalidInput(message.into())
}

fn ceil_div(amount: i64, divisor: i64) -> i64 {
    amount / divisor + i64::from(amount % divisor != 0)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CashFlowPlanInput {
    pub opening_cash_idr: i64,
    pub inflows_idr: i64,
    pub outflows_idr: i64,
}

#[derive(Debug, Serialize)]
pub struct CashFlowPlan {
    pub net_cash_flow_idr: i64,
    pub closing_cash_idr: i64,
    pub shortfall_idr: i64,
}

pub fn calculate_cash_flow(input: &CashFlowPlanInput) -> Result<CashFlowPlan, CalculatorError> {
    validate_money(&[
        input.opening_cash_idr,
        input.inflows_idr,
        input.outflows_idr,
    ])?;
    let net_cash_flow_idr = input.inflows_idr - input.outflows_idr;
    let closing_cash_idr = input.opening_cash_idr + net_cash_flow_idr;
    Ok(CashFlowPlan {
        net_cash_flow_idr,
        closing_cash_idr,
        shortfall_idr: (-closing_cash_idr).max(0),
    })
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CashRunwayInput {
    pub available_cash_idr: i64,
    pub monthly_inflows_idr: i64,
    pub monthly_outflows_idr: i64,
}

#[derive(Debug, Serialize)]
pub struct CashRunway {
    pub monthly_burn_idr: i64,
    pub runway_months_x100: Option<i64>,
}

pub fn calculate_cash_runway(input: &CashRunwayInput) -> Result<CashRunway, CalculatorError> {
    validate_money(&[
        input.available_cash_idr,
        input.monthly_inflows_idr,
        input.monthly_outflows_idr,
    ])?;
    let monthly_burn_idr = (input.monthly_outflows_idr - input.monthly_inflows_idr).max(0);
    Ok(CashRunway {
        monthly_burn_idr,
        runway_months_x100: (monthly_burn_idr > 0)
            .then(|| input.available_cash_idr * 100 / monthly_burn_idr),
    })
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevenueTargetInput {
    pub monthly_fixed_cost_idr: i64,
    pub target_operating_profit_idr: i64,
    pub contribution_margin_pct: i64,
}

#[derive(Debug, Serialize)]
pub struct RevenueTargetPlan {
    pub minimum_monthly_revenue_idr: i64,
    pub required_contribution_idr: i64,
}

pub fn calculate_revenue_target(
    input: &RevenueTargetInput,
) -> Result<RevenueTargetPlan, CalculatorError> {
    validate_money(&[
        input.monthly_fixed_cost_idr,
        input.target_operating_profit_idr,
    ])?;
    if !(1..=100).contains(&input.contribution_margin_pct) {
        return Err(invalid("Margin kontribusi harus antara 1% dan 100%"));
    }
    let required_contribution_idr =
        input.monthly_fixed_cost_idr + input.target_operating_profit_idr;
    Ok(RevenueTargetPlan {
        minimum_monthly_revenue_idr: ceil_div(
            required_contribution_idr * 100,
            input.contribution_margin_pct,
        ),
        required_contribution_idr,
    })
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DailySalesTargetInput {
    pub monthly_revenue_target_idr: i64,
    pub average_ticket_idr: i64,
    pub trading_days: i64,
}

#[derive(Debug, Serialize)]
pub struct DailySalesTargetPlan {
    pub minimum_daily_revenue_idr: i64,
    pub minimum_daily_transactions: i64,
}

pub fn calculate_daily_sales_target(
    input: &DailySalesTargetInput,
) -> Result<DailySalesTargetPlan, CalculatorError> {
    validate_money(&[input.monthly_revenue_target_idr, input.average_ticket_idr])?;
    if !(1..=31).contains(&input.trading_days) || input.average_ticket_idr == 0 {
        return Err(invalid(
            "Hari buka harus 1–31 dan nilai transaksi rata-rata harus lebih dari Rp0",
        ));
    }
    let minimum_daily_revenue_idr = ceil_div(input.monthly_revenue_target_idr, input.trading_days);
    Ok(DailySalesTargetPlan {
        minimum_daily_revenue_idr,
        minimum_daily_transactions: ceil_div(minimum_daily_revenue_idr, input.average_ticket_idr),
    })
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutletExpansionInput {
    pub setup_idr: i64,
    pub initial_stock_idr: i64,
    pub monthly_revenue_idr: i64,
    pub monthly_fixed_cost_idr: i64,
    pub contribution_margin_pct: i64,
}

#[derive(Debug, Serialize)]
pub struct OutletExpansionPlan {
    pub initial_cost_idr: i64,
    pub projected_monthly_operating_profit_idr: i64,
    pub estimated_payback_months: Option<i64>,
}

pub fn calculate_outlet_expansion(
    input: &OutletExpansionInput,
) -> Result<OutletExpansionPlan, CalculatorError> {
    validate_money(&[
        input.setup_idr,
        input.initial_stock_idr,
        input.monthly_revenue_idr,
        input.monthly_fixed_cost_idr,
    ])?;
    if !(0..=100).contains(&input.contribution_margin_pct) {
        return Err(invalid("Margin kontribusi harus antara 0% dan 100%"));
    }
    let initial_cost_idr = input.setup_idr + input.initial_stock_idr;
    let projected_monthly_operating_profit_idr =
        input.monthly_revenue_idr * input.contribution_margin_pct / 100
            - input.monthly_fixed_cost_idr;
    Ok(OutletExpansionPlan {
        initial_cost_idr,
        projected_monthly_operating_profit_idr,
        estimated_payback_months: (projected_monthly_operating_profit_idr > 0)
            .then(|| ceil_div(initial_cost_idr, projected_monthly_operating_profit_idr)),
    })
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapitalRequirementInput {
    pub opening_cost_idr: i64,
    pub available_cash_idr: i64,
    pub monthly_inflows_idr: i64,
    pub monthly_outflows_idr: i64,
    pub reserve_months: i64,
}

#[derive(Debug, Serialize)]
pub struct CapitalRequirementPlan {
    pub operating_reserve_idr: i64,
    pub total_capital_needed_idr: i64,
    pub funding_gap_idr: i64,
}

pub fn calculate_capital_requirement(
    input: &CapitalRequirementInput,
) -> Result<CapitalRequirementPlan, CalculatorError> {
    validate_money(&[
        input.opening_cost_idr,
        input.available_cash_idr,
        input.monthly_inflows_idr,
        input.monthly_outflows_idr,
    ])?;
    if !(1..=24).contains(&input.reserve_months) {
        return Err(invalid("Jangka cadangan harus antara 1 dan 24 bulan"));
    }
    let deficit_per_month = (input.monthly_outflows_idr - input.monthly_inflows_idr).max(0);
    let operating_reserve_idr = deficit_per_month * input.reserve_months;
    let total_capital_needed_idr = input.opening_cost_idr + operating_reserve_idr;
    Ok(CapitalRequirementPlan {
        operating_reserve_idr,
        total_capital_needed_idr,
        funding_gap_idr: (total_capital_needed_idr - input.available_cash_idr).max(0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cash_deficit_and_runway_handle_zero_divisors() {
        let plan = calculate_cash_flow(&CashFlowPlanInput {
            opening_cash_idr: 2_000,
            inflows_idr: 4_000,
            outflows_idr: 8_000,
        })
        .unwrap();
        assert_eq!(plan.closing_cash_idr, -2_000);
        assert_eq!(plan.shortfall_idr, 2_000);
        let mut runway = CashRunwayInput {
            available_cash_idr: 10_000,
            monthly_inflows_idr: 4_000,
            monthly_outflows_idr: 7_000,
        };
        assert_eq!(
            calculate_cash_runway(&runway).unwrap().runway_months_x100,
            Some(333)
        );
        runway.monthly_inflows_idr = 7_000;
        assert_eq!(
            calculate_cash_runway(&runway).unwrap().runway_months_x100,
            None
        );
        runway.monthly_inflows_idr = -1;
        assert!(calculate_cash_runway(&runway).is_err());
    }

    #[test]
    fn sales_targets_round_up_and_expansion_uses_fixed_point() {
        let mut revenue = RevenueTargetInput {
            monthly_fixed_cost_idr: 70_000,
            target_operating_profit_idr: 13_500,
            contribution_margin_pct: 31,
        };
        assert_eq!(
            calculate_revenue_target(&revenue)
                .unwrap()
                .minimum_monthly_revenue_idr,
            269_355
        );
        revenue.contribution_margin_pct = 0;
        assert!(calculate_revenue_target(&revenue).is_err());

        let daily = DailySalesTargetInput {
            monthly_revenue_target_idr: 31_001,
            average_ticket_idr: 1_000,
            trading_days: 31,
        };
        assert_eq!(
            calculate_daily_sales_target(&daily)
                .unwrap()
                .minimum_daily_transactions,
            2
        );
        let expansion = OutletExpansionInput {
            setup_idr: 700_000,
            initial_stock_idr: 300_000,
            monthly_revenue_idr: 500_000,
            monthly_fixed_cost_idr: 150_000,
            contribution_margin_pct: 40,
        };
        assert_eq!(
            calculate_outlet_expansion(&expansion)
                .unwrap()
                .estimated_payback_months,
            Some(20)
        );
    }

    #[test]
    fn capital_shortage_uses_a_deficit_reserve() {
        let capital = CapitalRequirementInput {
            opening_cost_idr: 700_000,
            available_cash_idr: 120_000,
            monthly_inflows_idr: 40_000,
            monthly_outflows_idr: 60_000,
            reserve_months: 3,
        };
        let result = calculate_capital_requirement(&capital).unwrap();
        assert_eq!(result.operating_reserve_idr, 60_000);
        assert_eq!(result.funding_gap_idr, 640_000);
    }
}
