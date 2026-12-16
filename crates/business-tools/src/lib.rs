//! Shared deterministic fixed-point Rust calculators for Indonesian UMKM.
//! Used identically by the public SEO tools (`/tools/*`), Business OS, and MCP tools.
//! Zero binary floating-point arithmetic; all assumptions explicitly reported.

mod planning;
pub use planning::*;

use newsystem_pos_shared_types::MoneyIdr;
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CalculatorError {
    #[error("input tidak valid: {0}")]
    InvalidInput(String),
    #[error("perhitungan melebihi batas aman")]
    Overflow,
}

fn round_idr(val: Decimal) -> Result<i64, CalculatorError> {
    val.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
        .to_i64()
        .ok_or(CalculatorError::Overflow)
}

fn round_pct_x100(val: Decimal) -> i64 {
    val.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
        .checked_mul(Decimal::from(100))
        .and_then(|d| d.to_i64())
        .unwrap_or(0)
}

/// HPP (Harga Pokok Penjualan / Product Cost) calculation input.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductCostInput {
    pub material_cost_idr: i64,
    pub packaging_cost_idr: i64,
    pub direct_labor_idr: i64,
    pub overhead_idr: i64,
    pub yield_units: i64,
    /// Target gross margin in percentage (e.g., 40 = 40%).
    pub target_margin_pct: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductCostResult {
    pub total_batch_cost_idr: i64,
    pub hpp_per_unit_idr: i64,
    pub recommended_selling_price_idr: i64,
    pub gross_profit_per_unit_idr: i64,
    pub target_margin_pct: i32,
    pub disclaimer: &'static str,
}

pub fn calculate_product_cost(
    input: &ProductCostInput,
) -> Result<ProductCostResult, CalculatorError> {
    if input.material_cost_idr < 0
        || input.packaging_cost_idr < 0
        || input.direct_labor_idr < 0
        || input.overhead_idr < 0
    {
        return Err(CalculatorError::InvalidInput(
            "Komponen biaya tidak boleh negatif".into(),
        ));
    }
    if input.yield_units <= 0 {
        return Err(CalculatorError::InvalidInput(
            "Jumlah hasil produksi (yield) harus lebih dari 0".into(),
        ));
    }
    if !(0..=95).contains(&input.target_margin_pct) {
        return Err(CalculatorError::InvalidInput(
            "Target margin harus antara 0% sampai 95%".into(),
        ));
    }

    let total_batch = input
        .material_cost_idr
        .checked_add(input.packaging_cost_idr)
        .and_then(|v| v.checked_add(input.direct_labor_idr))
        .and_then(|v| v.checked_add(input.overhead_idr))
        .ok_or(CalculatorError::Overflow)?;

    let hpp_dec = Decimal::from(total_batch) / Decimal::from(input.yield_units);
    let hpp_unit = round_idr(hpp_dec)?;

    let divisor = Decimal::from(100 - input.target_margin_pct) / Decimal::from(100);
    let selling_price = round_idr(hpp_dec / divisor)?;
    let gross_profit = selling_price - hpp_unit;

    Ok(ProductCostResult {
        total_batch_cost_idr: total_batch,
        hpp_per_unit_idr: hpp_unit,
        recommended_selling_price_idr: selling_price,
        gross_profit_per_unit_idr: gross_profit,
        target_margin_pct: input.target_margin_pct,
        disclaimer: "Estimasi matematis berdasarkan komponen biaya yang dimasukkan; tidak menjamin hasil komersial aktual.",
    })
}

/// Profit Margin & Markup Calculator.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfitMarginInput {
    pub selling_price_idr: i64,
    pub cost_idr: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfitMarginResult {
    pub gross_profit_idr: i64,
    /// Margin percentage * 100 (basis points, e.g., 4000 = 40.00%).
    pub margin_bps: i64,
    /// Markup percentage * 100 (e.g., 6667 = 66.67%).
    pub markup_bps: i64,
    pub margin_display: String,
    pub markup_display: String,
    pub health_note: &'static str,
}

