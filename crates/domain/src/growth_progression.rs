mod missions;

pub use missions::{evaluate_missions, MissionInputs};

use newsystem_pos_shared_types::{
    BusinessLevel, GrowthMeasureUnit, LevelCriterion, LevelRequirements, ScoreEvidence, SectorCode,
};

pub const LEVEL_RULE_VERSION: i64 = 1;

pub fn gross_margin_bps(
    net_sales: Option<i64>,
    cogs: Option<i64>,
    sales: u64,
    with_cost: u64,
) -> Option<i64> {
    let sales_value = net_sales.filter(|value| *value > 0)?;
    let cogs = cogs?;
    if sales == 0 || sales != with_cost {
        return None;
    }
    let profit = i128::from(sales_value) - i128::from(cogs);
    let value = (profit * 10_000).div_euclid(i128::from(sales_value));
    i64::try_from(value).ok()
}

pub fn tracks_inventory(sector: SectorCode) -> bool {
    matches!(
        sector,
        SectorCode::Retail | SectorCode::Minimarket | SectorCode::FoodBeverage
    )
}

struct LevelFloor {
    active_days: i64,
    sales: i64,
    prior_days: i64,
    reconciliation: i64,
    margin_premium: Option<i64>,
    operations: i64,
    positive_operating_profit: bool,
    academy_passes: i64,
}

const LEVEL_FLOORS: [LevelFloor; 5] = [
    LevelFloor {
        active_days: 5,
        sales: 8,
        prior_days: 0,
        reconciliation: 8_500,
        margin_premium: None,
        operations: 0,
        positive_operating_profit: false,
        academy_passes: 0,
    },
    LevelFloor {
        active_days: 10,
        sales: 18,
        prior_days: 5,
        reconciliation: 9_000,
        margin_premium: Some(0),
        operations: 0,
        positive_operating_profit: false,
        academy_passes: 0,
    },
    LevelFloor {
        active_days: 15,
        sales: 30,
        prior_days: 10,
        reconciliation: 9_500,
        margin_premium: Some(250),
        operations: 3,
        positive_operating_profit: false,
        academy_passes: 0,
    },
    LevelFloor {
        active_days: 18,
        sales: 45,
        prior_days: 15,
        reconciliation: 9_700,
        margin_premium: Some(500),
        operations: 5,
        positive_operating_profit: true,
        academy_passes: 0,
    },
    LevelFloor {
        active_days: 20,
        sales: 60,
        prior_days: 18,
        reconciliation: 9_800,
        margin_premium: Some(750),
        operations: 7,
        positive_operating_profit: true,
        academy_passes: 1,
    },
];

fn count(value: u64) -> Option<i64> {
    i64::try_from(value).ok()
}

fn coverage(verified: u64, total: u64) -> Option<i64> {
    let result = (i128::from(verified) * 10_000).checked_div(i128::from(total))?;
    i64::try_from(result).ok()
}

fn criterion(
    label: &str,
    observed: Option<i64>,
    minimum: i64,
    unit: GrowthMeasureUnit,
) -> LevelCriterion {
    LevelCriterion {
        label: label.into(),
        observed,
        minimum,
        unit,
    }
}

