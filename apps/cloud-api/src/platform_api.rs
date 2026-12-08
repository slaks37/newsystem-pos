//! Platform Control Center, Isolated Platform Auth, Controlled Support Access Grants,
//! Authorized Transaction Explorer (with PII masking & audit logging), and
//! Privacy-Preserving Market Intelligence (Product Taxonomy + Small-Cell Suppression).

use chrono::{DateTime, Duration, Utc};
use karsa_platform_intelligence::{
    aggregate_market_sales, classify_product_category, generate_market_benchmark, mask_customer_note,
    mask_email, sign_platform_token, verify_platform_token, EligibleSaleSample,
    MarketIntelligenceSummary, PlatformRole, PlatformSessionClaims, SectorBenchmarkResult,
    DEFAULT_MIN_COHORT_MERCHANTS,
};
use karsa_shared_types::{new_uuid_v7, now_utc_rfc3339};
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsValue;
use worker::D1Database;

use crate::crypto::{hash_password_edge, verify_password_edge};
use crate::db::ApiFailure;

fn d1_str(s: &str) -> JsValue {
    JsValue::from_str(s)
}
fn d1_i64(v: i64) -> JsValue {
    JsValue::from_f64(v as f64)
}
fn d1_opt_str(s: Option<&str>) -> JsValue {
    match s {
        Some(v) => JsValue::from_str(v),
        None => JsValue::NULL,
    }
}

// ============================================================================
// Isolated Platform Admin / Marketing Authentication (`kpa.*` tokens)
// ============================================================================

#[derive(Deserialize)]
pub struct PlatformBootstrapRequest {
    pub name: String,
    pub email: String,
    pub password: String,
}

#[derive(Deserialize)]
pub struct PlatformLoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Deserialize)]
pub struct CreatePlatformUserRequest {
    pub name: String,
    pub email: String,
    pub password: String,
    pub role: PlatformRole,
}

#[derive(Serialize)]
pub struct PlatformAuthResponse {
    pub token: String,
    pub platform_user_id: String,
    pub name: String,
    pub email: String,
    pub role: PlatformRole,
    pub expires_at: String,
}

/// One-time bootstrap of the first `platform_owner` account if `platform_users` is empty.
pub async fn bootstrap_platform_owner(
    db: &D1Database,
    req: PlatformBootstrapRequest,
    secret: &[u8],
) -> Result<PlatformAuthResponse, ApiFailure> {
    #[derive(Deserialize)]
    struct CountRow {
        cnt: i64,
    }
    let existing = db
        .prepare("SELECT COUNT(*) AS cnt FROM platform_users")
        .first::<CountRow>(None)
        .await?
        .map(|r| r.cnt)
        .unwrap_or(0);
    if existing > 0 {
        return Err(ApiFailure::conflict(
            "Platform owner sudah dibuat; gunakan login atau akun platform_owner untuk menambah staf",
        ));
    }

    let email = req.email.trim().to_lowercase();
    if req.name.trim().is_empty() || !email.contains('@') {
        return Err(ApiFailure::bad_request("Nama dan email valid wajib diisi"));
    }
    let pw_hash = hash_password_edge(&req.password)
        .await
        .map_err(ApiFailure::bad_request)?;
    let now = Utc::now();
    let exp = now + Duration::hours(12);
    let uid = new_uuid_v7();
    let sid = new_uuid_v7();

    db.batch(vec![
        db.prepare(
            "INSERT INTO platform_users (id, name, email, password_hash, role, mfa_enrolled, active, created_at) \
             VALUES (?1, ?2, ?3, ?4, 'platform_owner', 1, 1, ?5)",
        )
        .bind(&[
            d1_str(&uid),
            d1_str(req.name.trim()),
            d1_str(&email),
            d1_str(&pw_hash),
            d1_str(&now.to_rfc3339()),
        ])?,
        db.prepare(
            "INSERT INTO platform_sessions (id, platform_user_id, expires_at, created_at) VALUES (?1, ?2, ?3, ?4)",
        )
        .bind(&[
            d1_str(&sid),
            d1_str(&uid),
            d1_str(&exp.to_rfc3339()),
            d1_str(&now.to_rfc3339()),
        ])?,
    ])
    .await?;

    let claims = PlatformSessionClaims {
        domain: "karsa_platform_admin".into(),
        jti: sid,
        platform_user_id: uid.clone(),
        email: email.clone(),
        name: req.name.trim().to_string(),
        role: PlatformRole::PlatformOwner,
        iat: now.timestamp(),
        exp: exp.timestamp(),
    };
    let token =
        sign_platform_token(&claims, secret).map_err(|e| ApiFailure::internal(e.to_string()))?;
    Ok(PlatformAuthResponse {
        token,
        platform_user_id: uid,
        name: req.name.trim().to_string(),
        email,
        role: PlatformRole::PlatformOwner,
        expires_at: exp.to_rfc3339(),
    })
}

