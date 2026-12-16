use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use newsystem_pos_domain::normalize_outcome_goal;
use newsystem_pos_security::SessionClaims;
use newsystem_pos_shared_types::{
    new_uuid_v7, now_utc_rfc3339, CreateOutcomeGoal, OutcomeAchievement, OutcomeGoal, OutcomeMetric,
};
use serde::{Deserialize, Serialize};
use worker::{D1Database, D1PreparedStatement};

use crate::db::{d1_i64, d1_str, ApiFailure};

use super::{
    business_metrics::OutcomeWindow, encode_growth, financial_goals::stored_date, first, parse_id,
};

const ACTIVE_LIMIT: i64 = 12;
const SELECT_GOAL: &str =
    "SELECT t.id,t.label,t.metric,t.target_value,t.starts_on,t.due_on,t.baseline_start,t.baseline_end,t.archived_at,
            c.measured_through,c.recorded_at,c.evidence_json
     FROM growth_outcome_goals t LEFT JOIN growth_outcome_achievements c
          ON c.goal_id=t.id AND c.merchant_id=t.merchant_id
     WHERE t.merchant_id=?1";

#[derive(Deserialize)]
struct GoalRow {
    id: String,
    label: String,
    metric: OutcomeMetric,
    target_value: i64,
    starts_on: String,
    due_on: String,
    baseline_start: String,
    baseline_end: String,
    archived_at: Option<String>,
    measured_through: Option<String>,
    recorded_at: Option<String>,
    evidence_json: Option<String>,
}

impl TryFrom<GoalRow> for OutcomeGoal {
    type Error = ApiFailure;

    fn try_from(row: GoalRow) -> Result<Self, Self::Error> {
        let achievement = row
            .measured_through
            .zip(row.recorded_at)
            .zip(row.evidence_json)
            .map(|((measured_through, recorded_at), encoded)| {
                let evidence = serde_json::from_str(&encoded)
                    .map_err(|_| ApiFailure::internal("Bukti target tersimpan tidak valid"))?;
                Ok::<_, ApiFailure>(OutcomeAchievement {
                    measured_through,
                    recorded_at,
                    evidence,
                })
            })
            .transpose()?;
        Ok(Self {
            id: row.id,
            label: row.label,
            metric: row.metric,
            target_value: row.target_value,
            starts_on: row.starts_on,
            due_on: row.due_on,
            baseline_start: row.baseline_start,
            baseline_end: row.baseline_end,
            measured_through: None,
            baseline: None,
            progress: None,
            achievement,
            archived_at: row.archived_at,
        })
    }
}

async fn measure(
    db: &D1Database,
    merchant: &str,
    today: NaiveDate,
    goals: &mut [OutcomeGoal],
) -> Result<(), ApiFailure> {
    let mut windows = Vec::with_capacity(goals.len());
    let mut unique = BTreeSet::new();
    for goal in goals.iter() {
        let start = stored_date(&goal.starts_on)?;
        let due = stored_date(&goal.due_on)?;
        let prior_start = stored_date(&goal.baseline_start)?;
        let prior_end = stored_date(&goal.baseline_end)?;
        let comparison_days = u64::try_from((due - start).num_days() + 1)
            .map_err(|_| ApiFailure::internal("Rentang target tersimpan tidak valid"))?;
        let window = |from, through| OutcomeWindow {
            metric: goal.metric,
            from,
            through,
            comparison_days,
        };
        let previous = (prior_end < today).then(|| window(prior_start, prior_end));
        let current = (start <= today).then(|| window(start, due.min(today)));
        unique.extend([previous, current].into_iter().flatten());
        windows.push((previous, current));
    }
    if unique.is_empty() {
        return Ok(());
    }
    let mut statements = Vec::new();
    for scope in &unique {
        scope.prepare(db, merchant, &mut statements)?;
    }
    let mut results = db.batch(statements).await?.into_iter();
    let proof = unique
        .into_iter()
        .map(|scope| Ok((scope, scope.read(&mut results)?)))
        .collect::<Result<BTreeMap<_, _>, ApiFailure>>()?;
    for (goal, (baseline, current)) in goals.iter_mut().zip(windows) {
        goal.baseline = baseline.and_then(|window| proof.get(&window)).cloned();
        goal.progress = current.and_then(|window| proof.get(&window)).cloned();
        goal.measured_through = current.map(|window| window.through.to_string());
    }
    Ok(())
}

