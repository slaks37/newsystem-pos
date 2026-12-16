use chrono::{Days, NaiveDate};
use newsystem_pos_domain::{evaluate_levels, evaluate_missions, MissionInputs, LEVEL_RULE_VERSION};
use newsystem_pos_shared_types::{
    now_utc_rfc3339, BusinessLevel, FinancialGoal, FinancialGoalMetric, GrowthMission,
    GrowthMissionAward, GrowthProgression, LevelAchievement, LevelCriterion, SectorCode,
};
use serde::{Deserialize, Serialize};
use worker::{D1Database, D1PreparedStatement};

use crate::{
    db::{d1_str, ApiFailure},
    growth_score::{business_today, load_evidence},
};

use super::financial_goals::{self, attained, stored_date};

const LEVEL_WINDOW_DAYS: u16 = 30;

#[derive(Deserialize)]
struct ProgressMeta {
    sector: String,
    first_sale_at: Option<String>,
    first_sale_xp: Option<i64>,
    first_sale_version: Option<i64>,
    passed_today: u64,
    active_products: u64,
    products_with_hpp: u64,
    consistency_days: u64,
    achieved_cash_on: Option<String>,
    achieved_margin_on: Option<String>,
}

async fn metadata(
    db: &D1Database,
    merchant: &str,
    from: NaiveDate,
    through: NaiveDate,
) -> Result<ProgressMeta, ApiFailure> {
    db.prepare(
        "SELECT COALESCE(m.retail_format,m.sector) AS sector,f.earned_at AS first_sale_at,
                f.xp AS first_sale_xp,f.rule_version AS first_sale_version,
           (SELECT COUNT(*) FROM academy_quiz_passes a JOIN users u ON u.id=a.learner_id
            WHERE u.merchant_id=m.id AND a.first_passed_at>=?4 AND a.first_passed_at<?5) AS passed_today,
           (SELECT COUNT(*) FROM products WHERE merchant_id=m.id AND active=1 AND is_service=0) AS active_products,
           (SELECT COUNT(*) FROM products WHERE merchant_id=m.id AND active=1 AND is_service=0 AND cost_idr>0) AS products_with_hpp,
           (SELECT COUNT(*) FROM growth_daily_sales WHERE merchant_id=m.id AND sale_count>0
              AND sale_day BETWEEN ?2 AND ?3) AS consistency_days,
           (SELECT MAX(c.measured_through) FROM growth_financial_goal_completions c
              JOIN growth_financial_goals t ON c.goal_id=t.id
              WHERE t.merchant_id=m.id AND t.metric='cash_reserve') AS achieved_cash_on,
           (SELECT MAX(c.measured_through) FROM growth_financial_goal_completions c
              JOIN growth_financial_goals t ON c.goal_id=t.id
              WHERE t.merchant_id=m.id AND t.metric='gross_margin') AS achieved_margin_on
         FROM merchants m
         LEFT JOIN growth_xp_ledger f ON f.merchant_id=m.id AND f.rule_code='first-sale'
         WHERE m.id=?1"
    ).bind(&[d1_str(merchant),d1_str(&from.to_string()),d1_str(&through.to_string()),
        d1_str(&crate::growth_score::utc_start(through+Days::new(1))),
        d1_str(&crate::growth_score::utc_start(through+Days::new(2)))])?
        .first::<ProgressMeta>(None).await?.ok_or_else(|| ApiFailure::not_found("Usaha tidak ditemukan"))
}

#[derive(Deserialize)]
struct SavedLevel {
    level: BusinessLevel,
    rule_version: i64,
    earned_at: String,
    measured_through: String,
    criteria_json: String,
}

async fn history(
    db: &D1Database,
    merchant: &str,
) -> Result<(Vec<LevelAchievement>, Vec<GrowthMissionAward>), ApiFailure> {
    let rows = db.batch(vec![
        db.prepare(
            "SELECT level,rule_version,earned_at,measured_through,criteria_json FROM growth_level_achievements
             WHERE merchant_id=?1 ORDER BY earned_at DESC,level"
        ).bind(&[d1_str(merchant)])?,
        db.prepare(
            "SELECT mission_code,title,verification,rule_version,xp,actual,required,measured_from,measured_through,earned_at
             FROM growth_mission_awards WHERE merchant_id=?1 ORDER BY earned_at DESC,mission_code"
        ).bind(&[d1_str(merchant)])?,
    ]).await?;
    let mut levels = rows[0]
        .results::<SavedLevel>()?
        .into_iter()
        .map(|row| {
            let criteria = serde_json::from_str(&row.criteria_json)
                .map_err(|_| ApiFailure::internal("Bukti level tersimpan tidak valid"))?;
            Ok(LevelAchievement {
                level: row.level,
                rule_version: row.rule_version,
                earned_at: row.earned_at,
                measured_through: row.measured_through,
                criteria,
            })
        })
        .collect::<Result<Vec<_>, ApiFailure>>()?;
    levels.sort_by_key(|level| std::cmp::Reverse(level.level));
    Ok((levels, rows[1].results::<GrowthMissionAward>()?))
}