pub async fn login_platform_user(
    db: &D1Database,
    req: PlatformLoginRequest,
    secret: &[u8],
) -> Result<PlatformAuthResponse, ApiFailure> {
    #[derive(Deserialize)]
    struct Row {
        id: String,
        name: String,
        email: String,
        password_hash: String,
        role: String,
        active: i64,
    }
    let email = req.email.trim().to_lowercase();
    let row = db
        .prepare("SELECT id, name, email, password_hash, role, active FROM platform_users WHERE email = ?1 LIMIT 1")
        .bind(&[d1_str(&email)])?
        .first::<Row>(None)
        .await?
        .ok_or_else(|| ApiFailure::unauthorized("Kredensial platform tidak valid"))?;

    if row.active != 1 {
        return Err(ApiFailure::forbidden("Akun platform dinonaktifkan"));
    }
    let ok = verify_password_edge(&req.password, &row.password_hash)
        .await
        .map_err(|_| ApiFailure::unauthorized("Kredensial platform tidak valid"))?;
    if !ok {
        return Err(ApiFailure::unauthorized("Kredensial platform tidak valid"));
    }
    let role = PlatformRole::parse(&row.role)
        .ok_or_else(|| ApiFailure::internal("Unknown platform role"))?;

    let now = Utc::now();
    let exp = now + Duration::hours(12);
    let sid = new_uuid_v7();
    db.prepare(
        "INSERT INTO platform_sessions (id, platform_user_id, expires_at, created_at) VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(&[
        d1_str(&sid),
        d1_str(&row.id),
        d1_str(&exp.to_rfc3339()),
        d1_str(&now.to_rfc3339()),
    ])?
    .run()
    .await?;

    let claims = PlatformSessionClaims {
        domain: "karsa_platform_admin".into(),
        jti: sid,
        platform_user_id: row.id.clone(),
        email: row.email.clone(),
        name: row.name.clone(),
        role,
        iat: now.timestamp(),
        exp: exp.timestamp(),
    };
    let token =
        sign_platform_token(&claims, secret).map_err(|e| ApiFailure::internal(e.to_string()))?;
    Ok(PlatformAuthResponse {
        token,
        platform_user_id: row.id,
        name: row.name,
        email: row.email,
        role,
        expires_at: exp.to_rfc3339(),
    })
}

pub async fn create_platform_user(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    req: CreatePlatformUserRequest,
) -> Result<serde_json::Value, ApiFailure> {
    if !matches!(actor.role, PlatformRole::PlatformOwner | PlatformRole::PlatformAdmin) {
        return Err(ApiFailure::forbidden("Hanya Platform Owner/Admin yang dapat membuat akun staf platform"));
    }
    let email = req.email.trim().to_lowercase();
    let pw_hash = hash_password_edge(&req.password)
        .await
        .map_err(ApiFailure::bad_request)?;
    let uid = new_uuid_v7();
    let now = now_utc_rfc3339();
    db.prepare(
        "INSERT INTO platform_users (id, name, email, password_hash, role, mfa_enrolled, active, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, 1, 1, ?6)",
    )
    .bind(&[
        d1_str(&uid),
        d1_str(req.name.trim()),
        d1_str(&email),
        d1_str(&pw_hash),
        d1_str(req.role.as_str()),
        d1_str(&now),
    ])?
    .run()
    .await
    .map_err(|_| ApiFailure::conflict("Email staf platform sudah terdaftar"))?;

    record_admin_data_access(
        db,
        actor,
        "PLATFORM_USER_CREATED",
        "Provision platform staff account",
        None,
        None,
        Some(&uid),
        None,
        false,
    )
    .await;

    Ok(serde_json::json!({
        "platform_user_id": uid,
        "name": req.name.trim(),
        "email": email,
        "role": req.role.as_str()
    }))
}

