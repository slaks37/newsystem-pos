use newsystem_pos_platform_intelligence::{PlatformRole, PlatformSessionClaims};
use newsystem_pos_shared_types::{
    new_uuid_v7, now_utc_rfc3339, PartnershipApplication, PartnershipScope, PartnershipStatus,
    PartnershipWorkspace, ScoreReport,
};
use serde::{Deserialize, Serialize};
use worker::{D1Database, Env, Method, Request, Response};

use crate::{
    db::{d1_i64, d1_opt_str, d1_str, ApiFailure},
    json_response,
};

use super::{
    body, changed, cursor, id, intake_enabled, not_found, text, workspace, CONSENT_POLICY, FIELDS,
    FROM,
};

const CASES: &str = "/api/v1/platform/partnership/applications";
const REVIEWERS: &str = "/api/v1/platform/partnership/reviewers";
const ELIGIBLE_REVIEWERS: &str =
    "role IN ('finance_admin','platform_admin') AND active=1 AND mfa_enrolled=1";

pub fn is_route(path: &str) -> bool {
    path == REVIEWERS
        || path == CASES
        || path
            .strip_prefix(CASES)
            .is_some_and(|tail| tail.starts_with('/'))
}

fn coordinator(actor: &PlatformSessionClaims) -> bool {
    actor.role == PlatformRole::PlatformOwner
}

async fn case(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    key: &str,
) -> Result<PartnershipApplication, ApiFailure> {
    db.prepare(format!(
        "SELECT {FIELDS} {FROM} WHERE a.id=?1 AND a.status<>'draft'
         AND (?3=1 OR (a.reviewer_id=?2 AND a.status<>'withdrawn'))"
    ))
    .bind(&[
        d1_str(key),
        d1_str(&actor.platform_user_id),
        d1_i64(i64::from(coordinator(actor)))?,
    ])?
    .first::<PartnershipApplication>(None)
    .await?
    .ok_or_else(not_found)
}

async fn list(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    req: &Request,
    env: &Env,
) -> Result<PartnershipWorkspace, ApiFailure> {
    let (at, key) = cursor(req)?;
    let mut rows=db.prepare(format!(
        "SELECT {FIELDS} {FROM} WHERE a.status<>'draft'
         AND (?2=1 OR (a.reviewer_id=?1 AND a.status<>'withdrawn')) AND (?3 IS NULL OR (a.updated_at,a.id)<(?3,?4))
         ORDER BY a.updated_at DESC,a.id DESC LIMIT 31"
    )).bind(&[d1_str(&actor.platform_user_id),d1_i64(i64::from(coordinator(actor)))?,
        d1_opt_str(at.as_deref()),d1_opt_str(key.as_deref())])?.all().await?.results::<PartnershipApplication>()?;
    Ok(workspace(&mut rows, intake_enabled(env)))
}

#[derive(Deserialize, Serialize)]
struct Reviewer {
    id: String,
    name: String,
}

#[derive(Deserialize)]
struct Assignment {
    revision: i64,
    reviewer_id: String,
}

async fn assign(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    key: &str,
    assignment: Assignment,
) -> Result<PartnershipApplication, ApiFailure> {
    if !coordinator(actor) {
        return Err(ApiFailure::forbidden(
            "Penugasan memerlukan pemilik platform",
        ));
    }
    let reviewer = id(&assignment.reviewer_id)?;
    let current = case(db, actor, key).await?;
    if current.revision != assignment.revision
        || !current.status.open()
        || current.status == PartnershipStatus::Recommended
    {
        return Err(changed());
    }
    if current.reviewer_id.as_deref() == Some(reviewer) {
        return Ok(current);
    }
    let next=db.prepare(format!(
        "UPDATE partnership_applications SET reviewer_id=?3, revision=revision+1,
            actor_domain='platform',actor_id=?4,updated_at=?5,internal_note=NULL,
            public_message='Peninjau kemitraan ditugaskan.'
         WHERE id=?1 AND revision=?2 AND EXISTS(SELECT 1 FROM platform_users WHERE id=?3 AND {ELIGIBLE_REVIEWERS})
         RETURNING id"
    )).bind(&[d1_str(key),d1_i64(assignment.revision)?,d1_str(reviewer),d1_str(&actor.platform_user_id),
        d1_str(&now_utc_rfc3339())])?.first::<String>(Some("id")).await?;
    if next.is_none() {
        return Err(ApiFailure::conflict(
            "Pengajuan berubah atau peninjau tidak memenuhi izin penugasan",
        ));
    }
    case(db, actor, key).await
}