pub(super) async fn list(
    db: &D1Database,
    merchant: &str,
    today: NaiveDate,
) -> Result<(Vec<OutcomeGoal>, Vec<OutcomeGoal>), ApiFailure> {
    let results = db.batch(vec![
        db.prepare(format!("{SELECT_GOAL} AND t.archived_at IS NULL ORDER BY t.created_at DESC,t.id DESC LIMIT ?2"))
            .bind(&[d1_str(merchant),d1_i64(ACTIVE_LIMIT)?])?,
        db.prepare(format!("{SELECT_GOAL} AND t.archived_at IS NOT NULL ORDER BY t.archived_at DESC,t.id DESC LIMIT 20"))
            .bind(&[d1_str(merchant)])?,
    ]).await?;
    let load = |index: usize| {
        results[index]
            .results::<GoalRow>()?
            .into_iter()
            .map(OutcomeGoal::try_from)
            .collect::<Result<Vec<_>, ApiFailure>>()
    };
    let mut goals = load(0)?;
    measure(db, merchant, today, &mut goals).await?;
    Ok((goals, load(1)?))
}

pub(super) async fn create(
    db: &D1Database,
    claims: &SessionClaims,
    today: NaiveDate,
    mut request: CreateOutcomeGoal,
) -> Result<(bool, OutcomeGoal), ApiFailure> {
    let period = normalize_outcome_goal(&mut request)?;
    let merchant = &claims.merchant_id;
    let key = parse_id(&request.idempotency_key)?;
    let rows = db.batch(vec![
        db.prepare(
            "INSERT INTO growth_outcome_goals(id,merchant_id,created_by,idempotency_key,label,metric,
                target_value,starts_on,due_on,baseline_start,baseline_end,created_at)
             SELECT ?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12
             WHERE (SELECT COUNT(*) FROM growth_outcome_goals WHERE merchant_id=?2 AND archived_at IS NULL)<?13
             ON CONFLICT(merchant_id,idempotency_key) DO NOTHING"
        ).bind(&[
            d1_str(&new_uuid_v7()),d1_str(merchant),d1_str(&claims.user_id),d1_str(&key),
            d1_str(&request.label),d1_str(request.metric.code()),d1_i64(request.target_value)?,
            d1_str(&request.starts_on),d1_str(&request.due_on),d1_str(&period.baseline_start.to_string()),
            d1_str(&period.baseline_end.to_string()),d1_str(&now_utc_rfc3339()),d1_i64(ACTIVE_LIMIT)?,
        ])?,
        db.prepare(format!("{SELECT_GOAL} AND t.idempotency_key=?2"))
            .bind(&[d1_str(merchant),d1_str(&key)])?,
    ]).await?;
    let row = first::<GoalRow>(&rows[1])?.ok_or_else(|| {
        ApiFailure::conflict(
            "Arsipkan target sebelum menambah lebih dari 12 target laba dan retensi aktif",
        )
    })?;
    if row.label != request.label
        || row.metric != request.metric
        || row.target_value != request.target_value
        || row.starts_on != request.starts_on
        || row.due_on != request.due_on
    {
        return Err(ApiFailure::conflict(
            "Kunci permintaan sudah dipakai untuk target berbeda",
        ));
    }
    let created = rows[0].meta()?.and_then(|meta| meta.changes) == Some(1);
    let mut goal = OutcomeGoal::try_from(row)?;
    if goal.archived_at.is_none() {
        measure(db, merchant, today, std::slice::from_mut(&mut goal)).await?;
    }
    Ok((created, goal))
}

#[derive(Serialize)]
struct EvidenceWrite<'a> {
    id: &'a str,
    measured_value: i64,
    measured_through: &'a str,
    evidence: &'a newsystem_pos_shared_types::OutcomeMeasurement,
}