pub fn evaluate_levels(
    sector: SectorCode,
    first_sale: bool,
    score: &ScoreEvidence,
    prior_margin: Option<i64>,
) -> Vec<LevelRequirements> {
    use GrowthMeasureUnit::*;
    let sector_margin = match sector {
        SectorCode::Retail | SectorCode::Minimarket => 1_000,
        SectorCode::FoodBeverage => 1_500,
        SectorCode::Laundry | SectorCode::Carwash | SectorCode::Salon => 1_200,
    };
    let current_margin = gross_margin_bps(
        score.net_sales_idr,
        score.cost_idr,
        score.sales_count,
        score.costed_sales,
    );
    let operating_profit = crate::operating_profit_evidence(
        score.net_sales_idr,
        score.cost_idr,
        score.expenses_idr,
        score.sales_count,
        score.costed_sales,
        score.posted_expenses,
    )
    .amount_idr;
    let mut levels = vec![LevelRequirements {
        level: BusinessLevel::Starter,
        criteria: vec![criterion(
            "Penjualan terverifikasi pertama",
            Some(i64::from(first_sale)),
            1,
            Records,
        )],
    }];
    for (level, floor) in BusinessLevel::ALL.into_iter().skip(1).zip(LEVEL_FLOORS) {
        let mut checks = vec![
            criterion(
                "Hari dengan penjualan terkonfirmasi",
                count(score.sales_days),
                floor.active_days,
                Days,
            ),
            criterion(
                "Penjualan tunai terkonfirmasi",
                count(score.sales_count),
                floor.sales,
                Records,
            ),
            criterion(
                "Transaksi dengan rekonsiliasi sesuai",
                coverage(score.reconciled_sales, score.recorded_sales),
                floor.reconciliation,
                BasisPoints,
            ),
        ];
        if let Some(premium) = floor.margin_premium {
            let minimum_margin = sector_margin + premium;
            checks.extend([
                criterion(
                    "Hari dengan penjualan pada periode pembanding",
                    count(score.baseline_days),
                    floor.prior_days,
                    Days,
                ),
                criterion(
                    "Margin kotor periode penilaian",
                    current_margin,
                    minimum_margin,
                    BasisPoints,
                ),
                criterion(
                    "Margin kotor periode pembanding",
                    prior_margin,
                    minimum_margin,
                    BasisPoints,
                ),
            ]);
        } else {
            checks.push(criterion(
                "Penjualan dengan HPP lengkap",
                coverage(score.costed_sales, score.sales_count),
                8_000,
                BasisPoints,
            ));
        }
        if floor.operations > 0 {
            let (label, actual) = if tracks_inventory(sector) {
                (
                    "Baris stok opname cocok sebelum koreksi",
                    score.matching_stocktake_lines,
                )
            } else {
                (
                    "Pelanggan yang kembali bertransaksi",
                    score.repeat_customers,
                )
            };
            checks.push(criterion(label, count(actual), floor.operations, Records));
        }
        if floor.positive_operating_profit {
            checks.push(criterion(
                "Laba setelah biaya operasional tercatat",
                operating_profit,
                1,
                Rupiah,
            ));
        }
        if floor.academy_passes > 0 {
            checks.push(criterion(
                "Kuis Academy lulus",
                count(score.academy_passes),
                floor.academy_passes,
                Records,
            ));
        }
        levels.push(LevelRequirements {
            level,
            criteria: checks,
        });
    }
    levels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn margin_requires_cost_coverage_and_uses_conservative_basis_points() {
        assert_eq!(gross_margin_bps(Some(100), Some(70), 9, 8), None);
        assert_eq!(gross_margin_bps(Some(0), Some(0), 9, 9), None);
        assert_eq!(gross_margin_bps(Some(30_000), Some(30_001), 9, 9), Some(-1));
        assert_eq!(
            gross_margin_bps(Some(10_000), Some(6_250), 1, 1),
            Some(3_750)
        );
    }

    #[test]
    fn six_free_levels_distinguish_stock_and_service_evidence() {
        let evidence = ScoreEvidence {
            net_sales_idr: Some(100_000),
            cost_idr: Some(60_000),
            expenses_idr: Some(10_000),
            posted_expenses: 2,
            sales_days: 22,
            sales_count: 65,
            costed_sales: 65,
            baseline_days: 21,
            recorded_sales: 65,
            reconciled_sales: 65,
            matching_stocktake_lines: 8,
            academy_passes: 2,
            ..Default::default()
        };
        let rank = |sector| {
            evaluate_levels(sector, true, &evidence, Some(4_000))
                .into_iter()
                .take_while(|entry| entry.criteria.iter().all(LevelCriterion::met))
                .last()
                .map(|entry| entry.level)
        };
        assert_eq!(
            rank(SectorCode::Retail),
            Some(BusinessLevel::InvestmentReady)
        );
        assert_eq!(rank(SectorCode::Salon), Some(BusinessLevel::Grower));
    }
}