pub async fn authenticate_platform(
    db: &D1Database,
    auth_header: Option<String>,
    secret: &[u8],
) -> Result<PlatformSessionClaims, ApiFailure> {
    let raw = auth_header
        .and_then(|h| h.strip_prefix("Bearer ").map(|s| s.trim().to_string()))
        .ok_or_else(|| ApiFailure::unauthorized("Missing platform bearer token"))?;
    let claims = verify_platform_token(&raw, secret, Utc::now().timestamp())
        .map_err(|e| ApiFailure::unauthorized(e.to_string()))?;

    #[derive(Deserialize)]
    struct SessRow {
        revoked_at: Option<String>,
        active: i64,
    }
    let s = db
        .prepare(
            "SELECT ps.revoked_at, pu.active FROM platform_sessions ps \
             JOIN platform_users pu ON pu.id = ps.platform_user_id \
             WHERE ps.id = ?1 LIMIT 1",
        )
        .bind(&[d1_str(&claims.jti)])?
        .first::<SessRow>(None)
        .await?
        .ok_or_else(|| ApiFailure::unauthorized("Sesi platform tidak ditemukan"))?;
    if s.revoked_at.is_some() || s.active != 1 {
        return Err(ApiFailure::unauthorized("Sesi platform dicabut atau akun tidak aktif"));
    }
    Ok(claims)
}

