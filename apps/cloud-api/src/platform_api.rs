//! Platform Control Center, Isolated Platform Auth, Controlled Support Access Grants,
//! Authorized Transaction Explorer (with PII masking & audit logging), and
//! Privacy-Preserving Market Intelligence (Product Taxonomy + Small-Cell Suppression).

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chrono::{DateTime, Duration, Utc};
use hmac::{Hmac, Mac};
use newsystem_pos_platform_intelligence::{
    aggregate_market_sales, classify_product_category, generate_market_benchmark, mask_email,
    EligibleSaleSample, MarketIntelligenceSummary, PlatformRole, PlatformSessionClaims,
    SectorBenchmarkResult, DEFAULT_MIN_COHORT_MERCHANTS,
};
use newsystem_pos_shared_types::{new_uuid_v7, now_utc_rfc3339};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use wasm_bindgen::JsValue;
use worker::{D1Database, Env};

use crate::{db::ApiFailure, rotating_keys::KeyRing};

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

#[derive(Deserialize, Serialize)]
struct AccessAudit {
    id: String,
    actor_user_id: String,
    actor_role: String,
    action: String,
    purpose: String,
    merchant_id: Option<String>,
    outlet_id: Option<String>,
    entity_id: Option<String>,
    grant_id: Option<String>,
    exported: i64,
    created_at: String,
}

impl AccessAudit {
    fn mac(&self, key: &[u8], kid: Option<&str>) -> Result<String, ApiFailure> {
        let data =
            serde_json::to_vec(self).map_err(|_| ApiFailure::internal("Log audit tidak valid"))?;
        let mut signer = Hmac::<Sha256>::new_from_slice(key)
            .map_err(|_| ApiFailure::internal("Kunci audit tidak valid"))?;
        if let Some(kid) = kid {
            signer.update(b"new-system-pos/privileged-access/v2:");
            signer.update(kid.as_bytes());
            signer.update(b":");
        } else {
            signer.update(b"new-system-pos/privileged-access/v1:");
        }
        signer.update(&data);
        Ok(URL_SAFE_NO_PAD.encode(signer.finalize().into_bytes()))
    }
}

pub struct AuditKeys<'a> {
    rotating: Option<KeyRing>,
    legacy_configured: Option<String>,
    legacy_auth: &'a [u8],
}

impl<'a> AuditKeys<'a> {
    pub fn from_env(env: &Env, auth_secret: &'a [u8]) -> Result<Self, ApiFailure> {
        let legacy_configured = env
            .secret("PLATFORM_AUDIT_LEGACY_SECRET")
            .ok()
            .map(|v| v.to_string());
        if legacy_configured
            .as_ref()
            .is_some_and(|secret| secret.len() < 16)
        {
            return Err(ApiFailure::internal(
                "Konfigurasi kunci audit lama tidak valid",
            ));
        }
        Ok(Self {
            rotating: KeyRing::from_env(env, "PLATFORM_AUDIT_KEYS")?,
            legacy_configured,
            legacy_auth: auth_secret,
        })
    }

    fn legacy_key(&self) -> &[u8] {
        self.legacy_configured
            .as_deref()
            .map(str::as_bytes)
            .unwrap_or(self.legacy_auth)
    }

    fn sign(&self, entry: &AccessAudit) -> Result<String, ApiFailure> {
        if let Some(keys) = &self.rotating {
            let (kid, key) = keys.active();
            return Ok(format!("v2.{kid}.{}", entry.mac(key, Some(kid))?));
        }
        entry.mac(self.legacy_key(), None)
    }

