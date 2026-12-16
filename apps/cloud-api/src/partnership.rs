pub mod review;

use chrono::{DateTime, Days, Utc};
use newsystem_pos_security::SessionClaims;
use newsystem_pos_shared_types::{
    now_utc_rfc3339, GrantPartnershipConsent, PartnershipApplication, PartnershipConsent,
    PartnershipDetail, PartnershipStatus, PartnershipTimelineItem, PartnershipWorkspace, Role,
    SavePartnershipApplication,
};
use serde::{de::DeserializeOwned, Deserialize};
use std::collections::HashSet;
use uuid::Uuid;
use worker::{D1Database, Env, Method, Request, Response};

use crate::{
    db::{d1_i64, d1_opt_str, d1_str, ApiFailure},
    json_response,
};

pub const CONSENT_POLICY: &str = "partnership-evaluation-v1";
const BASE: &str = "/api/v1/partnership/applications";
const FIELDS: &str = "a.id,a.merchant_name,a.title,a.goals,a.aim,a.status,a.revision,a.reviewer_id,
     u.name AS reviewer_name,a.public_message,a.created_at,a.updated_at";
const FROM: &str =
    "FROM partnership_applications a LEFT JOIN platform_users u ON u.id=a.reviewer_id";
const PAGE_SIZE: usize = 30;

pub fn intake_enabled(env: &Env) -> bool {
    env.var("PARTNERSHIP_INTAKE_ENABLED")
        .is_ok_and(|value| value.to_string() == "true")
}

pub fn is_route(path: &str) -> bool {
    path == BASE
        || path
            .strip_prefix(BASE)
            .is_some_and(|part| part.starts_with('/'))
}

fn id(value: &str) -> Result<&str, ApiFailure> {
    if Uuid::parse_str(value).is_ok_and(|id| !id.is_nil() && id.hyphenated().to_string() == value) {
        Ok(value)
    } else {
        Err(ApiFailure::bad_request("ID pengajuan tidak valid"))
    }
}

fn text(value: &str, max: usize) -> Result<&str, ApiFailure> {
    let value = value.trim();
    if value.is_empty()
        || value.chars().count() > max
        || value
            .chars()
            .any(|ch| ch.is_control() && !matches!(ch, '\n' | '\t'))
    {
        return Err(ApiFailure::bad_request(format!(
            "Isian wajib diisi hingga {max} karakter"
        )));
    }
    Ok(value)
}

fn not_found() -> ApiFailure {
    ApiFailure::not_found("Pengajuan kemitraan tidak ditemukan")
}

fn changed() -> ApiFailure {
    ApiFailure::conflict("Pengajuan telah berubah. Muat ulang sebelum melanjutkan.")
}

fn cursor(request: &Request) -> Result<(Option<String>, Option<String>), ApiFailure> {
    let url = request.url()?;
    let offset = url
        .query_pairs()
        .find(|(key, _)| key == "before")
        .map(|(_, value)| value.into_owned());
    let Some(offset) = offset else {
        return Ok((None, None));
    };
    let (at, key) = offset
        .split_once('|')
        .filter(|(at, _)| at.len() <= 35 && DateTime::parse_from_rfc3339(at).is_ok())
        .ok_or_else(|| ApiFailure::bad_request("Kursor pengajuan tidak valid"))?;
    Ok((Some(at.into()), Some(id(key)?.into())))
}

fn workspace(
    applications: &mut Vec<PartnershipApplication>,
    enabled: bool,
) -> PartnershipWorkspace {
    let next_before = if applications.len() > PAGE_SIZE {
        applications.pop();
        applications
            .last()
            .map(|row| format!("{}|{}", row.updated_at, row.id))
    } else {
        None
    };
    PartnershipWorkspace {
        intake_enabled: enabled,
        consent_policy_version: CONSENT_POLICY.into(),
        applications: std::mem::take(applications),
        next_before,
    }
}

async fn list_merchant(
    db: &D1Database,
    merchant: &str,
    request: &Request,
    enabled: bool,
) -> Result<PartnershipWorkspace, ApiFailure> {
    let (at, key) = cursor(request)?;
    let mut cases=db.prepare(format!(
        "SELECT {FIELDS} {FROM} WHERE a.merchant_id=?1 AND (?2 IS NULL OR (a.updated_at,a.id)<(?2,?3))
         ORDER BY a.updated_at DESC,a.id DESC LIMIT 31"
    )).bind(&[d1_str(merchant),d1_opt_str(at.as_deref()),d1_opt_str(key.as_deref())])?
        .all().await?.results::<PartnershipApplication>()?;
    Ok(workspace(&mut cases, enabled))
}

