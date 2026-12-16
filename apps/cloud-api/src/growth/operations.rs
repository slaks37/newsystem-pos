mod evidence;

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use newsystem_pos_domain::normalize_operation_goal;
use newsystem_pos_security::SessionClaims;
use newsystem_pos_shared_types::{
    new_uuid_v7, now_utc_rfc3339, CreateOperationGoal, GrowthOperationsWorkspace,
    OperationAchievement, OperationEvidence, OperationGoal, OperationMetric,
};
use serde::{Deserialize, Serialize};
use worker::{D1Database, D1PreparedStatement};

use crate::db::{d1_i64, d1_str, ApiFailure};

use self::evidence::Window;
use super::{encode_growth, financial_goals::stored_date, first, parse_id};

const ACTIVE_LIMIT: i64 = 12;
const GOALS: &str =
    "SELECT id,label,metric,target_value,starts_on,due_on,baseline_start,baseline_end,
    archived_at,achieved_through,achieved_at,achievement_json
    FROM growth_operation_goals WHERE merchant_id=?1";

#[derive(Deserialize)]
struct StoredGoal {
    id: String,
    label: String,
    metric: OperationMetric,
    target_value: i64,
    starts_on: String,
    due_on: String,
    baseline_start: String,
    baseline_end: String,
    archived_at: Option<String>,
    achieved_through: Option<String>,
    achieved_at: Option<String>,
    achievement_json: Option<String>,
}

impl TryFrom<StoredGoal> for OperationGoal {
    type Error = ApiFailure;

    fn try_from(row: StoredGoal) -> Result<Self, Self::Error> {
        let achievement = row
            .achieved_through
            .zip(row.achieved_at)
            .zip(row.achievement_json)
            .map(|((measured_through, recorded_at), proof)| {
                Ok::<_, ApiFailure>(OperationAchievement {
                    measured_through,
                    recorded_at,
                    evidence: serde_json::from_str(&proof)
                        .map_err(|_| ApiFailure::internal("Bukti target operasional rusak"))?,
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
            archived_at: row.archived_at,
            measured_through: None,
            baseline: None,
            progress: None,
            achievement,
        })
    }
}

async fn measure(
    db: &D1Database,
    merchant: &str,
    today: NaiveDate,
    goals: &mut [OperationGoal],
) -> Result<(), ApiFailure> {
    let mut windows = Vec::with_capacity(goals.len());
    let mut unique = BTreeSet::new();
    for goal in goals.iter() {
        let start = stored_date(&goal.starts_on)?;
        let due = stored_date(&goal.due_on)?;
        let previous_start = stored_date(&goal.baseline_start)?;
        let previous_end = stored_date(&goal.baseline_end)?;
        let window = |from, through| Window {
            metric: goal.metric,
            from,
            through,
        };
        let baseline = (previous_end < today).then(|| window(previous_start, previous_end));
        let progress = (start <= today).then(|| window(start, due.min(today)));
        unique.extend([baseline, progress].into_iter().flatten());
        windows.push((baseline, progress));
    }
    if unique.is_empty() {
        return Ok(());
    }
    let queries = unique
        .iter()
        .map(|window| window.prepare(db, merchant))
        .collect::<Result<Vec<_>, _>>()?;
    let results = db.batch(queries).await?;
    let reports = unique
        .into_iter()
        .zip(&results)
        .map(|(window, result)| Ok((window, window.read(result)?)))
        .collect::<Result<BTreeMap<_, _>, ApiFailure>>()?;
    for (goal, (baseline, progress)) in goals.iter_mut().zip(windows) {
        goal.baseline = baseline.and_then(|window| reports.get(&window)).cloned();
        goal.progress = progress.and_then(|window| reports.get(&window)).cloned();
        goal.measured_through = progress.map(|window| window.through.to_string());
    }
    Ok(())
}

#[derive(Serialize)]
struct AchievementWrite<'a> {
    id: &'a str,
    measured_through: &'a str,
    measured_value: i64,
    evidence: &'a OperationEvidence,
}

fn completed(goals: &[OperationGoal]) -> Vec<AchievementWrite<'_>> {
    goals
        .iter()
        .filter(|goal| goal.achievement.is_none() && goal.archived_at.is_none())
        .filter_map(|goal| {
            let evidence = goal.progress.as_ref()?;
            Some(AchievementWrite {
                id: &goal.id,
                measured_through: goal.measured_through.as_deref()?,
                measured_value: evidence
                    .value()
                    .filter(|value| *value >= goal.target_value)?,
                evidence,
            })
        })
        .collect()
}

