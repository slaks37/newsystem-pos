use newsystem_pos_domain::{evaluate_score, validate_score_rules};
use newsystem_pos_platform_intelligence::{PlatformRole, PlatformSessionClaims};
use newsystem_pos_shared_types::{
    now_utc_rfc3339, PublishedScoreMethod, SaveScoreRules, ScoreEvidence, ScoreRuleVersion,
    ScoreRules,
};
use serde::Deserialize;
use worker::{D1Database, Method, Request, Response};

use crate::{
    db::{d1_i64, d1_str, ApiFailure},
    json_response,
};

const PATH: &str = "/api/v1/platform/growth-score/rules";
const COLUMNS: &str =
    "version,revision,status,rules_json,change_note,created_by,edited_by,submitted_by,reviewed_by,published_at";

#[derive(Deserialize)]
struct RuleRow {
    version: i64,
    revision: i64,
    status: String,
    rules_json: String,
    change_note: String,
    created_by: Option<String>,
    edited_by: Option<String>,
    submitted_by: Option<String>,
    reviewed_by: Option<String>,
    published_at: Option<String>,
}

impl TryFrom<RuleRow> for ScoreRuleVersion {
    type Error = ApiFailure;

    fn try_from(row: RuleRow) -> Result<Self, Self::Error> {
        let rules: ScoreRules = serde_json::from_str(&row.rules_json)
            .map_err(|_| ApiFailure::internal("Konfigurasi skor tidak dapat dibaca"))?;
        validate_score_rules(&rules)
            .map_err(|_| ApiFailure::internal("Konfigurasi skor tersimpan tidak valid"))?;
        Ok(Self {
            version: row.version,
            revision: row.revision,
            status: row.status,
            rules,
            change_note: row.change_note,
            created_by: row.created_by,
            reviewed_by: row.reviewed_by,
            published_at: row.published_at,
        })
    }
}

pub async fn active(db: &D1Database) -> Result<ScoreRuleVersion, ApiFailure> {
    db.prepare(format!(
        "SELECT {COLUMNS} FROM growth_score_rule_versions WHERE status='published'
         AND version=(SELECT version FROM active_growth_score_rule WHERE singleton=1)"
    ))
    .first::<RuleRow>(None)
    .await?
    .ok_or_else(|| ApiFailure::internal("Metode Growth Score belum tersedia"))?
    .try_into()
}

pub async fn public_method(db: &D1Database) -> Result<PublishedScoreMethod, ApiFailure> {
    let live = active(db).await?;
    Ok(PublishedScoreMethod {
        version: live.version,
        published_at: live.published_at,
        rules: live.rules,
    })
}

async fn by_version(db: &D1Database, version: i64) -> Result<RuleRow, ApiFailure> {
    db.prepare(format!(
        "SELECT {COLUMNS} FROM growth_score_rule_versions WHERE version=?1"
    ))
    .bind(&[d1_i64(version)?])?
    .first::<RuleRow>(None)
    .await?
    .ok_or_else(|| ApiFailure::not_found("Versi aturan skor tidak ditemukan"))
}

fn version(raw: &str) -> Result<i64, ApiFailure> {
    raw.parse::<i64>()
        .ok()
        .filter(|num| *num > 0)
        .ok_or_else(|| ApiFailure::bad_request("Versi aturan tidak valid"))
}

fn note(value: &str) -> Result<&str, ApiFailure> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > 300 || value.chars().any(char::is_control) {
        return Err(ApiFailure::bad_request(
            "Alasan perubahan wajib diisi, maksimal 300 karakter",
        ));
    }
    Ok(value)
}