async fn merchant_case(
    db: &D1Database,
    merchant: &str,
    key: &str,
) -> Result<PartnershipApplication, ApiFailure> {
    db.prepare(format!(
        "SELECT {FIELDS} {FROM} WHERE a.id=?1 AND a.merchant_id=?2"
    ))
    .bind(&[d1_str(key), d1_str(merchant)])?
    .first::<PartnershipApplication>(None)
    .await?
    .ok_or_else(not_found)
}

#[derive(Deserialize)]
struct ConsentRow {
    id: String,
    recipient_id: String,
    recipient_name: String,
    scopes_json: String,
    policy_version: String,
    granted_at: String,
    expires_at: String,
    revoked_at: Option<String>,
    active: i64,
}

impl TryFrom<ConsentRow> for PartnershipConsent {
    type Error = ApiFailure;
    fn try_from(row: ConsentRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: row.id,
            recipient_id: row.recipient_id,
            recipient_name: row.recipient_name,
            scopes: serde_json::from_str(&row.scopes_json)
                .map_err(|_| ApiFailure::internal("Riwayat izin tidak valid"))?,
            policy_version: row.policy_version,
            granted_at: row.granted_at,
            expires_at: row.expires_at,
            revoked_at: row.revoked_at,
            active: row.active == 1,
        })
    }
}

async fn merchant_detail(
    db: &D1Database,
    merchant: &str,
    key: &str,
) -> Result<PartnershipDetail, ApiFailure> {
    let application = merchant_case(db, merchant, key).await?;
    let args = [d1_str(key), d1_str(merchant), d1_str(&now_utc_rfc3339())];
    let events = db
        .prepare(
            "SELECT e.status,e.created_at AS at,e.public_message FROM partnership_events e
         JOIN partnership_applications a ON a.id=e.application_id
         WHERE e.application_id=?1 AND a.merchant_id=?2 ORDER BY e.revision DESC LIMIT 40",
        )
        .bind(&args[..2])?
        .all()
        .await?
        .results::<PartnershipTimelineItem>()?;
    let grants=db.prepare(
        "SELECT g.id,g.recipient_id,u.name AS recipient_name,g.scopes_json,g.policy_version,g.granted_at,
         g.expires_at,g.revoked_at,
         (g.revoked_at IS NULL AND g.expires_at>?3 AND g.recipient_id=a.reviewer_id AND u.active=1) AS active
         FROM partnership_consents g JOIN platform_users u ON u.id=g.recipient_id
         JOIN partnership_applications a ON a.id=g.application_id
         WHERE g.application_id=?1 AND g.merchant_id=?2 ORDER BY g.granted_at DESC,g.id DESC LIMIT 30"
    ).bind(&args)?.all().await?.results::<ConsentRow>()?.into_iter()
        .map(PartnershipConsent::try_from).collect::<Result<Vec<_>,_>>()?;
    Ok(PartnershipDetail {
        application,
        timeline: events,
        consents: grants,
    })
}

async fn save(
    db: &D1Database,
    claims: &SessionClaims,
    case_id: Option<&str>,
    input: SavePartnershipApplication,
) -> Result<PartnershipApplication, ApiFailure> {
    let title = text(&input.title, 100)?;
    let goals = text(&input.goals, 1000)?;
    let request_id = id(&input.idempotency_key)?;
    let now = now_utc_rfc3339();
    let merchant = &claims.merchant_id;
    if let Some(case_id) = case_id {
        let revision = input
            .revision
            .filter(|rev| *rev > 0)
            .ok_or_else(|| ApiFailure::bad_request("Revisi pengajuan wajib diisi"))?;
        let result=db.prepare(
            "UPDATE partnership_applications SET title=?5,goals=?6,aim=?7,revision=revision+1,
                mutation_key=?8,actor_id=?3,actor_domain='merchant',public_message=NULL,internal_note=NULL,updated_at=?9
             WHERE id=?1 AND merchant_id=?2 AND revision=?4 AND status IN ('draft','needs_info')
             RETURNING id"
        ).bind(&[d1_str(case_id),d1_str(merchant),d1_str(&claims.user_id),d1_i64(revision)?,
            d1_str(title),d1_str(goals),d1_str(input.aim.code()),d1_str(request_id),d1_str(&now)])?
            .first::<String>(Some("id")).await?;
        let saved = merchant_case(db, merchant, case_id).await?;
        if result.is_none() {
            let replay=db.prepare(
                "SELECT id FROM partnership_applications WHERE id=?1 AND merchant_id=?2 AND actor_id=?3
                 AND revision=?4+1 AND mutation_key=?5 AND actor_domain='merchant'"
            ).bind(&[d1_str(case_id),d1_str(merchant),d1_str(&claims.user_id),d1_i64(revision)?,d1_str(request_id)])?
                .first::<String>(Some("id")).await?.is_some();
            if !replay || saved.title != title || saved.goals != goals || saved.aim != input.aim {
                return Err(changed());
            }
        }
        return Ok(saved);
    }
    db.prepare(
        "INSERT INTO partnership_applications (id,merchant_id,owner_id,merchant_name,title,goals,aim,
            actor_domain,actor_id,created_at,updated_at)
         SELECT ?1,id,?3,name,?4,?5,?6,'merchant',?3,?7,?7 FROM merchants WHERE id=?2
         ON CONFLICT(id) DO NOTHING"
    ).bind(&[d1_str(request_id),d1_str(merchant),d1_str(&claims.user_id),d1_str(title),d1_str(goals),
        d1_str(input.aim.code()),d1_str(&now)])?.run().await?;
    let created = merchant_case(db, merchant, request_id).await?;
    if created.title != title || created.goals != goals || created.aim != input.aim {
        return Err(ApiFailure::conflict(
            "Kunci permintaan sudah digunakan untuk pengajuan lain",
        ));
    }
    Ok(created)
}

