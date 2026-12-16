use std::collections::HashSet;

use newsystem_pos_shared_types::{
    ScoreComponent, ScoreCriterion, ScoreDimension, ScoreEvidence, ScoreReport, ScoreRules,
};

use crate::DomainError;

pub fn validate_score_rules(rules: &ScoreRules) -> Result<(), DomainError> {
    let dimensions: HashSet<_> = rules.criteria.iter().map(|rule| rule.dimension).collect();
    let valid_criteria = rules.criteria.iter().all(|rule| {
        let range = match rule.dimension {
            ScoreDimension::SalesGrowth => -10_000..=100_000,
            ScoreDimension::FinancialHealth => -100_000..=10_000,
            _ => 0..=10_000,
        };
        (1..=100).contains(&rule.weight_pct)
            && (1..=10_000).contains(&rule.minimum_records)
            && range.contains(&rule.floor_bps)
            && range.contains(&rule.target_bps)
            && rule.floor_bps < rule.target_bps
    });
    if !(7..=90).contains(&rules.window_days)
        || !(1..=rules.window_days).contains(&rules.min_sale_days)
        || !(60..=100).contains(&rules.min_coverage_pct)
        || !(1..=100).contains(&rules.min_customer_link_pct)
        || rules.criteria.len() != 6
        || dimensions.len() != 6
        || !valid_criteria
        || rules
            .criteria
            .iter()
            .map(|rule| rule.weight_pct)
            .sum::<u16>()
            != 100
    {
        return Err(DomainError::Validation(
            "Periksa enam dimensi unik, jumlah bobot 100%, cakupan, dan ambang setiap indikator."
                .into(),
        ));
    }
    Ok(())
}

fn ratio_bps(numerator: i128, denominator: i128) -> i64 {
    let result = numerator * 10_000 / denominator;
    result.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
}

fn proportion(known: u64, total: u64) -> i64 {
    ratio_bps(i128::from(known), i128::from(total))
}

fn measurement(
    criterion: &ScoreCriterion,
    rules: &ScoreRules,
    d: &ScoreEvidence,
) -> (Result<i64, &'static str>, u64) {
    let minimum = u64::from(criterion.minimum_records);
    let sale_days = u64::from(rules.min_sale_days);
    match criterion.dimension {
        ScoreDimension::FinancialHealth => {
            let result = match (d.net_sales_idr, d.cost_idr, d.expenses_idr) {
                (Some(revenue), Some(cost), Some(expenses))
                    if revenue > 0
                        && d.sales_count >= minimum
                        && d.sales_days >= sale_days
                        && d.costed_sales == d.sales_count
                        && d.posted_expenses > 0 =>
                {
                    Ok(ratio_bps(
                        i128::from(revenue) - i128::from(cost) - i128::from(expenses),
                        i128::from(revenue),
                    ))
                }
                _ => Err("Omzet, HPP atau catatan biaya periode ini belum mencukupi."),
            };
            (result, d.costed_sales)
        }
        ScoreDimension::SalesGrowth => {
            let result = match (d.net_sales_idr, d.baseline_sales_idr) {
                (Some(current), Some(baseline))
                    if baseline > 0
                        && d.sales_count >= minimum
                        && d.baseline_count >= minimum
                        && d.sales_days >= sale_days
                        && d.baseline_days >= sale_days =>
                {
                    Ok(ratio_bps(
                        i128::from(current) - i128::from(baseline),
                        i128::from(baseline),
                    ))
                }
                _ => Err("Kedua periode perlu lebih banyak hari dengan penjualan terkonfirmasi."),
            };
            (result, d.sales_count)
        }
        ScoreDimension::Operations => (
            if d.stocktake_lines < minimum {
                Err("Hasil stok opname terposting belum mencukupi.")
            } else {
                Ok(proportion(d.matching_stocktake_lines, d.stocktake_lines))
            },
            d.stocktake_lines,
        ),
        ScoreDimension::Governance => (
            if d.recorded_sales < minimum {
                Err("Jumlah transaksi yang dapat dibandingkan belum mencukupi.")
            } else {
                Ok(proportion(d.reconciled_sales, d.recorded_sales))
            },
            d.recorded_sales,
        ),
        ScoreDimension::CustomerGrowth => (
            if d.identified_customers < minimum
                || d.sales_count == 0
                || proportion(d.customer_sales, d.sales_count)
                    < i64::from(rules.min_customer_link_pct) * 100
            {
                Err("Porsi transaksi dengan pelanggan teridentifikasi belum mencukupi.")
            } else {
                Ok(proportion(d.repeat_customers, d.identified_customers))
            },
            d.identified_customers,
        ),
        ScoreDimension::Learning => (
            if d.academy_quizzes < minimum {
                Err("Bukti kuis Academy pada periode ini belum mencukupi.")
            } else {
                Ok(proportion(d.academy_passes, d.academy_quizzes))
            },
            d.academy_quizzes,
        ),
    }
}