fn completed_rows(goals: &[OutcomeGoal]) -> Vec<EvidenceWrite<'_>> {
    goals
        .iter()
        .filter(|goal| goal.achievement.is_none() && goal.archived_at.is_none())
        .filter_map(|goal| {
            let evidence = goal.progress.as_ref()?;
            let measured_value = evidence
                .value()
                .filter(|actual| *actual >= goal.target_value)?;
            Some(EvidenceWrite {
                id: &goal.id,
                measured_value,
                measured_through: goal.measured_through.as_deref()?,
                evidence,
            })
        })
        .collect()
}

fn record(
    db: &D1Database,
    merchant: &str,
    rows: &[EvidenceWrite<'_>],
) -> Result<D1PreparedStatement, ApiFailure> {
    Ok(db.prepare(
        "INSERT INTO growth_outcome_achievements(goal_id,merchant_id,measured_value,measured_through,recorded_at,evidence_json)
         SELECT t.id,t.merchant_id,r.value->>'measured_value',r.value->>'measured_through',?3,r.value->'evidence'
         FROM json_each(?2) r JOIN growth_outcome_goals t ON t.id=r.value->>'id' AND t.merchant_id=?1
         WHERE t.archived_at IS NULL AND t.metric=r.value->'evidence'->>'metric'
           AND r.value->>'measured_value'>=t.target_value AND r.value->>'measured_through' BETWEEN t.starts_on AND t.due_on
         ON CONFLICT(goal_id) DO NOTHING"
    ).bind(&[d1_str(merchant),d1_str(&encode_growth(rows)?),d1_str(&now_utc_rfc3339())])?)
}

pub(super) async fn verify(
    db: &D1Database,
    merchant: &str,
    goals: &mut [OutcomeGoal],
) -> Result<(), ApiFailure> {
    let rows = completed_rows(goals);
    if rows.is_empty() {
        return Ok(());
    }
    let ids = rows.iter().map(|row| row.id).collect::<Vec<_>>();
    let batch = db
        .batch(vec![
            record(db, merchant, &rows)?,
            db.prepare(format!(
                "{SELECT_GOAL} AND t.id IN (SELECT value FROM json_each(?2))"
            ))
            .bind(&[d1_str(merchant), d1_str(&encode_growth(&ids)?)])?,
        ])
        .await?;
    let mut achievements = batch[1]
        .results::<GoalRow>()?
        .into_iter()
        .map(OutcomeGoal::try_from)
        .map(|result| result.map(|goal| (goal.id, goal.achievement)))
        .collect::<Result<BTreeMap<_, _>, _>>()?;
    for goal in goals {
        if let Some(achievement) = achievements.remove(&goal.id) {
            goal.achievement = achievement;
        }
    }
    Ok(())
}

pub(super) async fn archive(
    db: &D1Database,
    merchant: &str,
    id: &str,
    today: NaiveDate,
) -> Result<(), ApiFailure> {
    let id = parse_id(id)?;
    let row = db
        .prepare(format!("{SELECT_GOAL} AND t.id=?2"))
        .bind(&[d1_str(merchant), d1_str(&id)])?
        .first::<GoalRow>(None)
        .await?
        .ok_or_else(|| ApiFailure::not_found("Target tidak ditemukan"))?;
    if row.archived_at.is_some() {
        return Ok(());
    }
    let mut goal = OutcomeGoal::try_from(row)?;
    measure(db, merchant, today, std::slice::from_mut(&mut goal)).await?;
    let rows = completed_rows(std::slice::from_ref(&goal));
    let mut statements = Vec::new();
    if !rows.is_empty() {
        statements.push(record(db, merchant, &rows)?);
    }
    statements.push(
        db.prepare(
            "UPDATE growth_outcome_goals SET archived_at=COALESCE(archived_at,?3)
         WHERE merchant_id=?1 AND id=?2",
        )
        .bind(&[d1_str(merchant), d1_str(&id), d1_str(&now_utc_rfc3339())])?,
    );
    db.batch(statements).await?;
    Ok(())
}