#[derive(Deserialize)]
struct MerchantTransition {
    revision: i64,
}

async fn merchant_transition(
    db: &D1Database,
    claims: &SessionClaims,
    key: &str,
    submit: bool,
    expected: MerchantTransition,
) -> Result<PartnershipApplication, ApiFailure> {
    let existing = merchant_case(db, &claims.merchant_id, key).await?;
    let status = if submit {
        PartnershipStatus::Submitted
    } else {
        PartnershipStatus::Withdrawn
    };
    if existing.status == status && expected.revision.checked_add(1) == Some(existing.revision) {
        return Ok(existing);
    }
    if existing.revision != expected.revision
        || (submit
            && !matches!(
                existing.status,
                PartnershipStatus::Draft | PartnershipStatus::NeedsInfo
            ))
        || (!submit && !existing.status.open())
    {
        return Err(changed());
    }
    let updated=db.prepare(
        "UPDATE partnership_applications SET status=?4,revision=revision+1,actor_domain='merchant',
            actor_id=?5,public_message=NULL,internal_note=NULL,updated_at=?6
         WHERE id=?1 AND merchant_id=?2 AND revision=?3 RETURNING id"
    ).bind(&[d1_str(key),d1_str(&claims.merchant_id),d1_i64(expected.revision)?,d1_str(status.code()),
        d1_str(&claims.user_id),d1_str(&now_utc_rfc3339())])?
        .first::<String>(Some("id")).await?;
    if updated.is_none() {
        return Err(changed());
    }
    merchant_case(db, &claims.merchant_id, key).await
}

async fn grant(
    db: &D1Database,
    claims: &SessionClaims,
    key: &str,
    input: GrantPartnershipConsent,
) -> Result<PartnershipDetail, ApiFailure> {
    let case = merchant_case(db, &claims.merchant_id, key).await?;
    let grant_id = id(&input.idempotency_key)?;
    let recipient = id(&input.recipient_id)?;
    if !(1..=90).contains(&input.days)
        || input.scopes.is_empty()
        || input.scopes.iter().collect::<HashSet<_>>().len() != input.scopes.len()
        || input.policy_version != CONSENT_POLICY
    {
        return Err(ApiFailure::bad_request(
            "Periksa tujuan, kategori data, versi persetujuan, dan masa berlaku 1–90 hari",
        ));
    }
    if !case.status.open() || case.reviewer_id.as_deref() != Some(recipient) {
        return Err(ApiFailure::conflict(
            "Peninjau yang sesuai belum ditugaskan pada pengajuan aktif",
        ));
    }
    let now = Utc::now();
    let iso = now.to_rfc3339();
    let end = (now + Days::new(u64::from(input.days))).to_rfc3339();
    let mut scopes = input.scopes;
    scopes.sort_by_key(|scope| scope.code());
    let scopes_json = serde_json::to_string(&scopes)
        .map_err(|_| ApiFailure::bad_request("Kategori data tidak valid"))?;
    db.batch(vec![
        db.prepare(
            "INSERT INTO partnership_consents(id,application_id,merchant_id,granted_by,recipient_id,purpose,
                policy_version,scopes_json,granted_at,expires_at)
             SELECT ?1,a.id,a.merchant_id,?4,a.reviewer_id,'partnership_evaluation',?6,?7,?8,?9
             FROM partnership_applications a JOIN platform_users u ON u.id=a.reviewer_id AND u.active=1
             WHERE a.id=?2 AND a.merchant_id=?3 AND a.reviewer_id=?5
               AND a.status NOT IN ('draft','withdrawn','closed','declined')
             ON CONFLICT(id) DO NOTHING"
        ).bind(&[d1_str(grant_id),d1_str(key),d1_str(&claims.merchant_id),d1_str(&claims.user_id),
            d1_str(recipient),d1_str(CONSENT_POLICY),d1_str(&scopes_json),d1_str(&iso),d1_str(&end)])?,
        db.prepare(
            "UPDATE partnership_consents SET revoked_at=?5,revoked_by=?4
             WHERE application_id=?2 AND merchant_id=?3 AND id<>?1 AND revoked_at IS NULL
               AND EXISTS (SELECT 1 FROM partnership_consents created WHERE created.id=?1
                           AND created.application_id=?2 AND created.merchant_id=?3 AND created.granted_at=?5)"
        ).bind(&[d1_str(grant_id),d1_str(key),d1_str(&claims.merchant_id),
            d1_str(&format!("merchant:{}",claims.user_id)),d1_str(&iso)])?,
    ]).await?;
    let detail = merchant_detail(db, &claims.merchant_id, key).await?;
    let same = detail
        .consents
        .iter()
        .find(|item| item.id == grant_id)
        .is_some_and(|item| {
            let duration = DateTime::parse_from_rfc3339(&item.granted_at)
                .ok()
                .zip(DateTime::parse_from_rfc3339(&item.expires_at).ok())
                .map(|(start, end)| (end - start).num_days());
            item.scopes == scopes
                && item.recipient_id == recipient
                && duration == Some(i64::from(input.days))
        });
    if !same {
        return Err(ApiFailure::conflict(
            "Persetujuan sudah berubah. Muat ulang.",
        ));
    }
    Ok(detail)
}