async fn save(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    input: SaveScoreRules,
    edit_version: Option<i64>,
) -> Result<ScoreRuleVersion, ApiFailure> {
    validate_score_rules(&input.rules)?;
    let change_note = note(&input.change_note)?;
    let json = serde_json::to_string(&input.rules)
        .map_err(|_| ApiFailure::bad_request("Aturan skor tidak valid"))?;
    let at = now_utc_rfc3339();
    let author = &actor.platform_user_id;
    if let Some(version) = edit_version {
        let revision = input
            .revision
            .filter(|r| *r > 0)
            .ok_or_else(|| ApiFailure::bad_request("Revisi draf wajib diisi"))?;
        let edited = db
            .prepare(
                "UPDATE growth_score_rule_versions SET rules_json=?3, change_note=?4, edited_by=?5,
                 changed_by=?5, changed_at=?6, revision=revision+1
             WHERE version=?1 AND revision=?2 AND status='draft' RETURNING version",
            )
            .bind(&[
                d1_i64(version)?,
                d1_i64(revision)?,
                d1_str(&json),
                d1_str(change_note),
                d1_str(author),
                d1_str(&at),
            ])?
            .first::<i64>(Some("version"))
            .await?;
        if edited.is_none() {
            return Err(ApiFailure::conflict(
                "Versi atau status draf telah berubah. Muat ulang sebelum menyunting.",
            ));
        }
        return by_version(db, version).await?.try_into();
    }
    let request_id = input
        .request_id
        .as_deref()
        .and_then(|raw| uuid::Uuid::parse_str(raw).ok())
        .filter(|id| !id.is_nil())
        .map(|id| id.to_string())
        .ok_or_else(|| ApiFailure::bad_request("Kunci permintaan aturan tidak valid"))?;
    db.prepare(
        "INSERT INTO growth_score_rule_versions (status,rules_json,change_note,request_id,
            created_by,edited_by,changed_by,changed_at)
         VALUES ('draft',?1,?2,?3,?4,?4,?4,?5)
         ON CONFLICT(request_id) DO NOTHING",
    )
    .bind(&[
        d1_str(&json),
        d1_str(change_note),
        d1_str(&request_id),
        d1_str(author),
        d1_str(&at),
    ])?
    .run()
    .await?;
    let created = db
        .prepare(format!(
            "SELECT {COLUMNS} FROM growth_score_rule_versions WHERE request_id=?1"
        ))
        .bind(&[d1_str(&request_id)])?
        .first::<RuleRow>(None)
        .await?
        .ok_or_else(|| ApiFailure::conflict("Draf aturan belum tersedia"))?;
    if created.created_by.as_deref() != Some(author)
        || created.change_note != change_note
        || created.rules_json != json
    {
        return Err(ApiFailure::conflict(
            "Kunci permintaan telah dipakai untuk aturan lain",
        ));
    }
    created.try_into()
}

#[derive(Deserialize)]
struct RuleTransition {
    revision: i64,
    change_note: String,
}

async fn change(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    version: i64,
    action: &str,
    payload: RuleTransition,
) -> Result<ScoreRuleVersion, ApiFailure> {
    let row = by_version(db, version).await?;
    let actor_id = actor.platform_user_id.as_str();
    let (before, after) = match action {
        "submit" => ("draft", "in_review"),
        "return" => ("in_review", "draft"),
        "approve" => ("in_review", "approved"),
        "publish" if actor.role == PlatformRole::PlatformOwner => ("approved", "published"),
        "publish" => {
            return Err(ApiFailure::forbidden(
                "Penerbitan metode memerlukan pemilik platform",
            ))
        }
        _ => return Err(ApiFailure::not_found("Tindakan aturan skor tidak tersedia")),
    };
    if row.revision != payload.revision || row.status != before {
        return Err(ApiFailure::conflict(
            "Aturan telah berubah. Muat ulang sebelum melanjutkan.",
        ));
    }
    if matches!(action, "approve" | "return")
        && [
            row.created_by.as_deref(),
            row.edited_by.as_deref(),
            row.submitted_by.as_deref(),
        ]
        .contains(&Some(actor_id))
    {
        return Err(ApiFailure::forbidden(
            "Peninjauan memerlukan akun admin yang berbeda dari penyusun dan pengaju.",
        ));
    }
    let change_note = note(&payload.change_note)?;
    let applied = db.prepare(
        "UPDATE growth_score_rule_versions SET status=?4,revision=revision+1,change_note=?5,
            submitted_by=CASE WHEN ?4='in_review' THEN ?6 WHEN ?4='draft' THEN NULL ELSE submitted_by END,
            reviewed_by=CASE WHEN ?4='approved' THEN ?6 WHEN ?4='draft' THEN NULL ELSE reviewed_by END,
            changed_by=?6,changed_at=?7,published_at=CASE WHEN ?4='published' THEN ?7 ELSE NULL END
         WHERE version=?1 AND revision=?2 AND status=?3 RETURNING version"
    ).bind(&[d1_i64(version)?,d1_i64(payload.revision)?,d1_str(before),d1_str(after),
        d1_str(change_note),d1_str(actor_id),d1_str(&now_utc_rfc3339())])?
        .first::<i64>(Some("version")).await?;
    if applied.is_none() {
        return Err(ApiFailure::conflict(
            "Aturan telah berubah. Muat ulang sebelum melanjutkan.",
        ));
    }
    by_version(db, version).await?.try_into()
}