fn encode<T: Serialize + ?Sized>(values: &T) -> Result<String, ApiFailure> {
    serde_json::to_string(values)
        .map_err(|_| ApiFailure::internal("Bukti penilaian tidak dapat disimpan"))
}

fn record_levels(
    db: &D1Database,
    merchant: &str,
    new_levels: &[LevelAchievement],
) -> Result<Option<D1PreparedStatement>, ApiFailure> {
    if new_levels.is_empty() {
        return Ok(None);
    }
    Ok(Some(db.prepare(
        "INSERT INTO growth_level_achievements(merchant_id,level,rule_version,earned_at,measured_through,criteria_json)
         SELECT ?1,row.value->>'level',row.value->>'rule_version',row.value->>'earned_at',
            row.value->>'measured_through',row.value->'criteria'
         FROM json_each(?2) row WHERE true
         ON CONFLICT(merchant_id,level) DO NOTHING"
    ).bind(&[d1_str(merchant), d1_str(&encode(new_levels)?)])?))
}

fn record_missions(
    db: &D1Database,
    merchant: &str,
    missions: &[GrowthMission],
    now: &str,
) -> Result<Option<D1PreparedStatement>, ApiFailure> {
    let completed = missions
        .iter()
        .filter(|mission| mission.award.is_none() && mission.actual >= mission.required)
        .map(|mission| GrowthMissionAward {
            mission_code: mission.code.clone(),
            title: mission.title.clone(),
            verification: mission.verification,
            rule_version: mission.rule_version,
            xp: mission.xp,
            actual: mission.actual,
            required: mission.required,
            measured_from: mission.measured_from.clone(),
            measured_through: mission.measured_through.clone(),
            earned_at: now.into(),
        })
        .collect::<Vec<_>>();
    if completed.is_empty() {
        return Ok(None);
    }
    Ok(Some(db.prepare(
        "INSERT INTO growth_mission_awards(merchant_id,mission_code,title,verification,rule_version,xp,
             actual,required,measured_from,measured_through,earned_at)
         SELECT ?1,row.value->>'mission_code',row.value->>'title',row.value->>'verification',
             row.value->>'rule_version',row.value->>'xp',row.value->>'actual',row.value->>'required',
             row.value->>'measured_from',row.value->>'measured_through',row.value->>'earned_at'
         FROM json_each(?2) row
         WHERE row.value->>'mission_code' NOT IN ('cash-reserve-target-met','gross-margin-target-met')
             OR EXISTS (
                 SELECT 1 FROM growth_financial_goal_completions c JOIN growth_financial_goals t ON t.id=c.goal_id
                 WHERE c.merchant_id=?1 AND c.measured_through=row.value->>'measured_through'
                   AND t.metric=CASE row.value->>'mission_code' WHEN 'cash-reserve-target-met' THEN 'cash_reserve'
                         ELSE 'gross_margin' END
             )
         ON CONFLICT(merchant_id,mission_code) DO NOTHING"
    ).bind(&[d1_str(merchant),d1_str(&encode(&completed)?)])?))
}

fn mission_awards(missions: &mut [GrowthMission], history: &[GrowthMissionAward]) {
    for mission in missions.iter_mut() {
        mission.award = history
            .iter()
            .find(|award| award.mission_code == mission.code)
            .cloned();
    }
    missions.sort_by_key(|mission| (mission.award.is_some(), !mission.recommended));
}

fn latest_met_date<'a>(
    goals: &'a [FinancialGoal],
    metric: FinancialGoalMetric,
    previous: Option<&'a str>,
) -> Option<&'a str> {
    goals
        .iter()
        .filter(|goal| goal.metric == metric)
        .filter_map(attained)
        .chain(previous)
        .max()
}