#[derive(Deserialize)]
struct RevokeConsent {
    consent_id: String,
}

async fn revoke(
    db: &D1Database,
    claims: &SessionClaims,
    key: &str,
    input: RevokeConsent,
) -> Result<PartnershipDetail, ApiFailure> {
    let consent = id(&input.consent_id)?;
    let existing=db.prepare(
        "SELECT id FROM partnership_consents WHERE id=?1 AND application_id=?2 AND merchant_id=?3"
    ).bind(&[d1_str(consent),d1_str(key),d1_str(&claims.merchant_id)])?
        .first::<String>(Some("id")).await?;
    if existing.is_none() {
        return Err(ApiFailure::not_found("Persetujuan tidak ditemukan"));
    }
    db.prepare(
        "UPDATE partnership_consents SET revoked_at=?4,revoked_by=?5
         WHERE id=?1 AND application_id=?2 AND merchant_id=?3 AND revoked_at IS NULL",
    )
    .bind(&[
        d1_str(consent),
        d1_str(key),
        d1_str(&claims.merchant_id),
        d1_str(&now_utc_rfc3339()),
        d1_str(&format!("merchant:{}", claims.user_id)),
    ])?
    .run()
    .await?;
    merchant_detail(db, &claims.merchant_id, key).await
}

async fn body<T: DeserializeOwned>(request: &mut Request) -> Result<T, ApiFailure> {
    request
        .json()
        .await
        .map_err(|_| ApiFailure::bad_request("Isian pengajuan tidak valid"))
}

pub async fn handle(
    req: &mut Request,
    db: &D1Database,
    env: &Env,
    claims: &SessionClaims,
    path: &str,
    method: &Method,
) -> Result<Response, ApiFailure> {
    if claims.role != Role::Owner {
        return Err(ApiFailure::forbidden(
            "Pengajuan kemitraan dikelola pemilik usaha",
        ));
    }
    let enabled = intake_enabled(env);
    let closed = || ApiFailure::forbidden("Pengajuan baru belum dibuka");
    if path == BASE {
        return match method {
            Method::Get => Ok(json_response(
                200,
                &list_merchant(db, &claims.merchant_id, req, enabled).await?,
            )?),
            Method::Post if enabled => Ok(json_response(
                201,
                &save(db, claims, None, body(req).await?).await?,
            )?),
            Method::Post => Err(closed()),
            _ => Err(not_found()),
        };
    }
    let route = path
        .strip_prefix(BASE)
        .unwrap_or_default()
        .trim_start_matches('/');
    let (key, action) = route.split_once('/').unwrap_or((route, ""));
    id(key)?;
    match (method, action) {
        (Method::Get, "") => Ok(json_response(
            200,
            &merchant_detail(db, &claims.merchant_id, key).await?,
        )?),
        (Method::Put, "") => Ok(json_response(
            200,
            &save(db, claims, Some(key), body(req).await?).await?,
        )?),
        (Method::Post, "submit") if !enabled => Err(closed()),
        (Method::Post, "submit" | "withdraw") => Ok(json_response(
            200,
            &merchant_transition(db, claims, key, action == "submit", body(req).await?).await?,
        )?),
        (Method::Post, "consent") if enabled => Ok(json_response(
            200,
            &grant(db, claims, key, body(req).await?).await?,
        )?),
        (Method::Post, "consent/revoke") => Ok(json_response(
            200,
            &revoke(db, claims, key, body(req).await?).await?,
        )?),
        _ => Err(not_found()),
    }
}