async fn preview(db: &D1Database, proposed: ScoreRules) -> Result<serde_json::Value, ApiFailure> {
    let active = active(db).await?;
    let sample = ScoreEvidence {
        net_sales_idr: Some(150_000_000),
        baseline_sales_idr: Some(120_000_000),
        cost_idr: Some(90_000_000),
        expenses_idr: Some(25_000_000),
        sales_count: 240,
        sales_days: 22,
        baseline_count: 200,
        baseline_days: 21,
        costed_sales: 240,
        posted_expenses: 7,
        stocktake_lines: 40,
        matching_stocktake_lines: 35,
        recorded_sales: 245,
        reconciled_sales: 243,
        customer_sales: 190,
        identified_customers: 60,
        repeat_customers: 30,
        academy_quizzes: 3,
        academy_passes: 2,
        ..Default::default()
    };
    let incomplete = ScoreEvidence {
        expenses_idr: None,
        posted_expenses: 0,
        ..sample.clone()
    };
    let now = now_utc_rfc3339();
    Ok(serde_json::json!({
        "source":"synthetic",
        "scenarios":[
            {"name":"Catatan lengkap", "active":evaluate_score(active.version,now.clone(),&active.rules,sample.clone())?,
             "proposed":evaluate_score(0,now.clone(),&proposed,sample)?},
            {"name":"Biaya belum tercatat", "active":evaluate_score(active.version,now.clone(),&active.rules,incomplete.clone())?,
             "proposed":evaluate_score(0,now,&proposed,incomplete)?},
        ]
    }))
}

async fn body<T: serde::de::DeserializeOwned>(request: &mut Request) -> Result<T, ApiFailure> {
    request
        .json()
        .await
        .map_err(|_| ApiFailure::bad_request("Isian aturan skor tidak valid"))
}

pub fn is_route(path: &str) -> bool {
    path == PATH
        || path
            .strip_prefix(PATH)
            .is_some_and(|tail| tail.starts_with('/'))
}

pub fn can_manage(role: PlatformRole) -> bool {
    matches!(
        role,
        PlatformRole::PlatformOwner | PlatformRole::PlatformAdmin
    )
}

pub async fn handle(
    req: &mut Request,
    db: &D1Database,
    actor: &PlatformSessionClaims,
    path: &str,
    method: &Method,
) -> Result<Response, ApiFailure> {
    if !can_manage(actor.role) {
        return Err(ApiFailure::forbidden(
            "Peran ini tidak dapat mengelola metode Growth Score",
        ));
    }
    match (method, path) {
        (Method::Get, PATH) => {
            let versions = db.prepare(format!("SELECT {COLUMNS} FROM growth_score_rule_versions ORDER BY version DESC LIMIT 40"))
                .all().await?.results::<RuleRow>()?.into_iter()
                .map(ScoreRuleVersion::try_from).collect::<Result<Vec<_>,_>>()?;
            Ok(json_response(
                200,
                &serde_json::json!({"active_version":active(db).await?.version,"versions":versions}),
            )?)
        }
        (Method::Post, PATH) => Ok(json_response(
            201,
            &save(db, actor, body(req).await?, None).await?,
        )?),
        (Method::Post, "/api/v1/platform/growth-score/rules/preview") => {
            Ok(json_response(200, &preview(db, body(req).await?).await?)?)
        }
        (Method::Put, path) => {
            let code = version(
                path.strip_prefix(PATH)
                    .unwrap_or_default()
                    .trim_start_matches('/'),
            )?;
            Ok(json_response(
                200,
                &save(db, actor, body(req).await?, Some(code)).await?,
            )?)
        }
        (Method::Post, path) => {
            let (code, action) = path
                .strip_prefix(PATH)
                .unwrap_or_default()
                .trim_start_matches('/')
                .split_once('/')
                .ok_or_else(|| ApiFailure::not_found("Tindakan aturan skor tidak tersedia"))?;
            Ok(json_response(
                200,
                &change(db, actor, version(code)?, action, body(req).await?).await?,
            )?)
        }
        _ => Err(ApiFailure::not_found("Endpoint aturan skor tidak tersedia")),
    }
}