pub fn calculate_profit_margin(
    input: &ProfitMarginInput,
) -> Result<ProfitMarginResult, CalculatorError> {
    if input.selling_price_idr <= 0 || input.cost_idr < 0 {
        return Err(CalculatorError::InvalidInput(
            "Harga jual harus > 0 dan HPP >= 0".into(),
        ));
    }
    let profit = input.selling_price_idr - input.cost_idr;
    let margin_pct =
        (Decimal::from(profit) * Decimal::from(100)) / Decimal::from(input.selling_price_idr);
    let margin_bps = round_pct_x100(margin_pct);

    let markup_bps = if input.cost_idr > 0 {
        let mk = (Decimal::from(profit) * Decimal::from(100)) / Decimal::from(input.cost_idr);
        round_pct_x100(mk)
    } else {
        0
    };

    let health_note = if profit <= 0 {
        "Harga jual tidak menutup HPP (rugi per unit)."
    } else if margin_bps < 2_000 {
        "Margin tipis (<20%); pastikan volume penjualan tinggi dan biaya operasional terkendali."
    } else if margin_bps < 4_500 {
        "Margin moderat (20%–45%); umum untuk ritel dan kuliner harian."
    } else {
        "Margin sehat (>=45%); memberi ruang baik untuk biaya operasional dan promosi."
    };

    Ok(ProfitMarginResult {
        gross_profit_idr: profit,
        margin_bps,
        markup_bps,
        margin_display: format!("{:.2}%", margin_bps as f64 / 100.0),
        markup_display: format!("{:.2}%", markup_bps as f64 / 100.0),
        health_note,
    })
}

/// Break-Even Point (BEP) Calculator.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BreakEvenInput {
    pub monthly_fixed_cost_idr: i64,
    pub selling_price_per_unit_idr: i64,
    pub variable_cost_per_unit_idr: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BreakEvenResult {
    pub contribution_margin_per_unit_idr: i64,
    pub break_even_units: i64,
    pub break_even_revenue_idr: i64,
    pub daily_units_target_30d: i64,
    pub summary_id: String,
}

pub fn calculate_break_even_target(
    input: &BreakEvenInput,
) -> Result<BreakEvenResult, CalculatorError> {
    if input.monthly_fixed_cost_idr < 0
        || input.selling_price_per_unit_idr <= 0
        || input.variable_cost_per_unit_idr < 0
    {
        return Err(CalculatorError::InvalidInput(
            "Biaya tetap >= 0, harga jual > 0, dan biaya variabel >= 0".into(),
        ));
    }
    let cm = input.selling_price_per_unit_idr - input.variable_cost_per_unit_idr;
    if cm <= 0 {
        return Err(CalculatorError::InvalidInput(
            "Harga jual harus lebih besar dari biaya variabel per unit agar bisa mencapai titik impas (BEP)".into(),
        ));
    }
    // Ceiling division so business at least covers fixed costs
    let bep_units = (input.monthly_fixed_cost_idr + cm - 1) / cm;
    let bep_rev = bep_units
        .checked_mul(input.selling_price_per_unit_idr)
        .ok_or(CalculatorError::Overflow)?;
    let daily_units = (bep_units + 29) / 30;

    Ok(BreakEvenResult {
        contribution_margin_per_unit_idr: cm,
        break_even_units: bep_units,
        break_even_revenue_idr: bep_rev,
        daily_units_target_30d: daily_units,
        summary_id: format!(
            "Target impas: {} unit/bulan ({} omzet), atau minimal {} unit/hari.",
            bep_units,
            MoneyIdr(bep_rev).format_idr(),
            daily_units
        ),
    })
}

/// Inventory Reorder Point & Safety Stock Calculator.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReorderPointInput {
    pub avg_daily_sales_units: i64,
    pub max_daily_sales_units: i64,
    pub avg_lead_time_days: i64,
    pub max_lead_time_days: i64,
    pub current_stock_units: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReorderPointResult {
    pub safety_stock_units: i64,
    pub reorder_point_units: i64,
    pub estimated_days_until_stockout: i64,
    pub recommended_order_qty_units: i64,
    pub action_required: bool,
}