    fn verified(&self, entry: &AccessAudit, stored: &str) -> Result<bool, ApiFailure> {
        let (expected, signature) = if let Some(versioned) = stored.strip_prefix("v2.") {
            let Some((kid, signature)) = versioned.split_once('.') else {
                return Ok(false);
            };
            let Some(key) = self.rotating.as_ref().and_then(|keys| keys.get(kid)) else {
                return Ok(false);
            };
            (entry.mac(key, Some(kid))?, signature)
        } else {
            (entry.mac(self.legacy_key(), None)?, stored)
        };
        Ok(newsystem_pos_security::constant_time_eq(
            expected.as_bytes(),
            signature.as_bytes(),
        ))
    }
}

async fn record_admin_data_access(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    audit_key: &AuditKeys<'_>,
    action: &str,
    purpose: &str,
    merchant_id: Option<&str>,
    outlet_id: Option<&str>,
    entity_id: Option<&str>,
    grant_id: Option<&str>,
) -> Result<(), ApiFailure> {
    let entry = AccessAudit {
        id: new_uuid_v7(),
        actor_user_id: actor.platform_user_id.clone(),
        actor_role: actor.role.as_str().to_owned(),
        action: action.into(),
        purpose: purpose.into(),
        merchant_id: merchant_id.map(str::to_owned),
        outlet_id: outlet_id.map(str::to_owned),
        entity_id: entity_id.map(str::to_owned),
        grant_id: grant_id.map(str::to_owned),
        exported: 0,
        created_at: now_utc_rfc3339(),
    };
    let signature = audit_key.sign(&entry)?;
    let now = Utc::now().timestamp();
    let saved = db.prepare("INSERT INTO privileged_access_logs
        (id, actor_user_id, actor_role, action, purpose, merchant_id, outlet_id, entity_id, grant_id, exported, created_at, integrity_mac)
        SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0, ?10, ?11
        WHERE EXISTS (
            SELECT 1 FROM platform_sessions ps JOIN platform_users u ON u.id = ps.platform_user_id
            WHERE ps.id = ?12 AND u.id = ?2 AND u.role = ?3 AND u.active = 1
              AND ps.revoked_at IS NULL AND unixepoch(ps.expires_at) > ?13
        ) AND (?4 NOT IN ('TRANSACTION_EXPLORER_VIEW','TRANSACTION_EXPLORER_DETAIL') OR ?3 <> 'support_agent' OR EXISTS (
            SELECT 1 FROM support_access_grants g
            WHERE g.id = ?9 AND g.support_user_id = ?2 AND g.merchant_id = ?6 AND g.revoked_at IS NULL
              AND g.read_only = 1 AND unixepoch(g.expires_at) > ?13
              AND (g.outlet_id IS NULL OR g.outlet_id = ?7)
        )) RETURNING id")
        .bind(&[d1_str(&entry.id), d1_str(&entry.actor_user_id), d1_str(&entry.actor_role),
            d1_str(action), d1_str(purpose), d1_opt_str(merchant_id), d1_opt_str(outlet_id),
            d1_opt_str(entity_id), d1_opt_str(grant_id), d1_str(&entry.created_at), d1_str(&signature),
            d1_str(&actor.jti), d1_i64(now)])?
        .first::<String>(Some("id")).await
        .map_err(|_| ApiFailure::internal("Akses dibatalkan karena pencatatan audit gagal"))?;
    saved.ok_or_else(|| ApiFailure::forbidden("Sesi atau izin akses telah berubah"))?;
    Ok(())
}

// ============================================================================
// Platform Overview, Controlled Support Access & Transaction Explorer
// ============================================================================

pub async fn get_platform_overview(
    env: &Env,
    actor: &PlatformSessionClaims,
) -> Result<serde_json::Value, ApiFailure> {
    if !actor.role.can_view_platform_overview() {
        return Err(ApiFailure::forbidden(
            "Peran Anda tidak diizinkan melihat ringkasan operasional platform",
        ));
    }

    #[derive(Deserialize, Default)]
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
    let mut c = Counts::default();
    for binding in crate::sharding::configured_shards(env) {
        let db = crate::sharding::open_shard(env, &binding)?;
        let part = db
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

        c.total_merchants += part.total_merchants;
        c.total_outlets += part.total_outlets;
        c.total_devices += part.total_devices;
        c.accepted_transactions += part.accepted_transactions;
        c.refunded_transactions += part.refunded_transactions;
        c.merchant_gmv_idr += part.merchant_gmv_idr;
        c.active_mcp_connections += part.active_mcp_connections;
        if binding == crate::sharding::PRIMARY_SHARD {
            c.published_content_items = part.published_content_items;
        }
    }
    Ok(serde_json::json!({
        "generated_at": now_utc_rfc3339(),
        "total_merchants": c.total_merchants,
        "total_outlets": c.total_outlets,
        "total_devices": c.total_devices,
        "accepted_transactions": c.accepted_transactions,
        "refunded_transactions": c.refunded_transactions,
        "merchant_gmv_idr": c.merchant_gmv_idr,
        "platform_subscription_revenue_idr": 0,
        "gmv_vs_revenue_notice": "merchant_gmv_idr adalah total penjualan milik merchant yang tersinkronisasi ke cloud, BUKAN pendapatan perusahaan New System POS.",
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
    audit_key: &AuditKeys<'_>,
    req: CreateSupportGrantRequest,
) -> Result<serde_json::Value, ApiFailure> {
    if !actor.role.can_manage_support_grants() {
        return Err(ApiFailure::forbidden(
            "Hanya Platform Owner/Admin yang dapat menerbitkan izin dukungan",
        ));
    }
    if req.purpose.trim().len() < 5 {
        return Err(ApiFailure::bad_request(
            "Alasan akses dukungan (purpose) wajib didokumentasikan",
        ));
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
        audit_key,
        "SUPPORT_GRANT_ISSUED",
        req.purpose.trim(),
        Some(&req.merchant_id),
        req.outlet_id.as_deref(),
        Some(&gid),
        Some(&gid),
    )
    .await?;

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
    audit_key: &AuditKeys<'_>,
    grant_id: &str,
) -> Result<(), ApiFailure> {
    if !actor.role.can_manage_support_grants() {
        return Err(ApiFailure::forbidden(
            "Tidak memiliki izin mencabut support grant",
        ));
    }
    let now = now_utc_rfc3339();
    db.prepare("UPDATE support_access_grants SET revoked_at = ?1 WHERE id = ?2")
        .bind(&[d1_str(&now), d1_str(grant_id)])?
        .run()
        .await?;
    record_admin_data_access(
        db,
        actor,
        audit_key,
        "SUPPORT_GRANT_REVOKED",
        "Revoke support session",
        None,
        None,
        Some(grant_id),
        Some(grant_id),
    )
    .await?;
    Ok(())
}

#[derive(Deserialize)]
struct SupportScope {
    id: String,
    outlet_id: Option<String>,
}

async fn verify_active_support_grant(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    merchant_id: &str,
    outlet_id: Option<&str>,
) -> Result<Option<SupportScope>, ApiFailure> {
    if !actor.role.can_inspect_transactions_with_grant() {
        return Err(ApiFailure::forbidden(
            "Peran Anda tidak diizinkan memeriksa transaksi usaha",
        ));
    }
    if !actor.role.requires_explicit_support_grant() {
        return Ok(None);
    }
    let grant = db
        .prepare(
            "SELECT id, outlet_id FROM support_access_grants
        WHERE support_user_id = ?1 AND merchant_id = ?2 AND revoked_at IS NULL AND read_only = 1
          AND unixepoch(expires_at) > ?3 AND (?4 IS NULL OR outlet_id IS NULL OR outlet_id = ?4)
        ORDER BY (outlet_id IS NOT NULL), created_at DESC LIMIT 1",
        )
        .bind(&[
            d1_str(&actor.platform_user_id),
            d1_str(merchant_id),
            d1_i64(Utc::now().timestamp()),
            d1_opt_str(outlet_id),
        ])?
        .first::<SupportScope>(None)
        .await?
        .ok_or_else(|| {
            ApiFailure::forbidden("Izin dukungan aktif untuk usaha dan cabang ini diperlukan")
        })?;
    Ok(Some(grant))
}

#[derive(Default)]
pub struct TransactionFilters {
    pub merchant_id: String,
    pub purpose: String,
    pub outlet_id: Option<String>,
    pub after: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub reference: Option<String>,
    pub product_id: Option<String>,
    pub category: Option<String>,
    pub payment_status: Option<String>,
    pub sync_status: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Deserialize, Serialize)]
struct ExplorerTransaction {
    id: String,
    receipt_number: String,
    outlet_id: String,
    device_id: String,
    status: String,
    payment_method: String,
    payment_verification: String,
    grand_total_idr: i64,
    subtotal_idr: i64,
    discount_idr: i64,
    tax_idr: i64,
    was_offline: i64,
    reconciliation_required: i64,
    note: Option<String>,
    client_created_at: String,
    accepted_at: String,
    outlet_seq: i64,
    cashier_email: String,
    timeline_json: String,
}

impl ExplorerTransaction {
    fn masked(&self) -> Result<serde_json::Value, ApiFailure> {
        let timeline: serde_json::Value = serde_json::from_str(&self.timeline_json)
            .map_err(|_| ApiFailure::internal("Riwayat audit transaksi tidak valid"))?;
        Ok(serde_json::json!({
            "id": self.id, "receipt_number": self.receipt_number, "outlet_id": self.outlet_id,
            "device_id": self.device_id, "cashier_email_masked": mask_email(&self.cashier_email),
            "status": self.status, "payment_method": self.payment_method,
            "payment_verification": self.payment_verification, "grand_total_idr": self.grand_total_idr,
            "subtotal_idr": self.subtotal_idr, "discount_idr": self.discount_idr, "tax_idr": self.tax_idr,
            "was_offline": self.was_offline == 1, "reconciliation_required": self.reconciliation_required == 1,
            "note_masked": self.note.as_ref().map(|_| "Catatan disembunyikan"), "client_created_at": self.client_created_at,
            "accepted_at": self.accepted_at, "outlet_seq": self.outlet_seq, "timeline": timeline
        }))
    }
}

fn normalize_timestamp(value: &str) -> Result<String, ApiFailure> {
    let dt = DateTime::parse_from_rfc3339(value)
        .map_err(|_| ApiFailure::bad_request("Waktu harus mengikuti format RFC 3339"))?;
    Ok(dt.with_timezone(&Utc).to_rfc3339())
}

pub async fn explore_merchant_transactions(
    env: &Env,
    db: &D1Database,
    actor: &PlatformSessionClaims,
    audit_key: &AuditKeys<'_>,
    filters: TransactionFilters,
    sale_id: Option<&str>,
) -> Result<serde_json::Value, ApiFailure> {
    let merchant_id = filters.merchant_id.trim();
    let purpose = filters.purpose.trim();
    if merchant_id.is_empty() || !(5..=240).contains(&purpose.chars().count()) {
        return Err(ApiFailure::bad_request(
            "Isi ID usaha dan alasan akses yang jelas (5–240 karakter)",
        ));
    }
    let from = filters
        .from
        .as_deref()
        .map(normalize_timestamp)
        .transpose()?;
    let to = filters.to.as_deref().map(normalize_timestamp).transpose()?;
    let sync_flag = match filters.sync_status.as_deref() {
        None => None,
        Some("CLOUD_CONFIRMED") => Some(0),
        Some("RECONCILIATION_REQUIRED") => Some(1),
        _ => return Err(ApiFailure::bad_request("Status sinkronisasi tidak valid")),
    };
    let (cursor_time, cursor_id) = if let Some(cursor) = &filters.after {
        let (time, id) = cursor
            .split_once('|')
            .ok_or_else(|| ApiFailure::bad_request("Kursor transaksi tidak valid"))?;
        (Some(normalize_timestamp(time)?), Some(id))
    } else {
        (None, None)
    };
    let scope =
        verify_active_support_grant(db, actor, merchant_id, filters.outlet_id.as_deref()).await?;
    let outlet_id = filters
        .outlet_id
        .as_deref()
        .or_else(|| scope.as_ref().and_then(|grant| grant.outlet_id.as_deref()));
    let grant_id = scope.as_ref().map(|grant| grant.id.as_str());
    let limit = if sale_id.is_some() {
        1
    } else {
        filters.limit.unwrap_or(25).clamp(1, 50)
    };
    // Authorization and signed audit logs stay on the control plane.
    let binding = db
        .prepare("SELECT shard_binding FROM tenant_shard_registry WHERE merchant_id = ?1")
        .bind(&[d1_str(merchant_id)])?
        .first::<String>(Some("shard_binding"))
        .await?
        .unwrap_or_else(|| crate::sharding::PRIMARY_SHARD.to_owned());
    let sales_db = crate::sharding::open_shard(env, &binding)?;
    let mut rows = sales_db.prepare("SELECT t.id, t.receipt_number, t.outlet_id, t.device_id, t.status,
        t.payment_method, t.payment_verification, t.grand_total_idr, t.subtotal_idr, t.discount_idr,
        t.tax_idr, t.was_offline, t.reconciliation_required, t.note, t.client_created_at, t.accepted_at,
        t.outlet_seq, u.email AS cashier_email,
        (SELECT json_group_array(json_object('id', a.id, 'action', a.action, 'timestamp', a.created_at,
                                            'source', 'audit_events') ORDER BY a.created_at, a.id)
         FROM audit_events a WHERE a.merchant_id = t.merchant_id AND a.outlet_id = t.outlet_id
          AND a.entity_type = 'sale' AND a.entity_id = t.id) AS timeline_json
        FROM sales_transactions t JOIN users u ON u.id = t.cashier_user_id
        WHERE t.merchant_id = ?1 AND (?2 IS NULL OR t.outlet_id = ?2)
          AND (?3 IS NULL OR t.id = ?3) AND (?4 IS NULL OR t.accepted_at >= ?4)
          AND (?5 IS NULL OR t.accepted_at < ?5)
          AND (?6 IS NULL OR (t.accepted_at, t.id) < (?6, ?7))
          AND (?8 IS NULL OR t.id = ?8 OR t.receipt_number = ?8)
          AND (?9 IS NULL OR t.payment_verification = ?9)
          AND (?10 IS NULL OR t.reconciliation_required = ?10)
          AND ((?11 IS NULL AND ?12 IS NULL) OR EXISTS (
            SELECT 1 FROM sales_transaction_items i JOIN products p ON p.id = i.product_id
            WHERE i.merchant_id = t.merchant_id AND i.transaction_id = t.id
              AND (?11 IS NULL OR i.product_id = ?11) AND (?12 IS NULL OR p.category = ?12)
          ))
        ORDER BY t.accepted_at DESC, t.id DESC LIMIT ?13")
        .bind(&[
            d1_str(merchant_id), d1_opt_str(outlet_id), d1_opt_str(sale_id), d1_opt_str(from.as_deref()),
            d1_opt_str(to.as_deref()), d1_opt_str(cursor_time.as_deref()), d1_opt_str(cursor_id),
            d1_opt_str(filters.reference.as_deref()), d1_opt_str(filters.payment_status.as_deref()),
            sync_flag.map(d1_i64).unwrap_or(JsValue::NULL), d1_opt_str(filters.product_id.as_deref()),
            d1_opt_str(filters.category.as_deref()), d1_i64(limit + 1),
        ])?.all().await?.results::<ExplorerTransaction>()?;

    if let Some(sale_id) = sale_id {
        let sale = rows.first().ok_or_else(|| {
            ApiFailure::not_found("Transaksi tidak ditemukan untuk lingkup akses ini")
        })?;
        let detail = sales_db.batch(vec![
            sales_db.prepare("SELECT product_id, sku, product_name, unit, quantity_milli, unit_price_idr,
                discount_idr, line_total_idr FROM sales_transaction_items
                WHERE merchant_id = ?1 AND transaction_id = ?2 ORDER BY id")
                .bind(&[d1_str(merchant_id), d1_str(sale_id)])?,
            sales_db.prepare("SELECT id, method, verification_state, amount_idr, created_at FROM payments
                WHERE merchant_id = ?1 AND outlet_id = ?2 AND transaction_id = ?3 ORDER BY created_at, id")
                .bind(&[d1_str(merchant_id), d1_str(&sale.outlet_id), d1_str(sale_id)])?,
            sales_db.prepare("SELECT id, movement_type, product_id, quantity_delta_milli, created_at
                FROM inventory_movements WHERE merchant_id = ?1 AND outlet_id = ?2 AND reference_id = ?3 ORDER BY created_at, id")
                .bind(&[d1_str(merchant_id), d1_str(&sale.outlet_id), d1_str(sale_id)])?,
            sales_db.prepare("SELECT id, entry_type, reference_id, created_at FROM journal_entries
                WHERE merchant_id = ?1 AND outlet_id = ?2 AND reference_id = ?3 ORDER BY created_at, id")
                .bind(&[d1_str(merchant_id), d1_str(&sale.outlet_id), d1_str(sale_id)])?,
            sales_db.prepare("SELECT id, severity, category, status, created_at FROM risk_incidents
                WHERE merchant_id = ?1 AND outlet_id = ?2 AND reference_id = ?3 ORDER BY created_at, id")
                .bind(&[d1_str(merchant_id), d1_str(&sale.outlet_id), d1_str(sale_id)])?,
        ]).await?;
        let response = serde_json::json!({
            "merchant_id": merchant_id, "support_grant_id": grant_id, "audited": true,
            "transaction": sale.masked()?, "items": detail[0].results::<serde_json::Value>()?,
            "payments": detail[1].results::<serde_json::Value>()?,
            "inventory_references": detail[2].results::<serde_json::Value>()?,
            "journal_references": detail[3].results::<serde_json::Value>()?,
            "risk_indicators": detail[4].results::<serde_json::Value>()?,
        });
        record_admin_data_access(
            db,
            actor,
            audit_key,
            "TRANSACTION_EXPLORER_DETAIL",
            purpose,
            Some(merchant_id),
            Some(&sale.outlet_id),
            Some(sale_id),
            grant_id,
        )
        .await?;
        return Ok(response);
    }

    let more = rows.len() > limit as usize;
    rows.truncate(limit as usize);
    let next_cursor = rows
        .last()
        .filter(|_| more)
        .map(|row| format!("{}|{}", row.accepted_at, row.id));
    let transactions = rows
        .iter()
        .map(ExplorerTransaction::masked)
        .collect::<Result<Vec<_>, _>>()?;
    record_admin_data_access(
        db,
        actor,
        audit_key,
        "TRANSACTION_EXPLORER_VIEW",
        purpose,
        Some(merchant_id),
        outlet_id,
        None,
        grant_id,
    )
    .await?;
    Ok(serde_json::json!({
        "merchant_id": merchant_id, "support_grant_id": grant_id, "audited": true,
        "offline_limitation": "Hanya menampilkan transaksi yang sudah tersinkronisasi ke cloud.",
        "transactions": transactions, "next_cursor": next_cursor
    }))
}

pub async fn list_privileged_audit_logs(
    db: &D1Database,
    actor: &PlatformSessionClaims,
    audit_key: &AuditKeys<'_>,
) -> Result<serde_json::Value, ApiFailure> {
    if !matches!(
        actor.role,
        PlatformRole::PlatformOwner | PlatformRole::PlatformAdmin | PlatformRole::SecurityAnalyst
    ) {
        return Err(ApiFailure::forbidden(
            "Tidak memiliki akses melihat log audit privilese",
        ));
    }
    #[derive(Deserialize)]
    struct StoredAudit {
        #[serde(flatten)]
        entry: AccessAudit,
        integrity_mac: Option<String>,
    }
    let rows = db
        .prepare(
            "SELECT id, actor_user_id, actor_role, action, purpose, merchant_id, outlet_id,
        entity_id, grant_id, exported, created_at, integrity_mac
        FROM privileged_access_logs ORDER BY created_at DESC LIMIT 100",
        )
        .all()
        .await?
        .results::<StoredAudit>()?;
    let logs = rows
        .into_iter()
        .map(|row| {
            let state = if let Some(stored) = row.integrity_mac {
                if audit_key.verified(&row.entry, &stored)? {
                    "verified"
                } else {
                    "failed"
                }
            } else {
                "legacy_unsigned"
            };
            let mut entry = serde_json::to_value(row.entry)
                .map_err(|_| ApiFailure::internal("Log audit tidak valid"))?;
            entry["integrity"] = serde_json::Value::String(state.into());
            Ok(entry)
        })
        .collect::<Result<Vec<_>, ApiFailure>>()?;
    Ok(serde_json::json!({ "logs": logs }))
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
        return Err(ApiFailure::forbidden(
            "Peran Anda tidak diizinkan menjalankan klasifikasi produk",
        ));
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
    env: &Env,
    actor: &PlatformSessionClaims,
) -> Result<MarketIntelligenceSummary, ApiFailure> {
    if !actor.role.can_view_market_intelligence() {
        return Err(ApiFailure::forbidden(
            "Peran Anda tidak memiliki akses ke Market Intelligence",
        ));
    }
    let mut samples = Vec::new();
    for binding in crate::sharding::configured_shards(env) {
        let shard = crate::sharding::open_shard(env, &binding)?;
        samples.extend(load_eligible_samples(&shard).await?);
    }
    Ok(aggregate_market_sales(
        &samples,
        DEFAULT_MIN_COHORT_MERCHANTS,
    ))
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

pub fn can_list_clients(role: PlatformRole) -> bool {
    matches!(
        role,
        PlatformRole::PlatformOwner | PlatformRole::PlatformAdmin
    )
}

pub async fn clients(
    env: &Env,
    actor: &PlatformSessionClaims,
) -> Result<serde_json::Value, ApiFailure> {
    if !can_list_clients(actor.role) {
        return Err(ApiFailure::forbidden(
            "Direktori klien hanya untuk pemilik dan admin platform",
        ));
    }
    #[derive(Serialize, Deserialize)]
    struct Client {
        id: String,
        name: String,
        sector: String,
        created_at: String,
        outlets: i64,
        devices: i64,
        primary: i64,
    }
    let mut rows = Vec::new();
    for binding in crate::sharding::configured_shards(env) {
        let db = crate::sharding::open_shard(env, &binding)?;
        let result = db.prepare("SELECT m.id, m.name, m.sector, m.created_at,
            (SELECT COUNT(*) FROM outlets o WHERE o.merchant_id=m.id) AS outlets,
            (SELECT COUNT(*) FROM devices d WHERE d.merchant_id=m.id AND d.revoked_at IS NULL) AS devices,
            ?1 AS [primary] FROM merchants m")
            .bind(&[JsValue::from_f64(if binding == crate::sharding::PRIMARY_SHARD {1.0} else {0.0})])?
            .all().await?;
        rows.extend(result.results::<Client>()?);
    }
    rows.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(serde_json::json!({"clients": rows}))
}