#[derive(Deserialize)]
struct ReviewAction {
    revision: i64,
    action: String,
    public_message: String,
    #[serde(default)]
    internal_note: Option<String>,
}

fn transition(
    current: PartnershipStatus,
    action: &str,
    lead: bool,
) -> Result<PartnershipStatus, ApiFailure> {
    use PartnershipStatus::*;
    match (action, current) {
        ("screen", Submitted) => Ok(Screening),
        ("needs_info", Screening | Interview | DueDiligence) => Ok(NeedsInfo),
        ("interview", Screening) => Ok(Interview),
        ("due_diligence", Screening | Interview) => Ok(DueDiligence),
        ("recommend", DueDiligence) => Ok(Recommended),
        ("decline", Screening | Interview | DueDiligence | Recommended) => Ok(Declined),
        ("close", Recommended) if lead => Ok(Closed),
        ("close", _) if !lead => Err(ApiFailure::forbidden(
            "Penutupan rekomendasi memerlukan pemilik platform",
        )),
        _ => Err(ApiFailure::conflict(
            "Perubahan status ini tidak berlaku pada tahap pengajuan saat ini",
        )),
    }
}

async fn decide(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    key: &str,
    input: ReviewAction,
) -> Result<PartnershipApplication, ApiFailure> {
    let existing = case(db, actor, key).await?;
    if existing.revision != input.revision {
        return Err(changed());
    }
    let lead = coordinator(actor);
    if !(input.action == "close" && lead)
        && existing.reviewer_id.as_deref() != Some(&actor.platform_user_id)
    {
        return Err(ApiFailure::forbidden(
            "Pengajuan hanya dapat ditelaah oleh peninjau yang ditugaskan",
        ));
    }
    let status = transition(existing.status, &input.action, lead)?;
    let message = text(&input.public_message, 300)?;
    let internal = input
        .internal_note
        .as_deref()
        .filter(|note| !note.trim().is_empty())
        .map(|note| text(note, 700))
        .transpose()?;
    let updated=db.prepare(
        "UPDATE partnership_applications SET status=?3,revision=revision+1,actor_domain='platform',
             actor_id=?4, public_message=?5, internal_note=?6, updated_at=?7
         WHERE id=?1 AND revision=?2 AND (?8=1 OR reviewer_id=?4) RETURNING id"
    ).bind(&[d1_str(key),d1_i64(input.revision)?,d1_str(status.code()),d1_str(&actor.platform_user_id),
        d1_str(message),d1_opt_str(internal),d1_str(&now_utc_rfc3339()),d1_i64(i64::from(lead && input.action=="close"))?])?
        .first::<String>(Some("id")).await?;
    if updated.is_none() {
        return Err(changed());
    }
    case(db, actor, key).await
}

#[derive(Deserialize, Serialize)]
struct ReviewEvent {
    status: PartnershipStatus,
    actor_domain: String,
    public_message: Option<String>,
    internal_note: Option<String>,
    created_at: String,
}

#[derive(Deserialize)]
struct EvidenceAccess {
    scope: PartnershipScope,
}

#[derive(Deserialize)]
struct EvidenceRow {
    report_json: String,
}