pub(super) async fn evaluate(
    db: &D1Database,
    merchant: &str,
    save: bool,
) -> Result<GrowthProgression, ApiFailure> {
    let today = business_today();
    let (mut goals, archived) = financial_goals::list(db, merchant, today).await?;
    let review_end = today - Days::new(1);
    let consistency_start = today - Days::new(60);
    let metadata = metadata(db, merchant, consistency_start, review_end).await?;
    let sector = SectorCode::parse(&metadata.sector)
        .ok_or_else(|| ApiFailure::internal("Jenis usaha tidak dikenali"))?;
    let evidence = load_evidence(db, merchant, LEVEL_WINDOW_DAYS, today).await?;
    let prior_margin = if evidence.baseline_count > 0 {
        financial_goals::margin_for(
            db,
            merchant,
            stored_date(&evidence.baseline_start)?,
            stored_date(&evidence.baseline_end)?,
        )
        .await?
        .value
    } else {
        None
    };
    let (mut levels, mut awards) = history(db, merchant).await?;
    let checks = evaluate_levels(
        sector,
        metadata.first_sale_at.is_some(),
        &evidence,
        prior_margin,
    );
    let reached = checks
        .iter()
        .take_while(|candidate| candidate.criteria.iter().all(LevelCriterion::met))
        .collect::<Vec<_>>();
    let current_level = reached.last().map(|entry| entry.level);
    let highest = levels.first().map(|entry| entry.level);
    let next_level = checks.get(reached.len()).cloned();
    let day = today.to_string();
    let consistency_start = consistency_start.to_string();
    use FinancialGoalMetric::{CashReserve, GrossMargin};
    let mut missions = evaluate_missions(&MissionInputs {
        evidence: &evidence,
        sector,
        achieved_level: highest.max(current_level),
        today: &day,
        consistency_start: &consistency_start,
        consistency_days: metadata.consistency_days,
        active_products: metadata.active_products,
        products_with_hpp: metadata.products_with_hpp,
        tracks_cash_goal: goals.iter().any(|goal| goal.metric == CashReserve),
        tracks_margin_goal: goals.iter().any(|goal| goal.metric == GrossMargin),
        cash_goal_achieved_on: latest_met_date(
            &goals,
            CashReserve,
            metadata.achieved_cash_on.as_deref(),
        ),
        margin_goal_achieved_on: latest_met_date(
            &goals,
            GrossMargin,
            metadata.achieved_margin_on.as_deref(),
        ),
    });
    // Quiz completions are final immediately. Financial levels still use closed days.
    if metadata.passed_today > 0 {
        if let Some(m) = missions.iter_mut().find(|m| m.code == "academy-first-pass") {
            m.actual += metadata.passed_today;
            m.measured_through = day.clone();
            m.recommended = false;
        }
    }
    mission_awards(&mut missions, &awards);

    if save {
        let now = now_utc_rfc3339();
        let mut earned_levels = Vec::new();
        for ready in reached {
            if levels.iter().any(|entry| entry.level == ready.level) {
                continue;
            }
            let (earned_at, measured_through, rule_version) =
                if ready.level == BusinessLevel::Starter {
                    let first_at = metadata.first_sale_at.as_deref().ok_or_else(|| {
                        ApiFailure::internal("Bukti penjualan pertama tidak tersedia")
                    })?;
                    let time = chrono::DateTime::parse_from_rfc3339(first_at)
                        .map_err(|_| ApiFailure::internal("Waktu penjualan pertama tidak valid"))?;
                    let date = (time.to_utc() + chrono::Duration::hours(7)).date_naive();
                    (
                        first_at.into(),
                        date.to_string(),
                        metadata.first_sale_version.unwrap_or(LEVEL_RULE_VERSION),
                    )
                } else {
                    (now.clone(), evidence.period_end.clone(), LEVEL_RULE_VERSION)
                };
            earned_levels.push(LevelAchievement {
                level: ready.level,
                rule_version,
                earned_at,
                measured_through,
                criteria: ready.criteria.clone(),
            });
        }
        let completions = financial_goals::record_completions(db, merchant, &goals, &now)?;
        let statements = [
            completions,
            record_levels(db, merchant, &earned_levels)?,
            record_missions(db, merchant, &missions, &now)?,
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
        if !statements.is_empty() {
            db.batch(statements).await?;
            (levels, awards) = history(db, merchant).await?;
            financial_goals::refresh_completions(db, merchant, &mut goals).await?;
            mission_awards(&mut missions, &awards);
        }
    }

    Ok(GrowthProgression {
        today: day,
        period_start: evidence.period_start,
        period_end: evidence.period_end,
        level_rule_version: LEVEL_RULE_VERSION,
        current_level,
        highest_level: levels.first().map(|entry| entry.level),
        next_level,
        level_history: levels,
        missions,
        total_xp: metadata.first_sale_xp.unwrap_or_default()
            + awards.iter().map(|entry| entry.xp).sum::<i64>(),
        mission_history: awards,
        financial_goals: goals,
        archived_financial_goals: archived,
    })
}