pub fn calculate_inventory_reorder(
    input: &ReorderPointInput,
) -> Result<ReorderPointResult, CalculatorError> {
    if input.avg_daily_sales_units <= 0
        || input.max_daily_sales_units < input.avg_daily_sales_units
        || input.avg_lead_time_days <= 0
        || input.max_lead_time_days < input.avg_lead_time_days
    {
        return Err(CalculatorError::InvalidInput(
            "Penjualan harian & lead time harus > 0, dan nilai maksimum >= rata-rata".into(),
        ));
    }

    let max_demand = input
        .max_daily_sales_units
        .checked_mul(input.max_lead_time_days)
        .ok_or(CalculatorError::Overflow)?;
    let avg_demand = input
        .avg_daily_sales_units
        .checked_mul(input.avg_lead_time_days)
        .ok_or(CalculatorError::Overflow)?;
    let safety_stock = (max_demand - avg_demand).max(0);
    let reorder_point = avg_demand
        .checked_add(safety_stock)
        .ok_or(CalculatorError::Overflow)?;
    let days_left = if input.current_stock_units <= 0 {
        0
    } else {
        input.current_stock_units / input.avg_daily_sales_units
    };
    let action_required = input.current_stock_units <= reorder_point;
    let target_cycle_stock = avg_demand * 2 + safety_stock;
    let recommended_order = (target_cycle_stock - input.current_stock_units).max(0);

    Ok(ReorderPointResult {
        safety_stock_units: safety_stock,
        reorder_point_units: reorder_point,
        estimated_days_until_stockout: days_left,
        recommended_order_qty_units: recommended_order,
        action_required,
    })
}

/// Employee Commission Calculator (Carwash / Salon / Sales).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommissionInput {
    pub gross_sales_idr: i64,
    pub commission_bps: i32,
    pub fixed_bonus_idr: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommissionResult {
    pub percentage_commission_idr: i64,
    pub total_commission_idr: i64,
}

pub fn calculate_employee_commission(
    input: &CommissionInput,
) -> Result<CommissionResult, CalculatorError> {
    if input.gross_sales_idr < 0 || input.fixed_bonus_idr < 0 {
        return Err(CalculatorError::InvalidInput(
            "Nilai penjualan dan bonus harus >= 0".into(),
        ));
    }
    let pct = MoneyIdr(input.gross_sales_idr)
        .apply_bps(input.commission_bps)
        .map_err(|e| CalculatorError::InvalidInput(e.to_string()))?;
    let total = pct
        .0
        .checked_add(input.fixed_bonus_idr)
        .ok_or(CalculatorError::Overflow)?;
    Ok(CommissionResult {
        percentage_commission_idr: pct.0,
        total_commission_idr: total,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hpp_calculator_computes_exact_unit_cost_and_target_price() {
        let res = calculate_product_cost(&ProductCostInput {
            material_cost_idr: 120_000,
            packaging_cost_idr: 30_000,
            direct_labor_idr: 30_000,
            overhead_idr: 20_000,
            yield_units: 20,
            target_margin_pct: 50,
        })
        .unwrap();
        assert_eq!(res.total_batch_cost_idr, 200_000);
        assert_eq!(res.hpp_per_unit_idr, 10_000);
        assert_eq!(res.recommended_selling_price_idr, 20_000);
        assert_eq!(res.gross_profit_per_unit_idr, 10_000);
    }

    #[test]
    fn profit_margin_and_markup_are_accurate() {
        let res = calculate_profit_margin(&ProfitMarginInput {
            selling_price_idr: 25_000,
            cost_idr: 15_000,
        })
        .unwrap();
        assert_eq!(res.gross_profit_idr, 10_000);
        assert_eq!(res.margin_bps, 4_000); // 40.00%
        assert_eq!(res.markup_bps, 6_667); // 66.67%
    }

    #[test]
    fn break_even_and_reorder_calculations_work() {
        let bep = calculate_break_even_target(&BreakEvenInput {
            monthly_fixed_cost_idr: 6_000_000,
            selling_price_per_unit_idr: 25_000,
            variable_cost_per_unit_idr: 10_000,
        })
        .unwrap();
        assert_eq!(bep.contribution_margin_per_unit_idr, 15_000);
        assert_eq!(bep.break_even_units, 400);
        assert_eq!(bep.break_even_revenue_idr, 10_000_000);
        assert_eq!(bep.daily_units_target_30d, 14);

        let rop = calculate_inventory_reorder(&ReorderPointInput {
            avg_daily_sales_units: 10,
            max_daily_sales_units: 16,
            avg_lead_time_days: 3,
            max_lead_time_days: 5,
            current_stock_units: 40,
        })
        .unwrap();
        // safety = 16*5 - 10*3 = 80 - 30 = 50; ROP = 30 + 50 = 80
        assert_eq!(rop.safety_stock_units, 50);
        assert_eq!(rop.reorder_point_units, 80);
        assert!(rop.action_required);
    }
}