async fn evidence(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    key: &str,
    input: EvidenceAccess,
) -> Result<serde_json::Value, ApiFailure> {
    let current = case(db, actor, key).await?;
    if !current.status.open() || current.reviewer_id.as_deref() != Some(&actor.platform_user_id) {
        return Err(ApiFailure::forbidden(
            "Akses ringkasan memerlukan penugasan aktif pada kasus ini",
        ));
    }
    let audit_id = new_uuid_v7();
    let now = now_utc_rfc3339();
    let access=db.batch(vec![
        db.prepare(
            "INSERT INTO partnership_evidence_access(id,application_id,consent_id,reviewer_id,scope,accessed_at)
             SELECT ?1,a.id,g.id,a.reviewer_id,?4,?5 FROM partnership_applications a
             JOIN partnership_consents g ON g.application_id=a.id AND g.merchant_id=a.merchant_id
             JOIN platform_users u ON u.id=a.reviewer_id AND u.active=1 AND u.mfa_enrolled=1
               AND u.role IN ('finance_admin','platform_admin')
             WHERE a.id=?2 AND a.reviewer_id=?3 AND g.recipient_id=?3 AND g.policy_version=?6
               AND a.status NOT IN ('draft','withdrawn','closed','declined')
               AND g.revoked_at IS NULL AND g.expires_at>?5 AND g.granted_at<=?5
               AND EXISTS(SELECT 1 FROM json_each(g.scopes_json) WHERE value=?4)
             ORDER BY g.granted_at DESC,g.id DESC LIMIT 1"
        ).bind(&[d1_str(&audit_id),d1_str(key),d1_str(&actor.platform_user_id),d1_str(input.scope.code()),
            d1_str(&now),d1_str(CONSENT_POLICY)])?,
        db.prepare(
            "SELECT s.report_json FROM partnership_evidence_access access
             JOIN partnership_applications a ON a.id=access.application_id
             JOIN growth_score_snapshots s ON s.merchant_id=a.merchant_id
             WHERE access.id=?1 AND access.reviewer_id=?2
             ORDER BY s.sequence DESC LIMIT 1"
        ).bind(&[d1_str(&audit_id),d1_str(&actor.platform_user_id)])?,
    ]).await?;
    if access[0].meta()?.and_then(|meta| meta.changes) != Some(1) {
        return Err(ApiFailure::forbidden(
            "Pemilik belum memberikan persetujuan aktif untuk kategori data ini",
        ));
    }
    let report = access[1].results::<EvidenceRow>()?.into_iter().next();
    let Some(report) = report else {
        return Ok(
            serde_json::json!({"scope":input.scope,"summary":null,"message":"Pemilik belum menyimpan snapshot Growth Score."}),
        );
    };
    let report: ScoreReport = serde_json::from_str(&report.report_json)
        .map_err(|_| ApiFailure::internal("Ringkasan usaha tidak tersedia"))?;
    let summary = match input.scope {
        PartnershipScope::GrowthSummary => serde_json::json!({
            "rule_version":report.rule_version,"score":report.score,"coverage_pct":report.coverage_pct,
            "period_start":report.evidence.period_start,"period_end":report.evidence.period_end,
        }),
        PartnershipScope::FinancialSummary => serde_json::json!({
            "period_start":report.evidence.period_start,"period_end":report.evidence.period_end,
            "net_sales_idr":report.evidence.net_sales_idr,"hpp_idr":report.evidence.cost_idr,
            "operating_expenses_idr":report.evidence.expenses_idr,"confirmed_sales":report.evidence.sales_count,
            "sales_with_hpp":report.evidence.costed_sales,
        }),
    };
    Ok(serde_json::json!({"scope":input.scope,"summary":summary,"assessed_at":report.assessed_at}))
}

pub fn can_review(role: PlatformRole) -> bool {
    matches!(
        role,
        PlatformRole::PlatformOwner | PlatformRole::PlatformAdmin | PlatformRole::FinanceAdmin
    )
}

pub async fn handle(
    req: &mut Request,
    db: &D1Database,
    env: &Env,
    actor: &PlatformSessionClaims,
    path: &str,
    method: &Method,
) -> Result<Response, ApiFailure> {
    if !can_review(actor.role) {
        return Err(ApiFailure::forbidden(
            "Peran ini tidak memiliki akses kemitraan",
        ));
    }
    if path == REVIEWERS && method == &Method::Get {
        if !coordinator(actor) {
            return Err(ApiFailure::forbidden(
                "Daftar peninjau hanya tersedia untuk koordinator",
            ));
        }
        let users=db.prepare(format!("SELECT id,name FROM platform_users WHERE {ELIGIBLE_REVIEWERS} ORDER BY name LIMIT 200"))
            .all().await?.results::<Reviewer>()?;
        return Ok(json_response(200, &serde_json::json!({"reviewers":users}))?);
    }
    if path == CASES && method == &Method::Get {
        return Ok(json_response(200, &list(db, actor, req, env).await?)?);
    }
    let route = path
        .strip_prefix(CASES)
        .unwrap_or_default()
        .trim_start_matches('/');
    let (key, action) = route.split_once('/').unwrap_or((route, ""));
    id(key)?;
    match (method, action) {
        (Method::Get, "") => {
            let application = case(db, actor, key).await?;
            let timeline=db.prepare(
                "SELECT status,actor_domain,public_message,internal_note,created_at FROM partnership_events
                 WHERE application_id=?1 ORDER BY revision DESC LIMIT 50"
            ).bind(&[d1_str(key)])?.all().await?.results::<ReviewEvent>()?;
            Ok(json_response(
                200,
                &serde_json::json!({"application":application,"timeline":timeline}),
            )?)
        }
        (Method::Post, "assign") => Ok(json_response(
            200,
            &assign(db, actor, key, body(req).await?).await?,
        )?),
        (Method::Post, "review") => Ok(json_response(
            200,
            &decide(db, actor, key, body(req).await?).await?,
        )?),
        (Method::Post, "evidence") => Ok(json_response(
            200,
            &evidence(db, actor, key, body(req).await?).await?,
        )?),
        _ => Err(not_found()),
    }
}