pub async fn record_admin_data_access(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    action: &str,
    purpose: &str,
    merchant_id: Option<&str>,
    outlet_id: Option<&str>,
    entity_id: Option<&str>,
    grant_id: Option<&str>,
    exported: bool,
) {
    let lid = new_uuid_v7();
    let now = now_utc_rfc3339();
    if let Ok(stmt) = db
        .prepare(
            "INSERT INTO privileged_access_logs (id, actor_user_id, actor_role, action, purpose, merchant_id, outlet_id, entity_id, grant_id, exported, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        )
        .bind(&[
            d1_str(&lid),
            d1_str(&actor.platform_user_id),
            d1_str(actor.role.as_str()),
            d1_str(action),
            d1_str(purpose),
            d1_opt_str(merchant_id),
            d1_opt_str(outlet_id),
            d1_opt_str(entity_id),
            d1_opt_str(grant_id),
            d1_i64(if exported { 1 } else { 0 }),
            d1_str(&now),
        ])
    {
        let _ = stmt.run().await;
    }
}

// ============================================================================
// Platform Overview, Controlled Support Access & Transaction Explorer
// ============================================================================

pub async fn get_platform_overview(
    db: &D1Database,
    actor: &PlatformSessionClaims,
) -> Result<serde_json::Value, ApiFailure> {
    if !actor.role.can_view_platform_overview() {
        return Err(ApiFailure::forbidden("Peran Anda tidak diizinkan melihat ringkasan operasional platform"));
    }

    #[derive(Deserialize)]
    struct Counts {
        total_merchants: i64,
        total_outlets: i64,
        total_devices: i64,
        accepted_transactions: i64,
        refunded_transactions: i64,
        merchant_gmv_idr: i64,
        active_mcp_connections: i64,
        published_content_items: i64,
    }
    let c = db
        .prepare(
            "SELECT \
                (SELECT COUNT(*) FROM merchants) AS total_merchants, \
                (SELECT COUNT(*) FROM outlets) AS total_outlets, \
                (SELECT COUNT(*) FROM devices WHERE revoked_at IS NULL) AS total_devices, \
                (SELECT COUNT(*) FROM sales_transactions WHERE status = 'COMPLETED') AS accepted_transactions, \
                (SELECT COUNT(*) FROM sales_transactions WHERE status = 'REFUNDED') AS refunded_transactions, \
                (SELECT COALESCE(SUM(grand_total_idr), 0) FROM sales_transactions WHERE status = 'COMPLETED') AS merchant_gmv_idr, \
                (SELECT COUNT(*) FROM mcp_connections WHERE revoked_at IS NULL) AS active_mcp_connections, \
                (SELECT COUNT(*) FROM content_items WHERE status = 'PUBLISHED') AS published_content_items",
        )
        .first::<Counts>(None)
        .await?
        .ok_or_else(|| ApiFailure::internal("Failed to compute platform overview"))?;

    Ok(serde_json::json!({
        "generated_at": now_utc_rfc3339(),
        "total_merchants": c.total_merchants,
        "total_outlets": c.total_outlets,
        "total_devices": c.total_devices,
        "accepted_transactions": c.accepted_transactions,
        "refunded_transactions": c.refunded_transactions,
        "merchant_gmv_idr": c.merchant_gmv_idr,
        "platform_subscription_revenue_idr": 0,
        "gmv_vs_revenue_notice": "merchant_gmv_idr adalah total penjualan milik merchant yang tersinkronisasi ke cloud, BUKAN pendapatan perusahaan New System Pos.",
        "offline_visibility_notice": "Transaksi yang masih berada di outbox offline perangkat kasir belum terlihat sampai perangkat tersinkronisasi.",
        "active_mcp_connections": c.active_mcp_connections,
        "published_content_items": c.published_content_items
    }))
}

#[derive(Deserialize)]
pub struct CreateSupportGrantRequest {
    pub merchant_id: String,
    pub outlet_id: Option<String>,
    pub support_user_id: String,
    pub purpose: String,
    #[serde(default = "default_grant_mins")]
    pub duration_minutes: i64,
}

fn default_grant_mins() -> i64 {
    60
}

pub async fn create_support_access_grant(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    req: CreateSupportGrantRequest,
) -> Result<serde_json::Value, ApiFailure> {
    if !actor.role.can_manage_support_grants() {
        return Err(ApiFailure::forbidden("Hanya Platform Owner/Admin yang dapat menerbitkan izin dukungan"));
    }
    if req.purpose.trim().len() < 5 {
        return Err(ApiFailure::bad_request("Alasan akses dukungan (purpose) wajib didokumentasikan"));
    }
    let gid = new_uuid_v7();
    let now = Utc::now();
    let mins = req.duration_minutes.clamp(5, 480);
    let exp = now + Duration::minutes(mins);

    db.prepare(
        "INSERT INTO support_access_grants (id, merchant_id, outlet_id, support_user_id, granted_by_user_id, purpose, read_only, expires_at, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?8)",
    )
    .bind(&[
        d1_str(&gid),
        d1_str(&req.merchant_id),
        d1_opt_str(req.outlet_id.as_deref()),
        d1_str(&req.support_user_id),
        d1_str(&actor.platform_user_id),
        d1_str(req.purpose.trim()),
        d1_str(&exp.to_rfc3339()),
        d1_str(&now.to_rfc3339()),
    ])?
    .run()
    .await?;

    record_admin_data_access(
        db,
        actor,
        "SUPPORT_GRANT_ISSUED",
        req.purpose.trim(),
        Some(&req.merchant_id),
        req.outlet_id.as_deref(),
        Some(&gid),
        Some(&gid),
        false,
    )
    .await;

    Ok(serde_json::json!({
        "grant_id": gid,
        "merchant_id": req.merchant_id,
        "support_user_id": req.support_user_id,
        "read_only": true,
        "expires_at": exp.to_rfc3339()
    }))
}

pub async fn revoke_support_access_grant(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    grant_id: &str,
) -> Result<(), ApiFailure> {
    if !actor.role.can_manage_support_grants() {
        return Err(ApiFailure::forbidden("Tidak memiliki izin mencabut support grant"));
    }
    let now = now_utc_rfc3339();
    db.prepare("UPDATE support_access_grants SET revoked_at = ?1 WHERE id = ?2")
        .bind(&[d1_str(&now), d1_str(grant_id)])?
        .run()
        .await?;
    record_admin_data_access(
        db,
        actor,
        "SUPPORT_GRANT_REVOKED",
        "Revoke support session",
        None,
        None,
        Some(grant_id),
        Some(grant_id),
        false,
    )
    .await;
    Ok(())
}

async fn verify_active_support_grant(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    merchant_id: &str,
) -> Result<Option<String>, ApiFailure> {
    if !actor.role.can_inspect_transactions_with_grant() {
        return Err(ApiFailure::forbidden(
            "Peran pemasaran/riset tidak diizinkan mengakses detail transaksi merchant",
        ));
    }
    if !actor.role.requires_explicit_support_grant() {
        return Ok(None);
    }

    #[derive(Deserialize)]
    struct GrantRow {
        id: String,
        expires_at: String,
    }
    let grant = db
        .prepare(
            "SELECT id, expires_at FROM support_access_grants \
             WHERE support_user_id = ?1 AND merchant_id = ?2 AND revoked_at IS NULL \
             ORDER BY created_at DESC LIMIT 1",
        )
        .bind(&[d1_str(&actor.platform_user_id), d1_str(merchant_id)])?
        .first::<GrantRow>(None)
        .await?
        .ok_or_else(|| {
            ApiFailure::forbidden(
                "Support agent memerlukan SupportAccessGrant aktif untuk memeriksa merchant ini",
            )
        })?;

    if let Ok(exp) = DateTime::parse_from_rfc3339(&grant.expires_at) {
        if exp.with_timezone(&Utc) <= Utc::now() {
            return Err(ApiFailure::forbidden("SupportAccessGrant telah kedaluwarsa"));
        }
    }
    Ok(Some(grant.id))
}

/// Authorized Transaction Explorer (Section 43.1 & 43.2) — PII-masked & audited!
pub async fn explore_merchant_transactions(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    merchant_id: &str,
    purpose: &str,
) -> Result<serde_json::Value, ApiFailure> {
    if merchant_id.trim().is_empty() {
        return Err(ApiFailure::bad_request("Parameter merchant_id wajib diisi"));
    }
    let grant_id = verify_active_support_grant(db, actor, merchant_id).await?;

    #[derive(Deserialize)]
    struct TxRow {
        id: String,
        receipt_number: String,
        outlet_id: String,
        device_id: String,
        status: String,
        payment_method: String,
        payment_verification: String,
        grand_total_idr: i64,
        was_offline: i64,
        reconciliation_required: i64,
        note: Option<String>,
        client_created_at: String,
        accepted_at: String,
        outlet_seq: i64,
        cashier_email: String,
    }
    let rows = db
        .prepare(
            "SELECT t.id, t.receipt_number, t.outlet_id, t.device_id, t.status, t.payment_method, \
                    t.payment_verification, t.grand_total_idr, t.was_offline, t.reconciliation_required, \
                    t.note, t.client_created_at, t.accepted_at, t.outlet_seq, u.email AS cashier_email \
             FROM sales_transactions t \
             JOIN users u ON u.id = t.cashier_user_id \
             WHERE t.merchant_id = ?1 ORDER BY t.accepted_at DESC LIMIT 50",
        )
        .bind(&[d1_str(merchant_id)])?
        .all()
        .await?
        .results::<TxRow>()?;

    record_admin_data_access(
        db,
        actor,
        "TRANSACTION_EXPLORER_VIEW",
        if purpose.trim().is_empty() { "Operational investigation" } else { purpose.trim() },
        Some(merchant_id),
        None,
        None,
        grant_id.as_deref(),
        false,
    )
    .await;

    let masked: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|r| {
            let timeline = vec![
                serde_json::json!({ "step": "Transaction Created (Client Device)", "timestamp": r.client_created_at, "source": "client_clock" }),
                serde_json::json!({ "step": "Server Validation, Inventory & Financial Journal Committed", "timestamp": r.accepted_at, "source": "authoritative_cloud" }),
                serde_json::json!({ "step": "Cloud Confirmed & Real-Time Event Published", "timestamp": r.accepted_at, "outlet_seq": r.outlet_seq, "source": "authoritative_cloud" }),
            ];
            serde_json::json!({
                "id": r.id,
                "receipt_number": r.receipt_number,
                "outlet_id": r.outlet_id,
                "device_id": r.device_id,
                "cashier_email_masked": mask_email(&r.cashier_email),
                "status": r.status,
                "payment_method": r.payment_method,
                "payment_verification": r.payment_verification,
                "grand_total_idr": r.grand_total_idr,
                "was_offline": r.was_offline == 1,
                "reconciliation_required": r.reconciliation_required == 1,
                "note_masked": mask_customer_note(r.note.as_deref()),
                "timeline": timeline
            })
        })
        .collect();

    Ok(serde_json::json!({
        "merchant_id": merchant_id,
        "support_grant_id": grant_id,
        "audited": true,
        "offline_limitation": "Hanya menampilkan transaksi yang sudah tersinkronisasi ke cloud.",
        "transactions": masked
    }))
}