pub fn evaluate_score(
    version: i64,
    assessed_at: String,
    rules: &ScoreRules,
    evidence: ScoreEvidence,
) -> Result<ScoreReport, DomainError> {
    validate_score_rules(rules)?;
    let mut weighted = 0_u32;
    let mut coverage = 0_u16;
    let mut components = Vec::with_capacity(rules.criteria.len());
    for criterion in &rules.criteria {
        let (metric, records) = measurement(criterion, rules, &evidence);
        let (_, source, recommendation) = criterion.dimension.labels();
        let (score, reason) = match metric {
            Ok(value) => {
                let floor = i64::from(criterion.floor_bps);
                let scale = i64::from(criterion.target_bps) - floor;
                let distance = value.clamp(floor, i64::from(criterion.target_bps)) - floor;
                let points = ((100 * distance + scale / 2) / scale) as u16;
                weighted += u32::from(points) * u32::from(criterion.weight_pct);
                coverage += criterion.weight_pct;
                (Some(points), source)
            }
            Err(reason) => (None, reason),
        };
        components.push(ScoreComponent {
            dimension: criterion.dimension,
            score,
            metric_bps: metric.ok(),
            weight_pct: criterion.weight_pct,
            records,
            reason: reason.to_owned(),
            action: (score != Some(100)).then(|| recommendation.to_owned()),
        });
    }
    let score = (coverage >= rules.min_coverage_pct)
        .then(|| ((weighted + u32::from(coverage / 2)) / u32::from(coverage)) as u16);
    Ok(ScoreReport {
        rule_version: version,
        assessed_at,
        score,
        coverage_pct: coverage,
        required_coverage_pct: rules.min_coverage_pct,
        evidence,
        components,
        changes: Vec::new(),
    })
}

pub fn score_changes(current: &ScoreReport, previous: &ScoreReport) -> Vec<String> {
    let mut changes = Vec::new();
    if current.rule_version != previous.rule_version {
        changes.push(format!(
            "Metode penilaian berubah dari versi {} ke {}.",
            previous.rule_version, current.rule_version
        ));
    }
    if current.coverage_pct != previous.coverage_pct {
        changes.push(format!(
            "Cakupan data berubah dari {}% ke {}%.",
            previous.coverage_pct, current.coverage_pct
        ));
    }
    for current in &current.components {
        let Some(old) = previous
            .components
            .iter()
            .find(|item| item.dimension == current.dimension)
        else {
            continue;
        };
        let (label, _, _) = current.dimension.labels();
        let description = match (old.score, current.score) {
            (None, Some(_)) => Some(format!("{label} kini memiliki bukti yang cukup.")),
            (Some(_), None) => Some(format!(
                "{label} belum memiliki bukti yang cukup pada periode baru."
            )),
            (Some(from), Some(to)) if from != to => {
                Some(format!("{label} berubah dari {from} menjadi {to}."))
            }
            _ => None,
        };
        changes.extend(description);
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_insufficient_evidence_from_a_measured_zero() {
        use ScoreDimension::*;

        let rules = ScoreRules {
            window_days: 14,
            min_sale_days: 1,
            min_coverage_pct: 85,
            min_customer_link_pct: 35,
            criteria: [
                (FinancialHealth, 30),
                (SalesGrowth, 20),
                (Operations, 20),
                (Governance, 15),
                (CustomerGrowth, 10),
                (Learning, 5),
            ]
            .map(|(dimension, weight_pct)| ScoreCriterion {
                dimension,
                weight_pct,
                floor_bps: 0,
                target_bps: 10_000,
                minimum_records: 1,
            })
            .to_vec(),
        };
        let evidence = ScoreEvidence {
            net_sales_idr: Some(100),
            baseline_sales_idr: Some(100),
            cost_idr: Some(90),
            expenses_idr: Some(10),
            sales_count: 1,
            sales_days: 1,
            baseline_count: 1,
            baseline_days: 1,
            costed_sales: 1,
            posted_expenses: 1,
            stocktake_lines: 1,
            recorded_sales: 1,
            customer_sales: 1,
            identified_customers: 1,
            academy_quizzes: 1,
            ..Default::default()
        };
        let zero = evaluate_score(1, String::new(), &rules, evidence.clone()).unwrap();
        assert_eq!((zero.score, zero.coverage_pct), (Some(0), 100));
        assert!(zero.components.iter().all(|part| part.score == Some(0)));

        let partial = evaluate_score(
            2,
            String::new(),
            &rules,
            ScoreEvidence {
                expenses_idr: None,
                posted_expenses: 0,
                ..evidence
            },
        )
        .unwrap();
        assert_eq!((partial.score, partial.coverage_pct), (None, 70));
        assert!(score_changes(&partial, &zero)
            .iter()
            .any(|reason| reason.contains("versi 1 ke 2")));
    }
}