fn record(
    db: &D1Database,
    merchant: &str,
    rows: &[AchievementWrite<'_>],
) -> Result<D1PreparedStatement, ApiFailure> {
    Ok(db.prepare(
        "UPDATE growth_operation_goals AS g
         SET achieved_through=r.value->>'measured_through', achieved_at=?3, achievement_json=r.value->'evidence'
         FROM json_each(?2) r
         WHERE g.merchant_id=?1 AND g.id=r.value->>'id' AND g.archived_at IS NULL AND g.achievement_json IS NULL
           AND g.metric=r.value->'evidence'->>'metric' AND r.value->>'measured_value'>=g.target_value
           AND r.value->>'measured_through' BETWEEN g.starts_on AND g.due_on"
    ).bind(&[d1_str(merchant), d1_str(&encode_growth(rows)?), d1_str(&now_utc_rfc3339())])?)
}

pub(super) async fn workspace(
    db: &D1Database,
    merchant: &str,
    today: NaiveDate,
    verify: bool,
) -> Result<GrowthOperationsWorkspace, ApiFailure> {
    let results = db
        .batch(vec![
            db.prepare(format!(
                "{GOALS} AND archived_at IS NULL ORDER BY created_at DESC,id DESC LIMIT ?2"
            ))
            .bind(&[d1_str(merchant), d1_i64(ACTIVE_LIMIT)?])?,
            db.prepare(format!(
                "{GOALS} AND archived_at IS NOT NULL ORDER BY archived_at DESC,id DESC LIMIT 20"
            ))
            .bind(&[d1_str(merchant)])?,
        ])
        .await?;
    let load = |index: usize| {
        results[index]
            .results::<StoredGoal>()?
            .into_iter()
            .map(OperationGoal::try_from)
            .collect::<Result<Vec<_>, _>>()
    };
    let mut goals = load(0)?;
    measure(db, merchant, today, &mut goals).await?;
    if verify {
        let writes = completed(&goals);
        if !writes.is_empty() {
            let ids = writes.iter().map(|row| row.id).collect::<Vec<_>>();
            let results = db
                .batch(vec![
                    record(db, merchant, &writes)?,
                    db.prepare(format!(
                        "{GOALS} AND id IN (SELECT value FROM json_each(?2))"
                    ))
                    .bind(&[d1_str(merchant), d1_str(&encode_growth(&ids)?)])?,
                ])
                .await?;
            let mut newly_recorded = results[1]
                .results::<StoredGoal>()?
                .into_iter()
                .map(OperationGoal::try_from)
                .map(|result| result.map(|goal| (goal.id, goal.achievement)))
                .collect::<Result<BTreeMap<_, _>, _>>()?;
            for goal in &mut goals {
                if let Some(achievement) = newly_recorded.remove(&goal.id) {
                    goal.achievement = achievement;
                }
            }
        }
    }
    Ok(GrowthOperationsWorkspace {
        today: today.to_string(),
        goals,
        archived_goals: load(1)?,
    })
}

pub(super) async fn create(
    db: &D1Database,
    claims: &SessionClaims,
    today: NaiveDate,
    mut request: CreateOperationGoal,
) -> Result<(bool, OperationGoal), ApiFailure> {
    let period = normalize_operation_goal(&mut request)?;
    let key = parse_id(&request.idempotency_key)?;
    let merchant = &claims.merchant_id;
    let results = db.batch(vec![
        db.prepare(
            "INSERT INTO growth_operation_goals(id,merchant_id,created_by,idempotency_key,label,metric,
                target_value,starts_on,due_on,baseline_start,baseline_end,created_at)
             SELECT ?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12
             WHERE (SELECT COUNT(*) FROM growth_operation_goals WHERE merchant_id=?2 AND archived_at IS NULL)<?13
             ON CONFLICT(merchant_id,idempotency_key) DO NOTHING"
        ).bind(&[
            d1_str(&new_uuid_v7()),d1_str(merchant),d1_str(&claims.user_id),d1_str(&key),
            d1_str(&request.label),d1_str(request.metric.code()),d1_i64(request.target_value)?,
            d1_str(&request.starts_on),d1_str(&request.due_on),d1_str(&period.baseline_start.to_string()),
            d1_str(&period.baseline_end.to_string()),d1_str(&now_utc_rfc3339()),d1_i64(ACTIVE_LIMIT)?,
        ])?,
        db.prepare(format!("{GOALS} AND idempotency_key=?2")).bind(&[d1_str(merchant),d1_str(&key)])?,
    ]).await?;
    let row = first::<StoredGoal>(&results[1])?.ok_or_else(|| {
        ApiFailure::conflict(
            "Arsipkan target sebelum menambah lebih dari 12 target operasional aktif",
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
    let created = results[0].meta()?.and_then(|meta| meta.changes) == Some(1);
    let mut goal = OperationGoal::try_from(row)?;
    if goal.archived_at.is_none() {
        measure(db, merchant, today, std::slice::from_mut(&mut goal)).await?;
    }
    Ok((created, goal))
}

pub(super) async fn archive(
    db: &D1Database,
    merchant: &str,
    id: &str,
    today: NaiveDate,
) -> Result<(), ApiFailure> {
    let id = parse_id(id)?;
    let row = db
        .prepare(format!("{GOALS} AND id=?2"))
        .bind(&[d1_str(merchant), d1_str(&id)])?
        .first::<StoredGoal>(None)
        .await?
        .ok_or_else(|| ApiFailure::not_found("Target tidak ditemukan"))?;
    if row.archived_at.is_some() {
        return Ok(());
    }
    let mut goal = OperationGoal::try_from(row)?;
    measure(db, merchant, today, std::slice::from_mut(&mut goal)).await?;
    let writes = completed(std::slice::from_ref(&goal));
    let mut batch = Vec::with_capacity(2);
    if !writes.is_empty() {
        batch.push(record(db, merchant, &writes)?);
    }
    batch.push(db.prepare(
        "UPDATE growth_operation_goals SET archived_at=?3 WHERE merchant_id=?1 AND id=?2 AND archived_at IS NULL",
    ).bind(&[d1_str(merchant),d1_str(&id),d1_str(&now_utc_rfc3339())])?);
    db.batch(batch).await?;
    Ok(())
}