pub async fn list_privileged_audit_logs(
    db: &D1Database,
    actor: &PlatformSessionClaims,
) -> Result<serde_json::Value, ApiFailure> {
    if !matches!(
        actor.role,
        PlatformRole::PlatformOwner | PlatformRole::PlatformAdmin | PlatformRole::SecurityAnalyst
    ) {
        return Err(ApiFailure::forbidden("Tidak memiliki akses melihat log audit privilese"));
    }
    #[derive(Deserialize, Serialize)]
    struct Row {
        id: String,
        actor_user_id: String,
        actor_role: String,
        action: String,
        purpose: String,
        merchant_id: Option<String>,
        entity_id: Option<String>,
        grant_id: Option<String>,
        created_at: String,
    }
    let rows = db
        .prepare(
            "SELECT id, actor_user_id, actor_role, action, purpose, merchant_id, entity_id, grant_id, created_at \
             FROM privileged_access_logs ORDER BY created_at DESC LIMIT 100",
        )
        .all()
        .await?
        .results::<Row>()?;
    Ok(serde_json::json!({ "logs": rows }))
}

// ============================================================================
// Privacy-Preserving Product Taxonomy & Market Intelligence (Section 44)
// ============================================================================

pub async fn update_merchant_data_preferences(
    db: &D1Database,
    merchant_id: &str,
    analytics_opt_in: bool,
    ai_assistant_opt_in: bool,
) -> Result<serde_json::Value, ApiFailure> {
    let now = now_utc_rfc3339();
    db.prepare(
        "INSERT INTO merchant_data_preferences (merchant_id, analytics_opt_in, ai_assistant_opt_in, updated_at) \
         VALUES (?1, ?2, ?3, ?4) \
         ON CONFLICT(merchant_id) DO UPDATE SET analytics_opt_in = excluded.analytics_opt_in, ai_assistant_opt_in = excluded.ai_assistant_opt_in, updated_at = excluded.updated_at",
    )
    .bind(&[
        d1_str(merchant_id),
        d1_i64(if analytics_opt_in { 1 } else { 0 }),
        d1_i64(if ai_assistant_opt_in { 1 } else { 0 }),
        d1_str(&now),
    ])?
    .run()
    .await?;
    Ok(serde_json::json!({
        "merchant_id": merchant_id,
        "analytics_opt_in": analytics_opt_in,
        "ai_assistant_opt_in": ai_assistant_opt_in,
        "updated_at": now
    }))
}

/// Classify merchant products into standardized taxonomy WITHOUT modifying `products.name`.
pub async fn run_product_taxonomy_classification(
    db: &D1Database,
    actor: &PlatformSessionClaims,
) -> Result<serde_json::Value, ApiFailure> {
    if !actor.role.can_view_market_intelligence() {
        return Err(ApiFailure::forbidden("Peran Anda tidak diizinkan menjalankan klasifikasi produk"));
    }
    #[derive(Deserialize)]
    struct ProdRow {
        id: String,
        merchant_id: String,
        name: String,
        sector: String,
    }
    let rows = db
        .prepare(
            "SELECT p.id, p.merchant_id, p.name, m.sector \
             FROM products p JOIN merchants m ON m.id = p.merchant_id LIMIT 200",
        )
        .all()
        .await?
        .results::<ProdRow>()?;

    let now = now_utc_rfc3339();
    let mut stmts = Vec::with_capacity(rows.len());
    let mut classified_count = 0usize;
    let mut manual_review_count = 0usize;

    for r in rows {
        let cls = classify_product_category(&r.name, &r.sector);
        if cls.needs_manual_review {
            manual_review_count += 1;
        }
        classified_count += 1;
        stmts.push(
            db.prepare(
                "INSERT INTO product_taxonomy_mappings (merchant_id, product_id, original_name, normalized_name, standard_category, standard_subcategory, confidence_bps, taxonomy_version, needs_manual_review, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) \
                 ON CONFLICT(merchant_id, product_id) DO UPDATE SET \
                   normalized_name = excluded.normalized_name, standard_category = excluded.standard_category, \
                   standard_subcategory = excluded.standard_subcategory, confidence_bps = excluded.confidence_bps, \
                   taxonomy_version = excluded.taxonomy_version, needs_manual_review = excluded.needs_manual_review, updated_at = excluded.updated_at",
            )
            .bind(&[
                d1_str(&r.merchant_id),
                d1_str(&r.id),
                d1_str(&cls.original_name),
                d1_str(&cls.normalized_name),
                d1_str(cls.standard_category),
                d1_str(cls.standard_subcategory),
                d1_i64(cls.confidence_bps as i64),
                d1_str(cls.taxonomy_version),
                d1_i64(if cls.needs_manual_review { 1 } else { 0 }),
                d1_str(&now),
            ])?,
        );
    }

    if !stmts.is_empty() {
        db.batch(stmts).await?;
    }

    Ok(serde_json::json!({
        "classified_products": classified_count,
        "needs_manual_review": manual_review_count,
        "original_merchant_names_preserved": true
    }))
}

async fn load_eligible_samples(db: &D1Database) -> Result<Vec<EligibleSaleSample>, ApiFailure> {
    #[derive(Deserialize)]
    struct SampleRow {
        merchant_id: String,
        sector: String,
        analytics_opt_in: i64,
        product_name: String,
        mapped_category: Option<String>,
        units_milli: i64,
        revenue_idr: i64,
        gross_profit_idr: i64,
    }
    let rows = db
        .prepare(
            "SELECT t.merchant_id, m.sector, COALESCE(pref.analytics_opt_in, 0) AS analytics_opt_in, \
                    i.product_name, tm.standard_category AS mapped_category, \
                    SUM(i.quantity_milli) AS units_milli, \
                    SUM(i.line_total_idr) AS revenue_idr, \
                    SUM(i.line_total_idr - i.line_cogs_idr) AS gross_profit_idr \
             FROM sales_transaction_items i \
             JOIN sales_transactions t ON t.id = i.transaction_id \
             JOIN merchants m ON m.id = t.merchant_id \
             LEFT JOIN merchant_data_preferences pref ON pref.merchant_id = t.merchant_id \
             LEFT JOIN product_taxonomy_mappings tm ON tm.merchant_id = i.merchant_id AND tm.product_id = i.product_id \
             WHERE t.status = 'COMPLETED' \
             GROUP BY t.merchant_id, m.sector, pref.analytics_opt_in, i.product_id",
        )
        .all()
        .await?
        .results::<SampleRow>()?;

    Ok(rows
        .into_iter()
        .map(|r| {
            let cat = r.mapped_category.unwrap_or_else(|| {
                classify_product_category(&r.product_name, &r.sector)
                    .standard_category
                    .to_string()
            });
            EligibleSaleSample {
                merchant_id: r.merchant_id,
                sector: r.sector,
                analytics_opt_in: r.analytics_opt_in == 1,
                standard_category: cat,
                units_milli: r.units_milli,
                revenue_idr: r.revenue_idr,
                gross_profit_idr: r.gross_profit_idr,
            }
        })
        .collect())
}

pub async fn get_market_trends(
    db: &D1Database,
    actor: &PlatformSessionClaims,
) -> Result<MarketIntelligenceSummary, ApiFailure> {
    if !actor.role.can_view_market_intelligence() {
        return Err(ApiFailure::forbidden("Peran Anda tidak memiliki akses ke Market Intelligence"));
    }
    let samples = load_eligible_samples(db).await?;
    Ok(aggregate_market_sales(&samples, DEFAULT_MIN_COHORT_MERCHANTS))
}

pub async fn get_sector_benchmark_for_merchant(
    db: &D1Database,
    merchant_id: &str,
) -> Result<SectorBenchmarkResult, ApiFailure> {
    #[derive(Deserialize)]
    struct SectorRow {
        sector: String,
    }
    let row = db
        .prepare("SELECT sector FROM merchants WHERE id = ?1 LIMIT 1")
        .bind(&[d1_str(merchant_id)])?
        .first::<SectorRow>(None)
        .await?
        .ok_or_else(|| ApiFailure::not_found("Merchant not found"))?;
    let samples = load_eligible_samples(db).await?;
    Ok(generate_market_benchmark(
        merchant_id,
        &row.sector,
        &samples,
        DEFAULT_MIN_COHORT_MERCHANTS,
    ))
}
