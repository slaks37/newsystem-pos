//! Authoritative Cloudflare D1 persistence layer using atomic `db.batch(...)` commits,
//! strict tenant-scoped SQL, idempotent write guards, and live ledger reconciliation queries.

use std::collections::HashMap;

use chrono::{Duration, Utc};
use newsystem_pos_domain::{
    expense_text, price_cash_sale, validate_create_product, CatalogItemSnapshot, DomainError,
};
use newsystem_pos_finance::{
    build_opening_stock_journal, build_refund_journal, build_sale_journal,
    build_stock_adjustment_journal, default_chart_of_accounts, BalancedJournal,
};
use newsystem_pos_inventory::{evaluate_stock_deduction, MovementType, ValidatedMovement};
use newsystem_pos_security::{sign_session_token, SessionClaims};
use newsystem_pos_shared_types::{
    new_uuid_v7, now_utc_rfc3339, AccountBalanceDto, AuthContextDto, BankTender, CatalogResponse,
    CreateProductRequest, CreateStaffDeviceRequest, FinancialReportSummaryDto,
    InventoryMovementDto, JournalEntryDto, JournalLineDto, LoginRequest, MoneyIdr,
    NegativeStockPolicy, OfflineTxState, PaymentMethod, PaymentVerificationState, Permission,
    ProductDto, ProductStockSnapshot, PushCashSaleCommand, PushSaleResponse, QuantityMilli,
    RefundSaleRequest, RefundSaleResponse, RegisterMerchantRequest, Role, SaleItemReceiptDto,
    SaleTransactionDto, SectorCode, StockAdjustmentRequest, SyncEventEnvelope, SyncPullResponse,
};
use serde::Deserialize;
use wasm_bindgen::JsValue;
use worker::D1Database;

use crate::{
    cashier_shifts::{payment_entry, validate_shift_id, DrawerPayment},
    crypto::{hash_password_edge, verify_password_edge},
};

const MAX_SAFE_JS_INT: i64 = 9_007_199_254_740_991;

#[derive(Debug)]
pub struct ApiFailure {
    pub status: u16,
    pub code: &'static str,
    pub message: String,
}

impl ApiFailure {
    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self {
            status: 400,
            code: "BAD_REQUEST",
            message: msg.into(),
        }
    }
    pub fn unauthorized(msg: impl Into<String>) -> Self {
        Self {
            status: 401,
            code: "UNAUTHORIZED",
            message: msg.into(),
        }
    }
    pub fn forbidden(msg: impl Into<String>) -> Self {
        Self {
            status: 403,
            code: "FORBIDDEN",
            message: msg.into(),
        }
    }
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self {
            status: 404,
            code: "NOT_FOUND",
            message: msg.into(),
        }
    }
    pub fn conflict(msg: impl Into<String>) -> Self {
        Self {
            status: 409,
            code: "CONFLICT",
            message: msg.into(),
        }
    }
    fn sync_busy() -> Self {
        Self {
            status: 503,
            code: "OUTLET_SYNC_BUSY",
            message: "Outlet sedang menyimpan transaksi lain. Ulangi dengan kunci yang sama."
                .into(),
        }
    }
    pub fn internal(msg: impl Into<String>) -> Self {
        Self {
            status: 500,
            code: "INTERNAL_ERROR",
            message: msg.into(),
        }
    }
}

impl From<worker::Error> for ApiFailure {
    fn from(err: worker::Error) -> Self {
        ApiFailure::internal(format!("database error: {err}"))
    }
}

impl From<DomainError> for ApiFailure {
    fn from(err: DomainError) -> Self {
        match err {
            DomainError::Forbidden(m) => ApiFailure::forbidden(m),
            DomainError::ProductNotFound(m) => {
                ApiFailure::not_found(format!("Product not found: {m}"))
            }
            other => ApiFailure::bad_request(other.to_string()),
        }
    }
}

/// Convert `i64` safely to D1 JS number (D1 rejects JS BigInt; ±2^53-1 is exact in IEEE-754 f64).
pub(crate) fn d1_i64(v: i64) -> Result<JsValue, ApiFailure> {
    if v.unsigned_abs() > MAX_SAFE_JS_INT as u64 {
        return Err(ApiFailure::bad_request("Integer exceeds safe D1 range"));
    }
    Ok(JsValue::from_f64(v as f64))
}

pub(crate) fn d1_str(s: &str) -> JsValue {
    JsValue::from_str(s)
}

pub(crate) fn d1_opt_str(opt: Option<&str>) -> JsValue {
    match opt {
        Some(s) => JsValue::from_str(s),
        None => JsValue::NULL,
    }
}

pub(crate) fn append_journal_stmts(
    db: &D1Database,
    stmts: &mut Vec<worker::D1PreparedStatement>,
    journal_id: &str,
    merchant_id: &str,
    outlet_id: &str,
    journal: &BalancedJournal,
    created_at: &str,
) -> Result<(), ApiFailure> {
    stmts.push(
        db.prepare(
            "INSERT INTO journal_entries (id, merchant_id, outlet_id, entry_type, reference_id, description, total_debit_idr, total_credit_idr, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )
        .bind(&[
            d1_str(journal_id),
            d1_str(merchant_id),
            d1_str(outlet_id),
            d1_str(&journal.entry_type),
            d1_str(&journal.reference_id),
            d1_str(&journal.description),
            d1_i64(journal.total_debit_idr.0)?,
            d1_i64(journal.total_credit_idr.0)?,
            d1_str(created_at),
        ])?,
    );

    for line in &journal.lines {
        let line_id = new_uuid_v7();
        stmts.push(
            db.prepare(
                "INSERT INTO journal_lines (id, merchant_id, outlet_id, journal_entry_id, account_code, debit_idr, credit_idr) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )
            .bind(&[
                d1_str(&line_id),
                d1_str(merchant_id),
                d1_str(outlet_id),
                d1_str(journal_id),
                d1_str(&line.account_code),
                d1_i64(line.debit_idr.0)?,
                d1_i64(line.credit_idr.0)?,
            ])?,
        );
    }
    Ok(())
}

// ---- Query Row Deserialization Helpers ----

#[derive(Deserialize)]
struct IdRow {
    #[allow(dead_code)]
    id: String,
}

#[derive(Deserialize)]
struct SeqRow {
    last_seq: i64,
}

#[derive(Deserialize)]
struct IdemRow {
    response_json: String,
    #[serde(default)]
    command_type: Option<String>,
}

#[derive(Deserialize)]
struct UserAuthRow {
    id: String,
    merchant_id: String,
    outlet_id: String,
    name: String,
    password_hash: String,
    role: String,
    active: i64,
    merchant_name: String,
    sector: String,
    currency: String,
    timezone: String,
    outlet_name: String,
    last_seq: i64,
}

#[derive(Deserialize)]
struct SessionCheckRow {
    revoked_at: Option<String>,
    user_active: i64,
    role: String,
    device_revoked_at: Option<String>,
}

#[derive(Deserialize)]
struct ProductDbRow {
    #[serde(default)]
    has_photo: i64,
    is_service: i64,
    id: String,
    merchant_id: String,
    outlet_id: String,
    sku: String,
    barcode: Option<String>,
    name: String,
    category: String,
    brand: Option<String>,
    item_code: Option<String>,
    unit: String,
    price_idr: i64,
    cost_idr: i64,
    stock_milli: i64,
    min_stock_milli: i64,
    active: i64,
    version: i64,
    updated_at: String,
}

impl From<ProductDbRow> for ProductDto {
    fn from(r: ProductDbRow) -> Self {
        Self {
            has_photo: r.has_photo == 1,
            id: r.id,
            merchant_id: r.merchant_id,
            outlet_id: r.outlet_id,
            sku: r.sku,
            barcode: r.barcode,
            name: r.name,
            is_service: r.is_service == 1,
            category: r.category,
            brand: r.brand,
            item_code: r.item_code,
            unit: r.unit,
            price_idr: r.price_idr,
            cost_idr: r.cost_idr,
            stock_milli: r.stock_milli,
            min_stock_milli: r.min_stock_milli,
            active: r.active == 1,
            version: r.version,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Deserialize)]
struct OutletPolicyRow {
    negative_stock_policy: String,
    receipt_counter: i64,
    last_seq: i64,
}

#[derive(Deserialize)]
struct EventDbRow {
    event_id: String,
    outlet_seq: i64,
    merchant_id: String,
    outlet_id: String,
    device_id: String,
    actor_id: String,
    event_type: String,
    schema_version: i32,
    entity_id: String,
    entity_version: i64,
    client_timestamp: String,
    accepted_at: String,
    idempotency_key: String,
    payload_json: String,
}

// ============================================================================
// Authentication & Session Operations
// ============================================================================

pub async fn register_merchant(
    db: &D1Database,
    req: RegisterMerchantRequest,
    token_secret: &[u8],
    shard_binding: &str,
) -> Result<AuthContextDto, ApiFailure> {
    let email = req.email.trim().to_lowercase();
    if req.merchant_name.trim().is_empty()
        || req.outlet_name.trim().is_empty()
        || req.owner_name.trim().is_empty()
        || !email.contains('@')
        || req.device_name.trim().is_empty()
    {
        return Err(ApiFailure::bad_request(
            "Merchant, outlet, owner name, valid email, and device name are required",
        ));
    }

    let existing = db
        .prepare("SELECT id FROM users WHERE email = ?1 LIMIT 1")
        .bind(&[d1_str(&email)])?
        .first::<IdRow>(None)
        .await?;
    if existing.is_some() {
        return Err(ApiFailure::conflict("Email sudah terdaftar"));
    }

    let password_hash = hash_password_edge(&req.password)
        .await
        .map_err(ApiFailure::bad_request)?;

    let now_dt = Utc::now();
    let now = now_dt.to_rfc3339();
    let expires_dt = now_dt + Duration::days(7);
    let offline_dt = now_dt + Duration::hours(72);

    let merchant_id = new_uuid_v7();
    let outlet_id = new_uuid_v7();
    let user_id = new_uuid_v7();
    let device_id = new_uuid_v7();
    let session_id = new_uuid_v7();
    let audit_id = new_uuid_v7();
    let timezone = if req.timezone.trim().is_empty() {
        "Asia/Jakarta".to_string()
    } else {
        req.timezone.trim().to_string()
    };

    let mut stmts = Vec::with_capacity(20);
    stmts.push(
        db.prepare(
            "INSERT INTO merchants (id, name, sector, currency, timezone, negative_stock_policy, created_at, retail_format) \
             VALUES (?1, ?2, ?3, 'IDR', ?4, 'ALLOW_WITH_RECONCILIATION', ?5, ?6)",
        )
        .bind(&[
            d1_str(&merchant_id),
            d1_str(req.merchant_name.trim()),
            d1_str(if req.sector == SectorCode::Minimarket { "retail" } else { req.sector.as_str() }),
            d1_str(&timezone),
            d1_str(&now),
            d1_opt_str((req.sector == SectorCode::Minimarket).then_some("minimarket")),
        ])?,
    );
    stmts.push(
        db.prepare(
            "INSERT INTO outlets (id, merchant_id, name, receipt_counter, created_at) \
             VALUES (?1, ?2, ?3, 0, ?4)",
        )
        .bind(&[
            d1_str(&outlet_id),
            d1_str(&merchant_id),
            d1_str(req.outlet_name.trim()),
            d1_str(&now),
        ])?,
    );
    stmts.push(
        db.prepare(
            "INSERT INTO outlet_sync_state (outlet_id, merchant_id, last_seq, updated_at) \
             VALUES (?1, ?2, 0, ?3)",
        )
        .bind(&[d1_str(&outlet_id), d1_str(&merchant_id), d1_str(&now)])?,
    );
    stmts.push(
        db.prepare(
            "INSERT INTO users (id, merchant_id, outlet_id, name, email, password_hash, role, active, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'owner', 1, ?7)",
        )
        .bind(&[
            d1_str(&user_id),
            d1_str(&merchant_id),
            d1_str(&outlet_id),
            d1_str(req.owner_name.trim()),
            d1_str(&email),
            d1_str(&password_hash),
            d1_str(&now),
        ])?,
    );
    stmts.push(
        db.prepare(
            "INSERT INTO devices (id, merchant_id, outlet_id, user_id, device_name, last_seen_at, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        )
        .bind(&[
            d1_str(&device_id),
            d1_str(&merchant_id),
            d1_str(&outlet_id),
            d1_str(&user_id),
            d1_str(req.device_name.trim()),
            d1_str(&now),
        ])?,
    );
    stmts.push(
        db.prepare(
            "INSERT INTO sessions (id, merchant_id, outlet_id, user_id, device_id, expires_at, offline_valid_until, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )
        .bind(&[
            d1_str(&session_id),
            d1_str(&merchant_id),
            d1_str(&outlet_id),
            d1_str(&user_id),
            d1_str(&device_id),
            d1_str(&expires_dt.to_rfc3339()),
            d1_str(&offline_dt.to_rfc3339()),
            d1_str(&now),
        ])?,
    );

    // Seed authoritative double-entry Chart of Accounts
    for acct in default_chart_of_accounts() {
        let acct_id = new_uuid_v7();
        stmts.push(
            db.prepare(
                "INSERT INTO accounts (id, merchant_id, code, name, category, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )
            .bind(&[
                d1_str(&acct_id),
                d1_str(&merchant_id),
                d1_str(acct.code),
                d1_str(acct.name),
                d1_str(acct.category.as_str()),
                d1_str(&now),
            ])?,
        );
    }

    stmts.push(
        db.prepare(
            "INSERT INTO audit_events (id, merchant_id, outlet_id, actor_user_id, device_id, action, entity_type, entity_id, details_json, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, 'MERCHANT_REGISTERED', 'merchant', ?2, ?6, ?7)",
        )
        .bind(&[
            d1_str(&audit_id),
            d1_str(&merchant_id),
            d1_str(&outlet_id),
            d1_str(&user_id),
            d1_str(&device_id),
            d1_str(&serde_json::json!({"sector": req.sector.as_str()}).to_string()),
            d1_str(&now),
        ])?,
    );

    db.batch(stmts).await?;

    let claims = SessionClaims {
        jti: session_id,
        merchant_id: merchant_id.clone(),
        outlet_id: outlet_id.clone(),
        user_id: user_id.clone(),
        device_id: device_id.clone(),
        role: Role::Owner,
        iat: now_dt.timestamp(),
        exp: expires_dt.timestamp(),
        offline_valid_until: offline_dt.timestamp(),
        shard: (shard_binding != "DB").then(|| shard_binding.to_string()),
    };
    let token = sign_session_token(&claims, token_secret)
        .map_err(|e| ApiFailure::internal(e.to_string()))?;

    Ok(AuthContextDto {
        token,
        expires_at: expires_dt.to_rfc3339(),
        offline_valid_until: offline_dt.to_rfc3339(),
        merchant_id,
        merchant_name: req.merchant_name.trim().to_string(),
        outlet_id,
        outlet_name: req.outlet_name.trim().to_string(),
        sector: req.sector,
        currency: "IDR".into(),
        timezone,
        user_id,
        user_name: req.owner_name.trim().to_string(),
        role: Role::Owner,
        device_id,
        device_name: req.device_name.trim().to_string(),
        latest_outlet_seq: 0,
    })
}

pub async fn login_user(
    db: &D1Database,
    req: LoginRequest,
    token_secret: &[u8],
    shard_binding: &str,
) -> Result<AuthContextDto, ApiFailure> {
    let email = req.email.trim().to_lowercase();
    let row = db
        .prepare(
            "SELECT u.id, u.merchant_id, u.outlet_id, u.name, u.password_hash, u.role, u.active, \
                    m.name AS merchant_name, COALESCE(m.retail_format,m.sector) AS sector, m.currency, m.timezone, \
                    o.name AS outlet_name, COALESCE(s.last_seq, 0) AS last_seq \
             FROM users u \
             JOIN merchants m ON m.id = u.merchant_id \
             JOIN outlets o ON o.id = u.outlet_id \
             LEFT JOIN outlet_sync_state s ON s.outlet_id = u.outlet_id \
             WHERE u.email = ?1 LIMIT 1",
        )
        .bind(&[d1_str(&email)])?
        .first::<UserAuthRow>(None)
        .await?
        .ok_or_else(|| ApiFailure::unauthorized("Email atau kata sandi salah"))?;

    if row.active != 1 {
        return Err(ApiFailure::forbidden("Akun karyawan dinonaktifkan"));
    }

    let ok = verify_password_edge(&req.password, &row.password_hash)
        .await
        .map_err(|_| ApiFailure::unauthorized("Email atau kata sandi salah"))?;
    if !ok {
        return Err(ApiFailure::unauthorized("Email atau kata sandi salah"));
    }

    let role = Role::parse(&row.role).ok_or_else(|| ApiFailure::internal("Unknown stored role"))?;
    let sector = SectorCode::parse(&row.sector)
        .ok_or_else(|| ApiFailure::internal("Unknown stored sector"))?;

    let now_dt = Utc::now();
    let now = now_dt.to_rfc3339();
    let expires_dt = now_dt + Duration::days(7);
    let offline_dt = now_dt + Duration::hours(72);

    let device_id = new_uuid_v7();
    let session_id = new_uuid_v7();
    let device_name = if req.device_name.trim().is_empty() {
        "Perangkat Kasir".to_string()
    } else {
        req.device_name.trim().to_string()
    };

    db.batch(vec![
        db.prepare(
            "INSERT INTO devices (id, merchant_id, outlet_id, user_id, device_name, last_seen_at, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        )
        .bind(&[
            d1_str(&device_id),
            d1_str(&row.merchant_id),
            d1_str(&row.outlet_id),
            d1_str(&row.id),
            d1_str(&device_name),
            d1_str(&now),
        ])?,
        db.prepare(
            "INSERT INTO sessions (id, merchant_id, outlet_id, user_id, device_id, expires_at, offline_valid_until, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )
        .bind(&[
            d1_str(&session_id),
            d1_str(&row.merchant_id),
            d1_str(&row.outlet_id),
            d1_str(&row.id),
            d1_str(&device_id),
            d1_str(&expires_dt.to_rfc3339()),
            d1_str(&offline_dt.to_rfc3339()),
            d1_str(&now),
        ])?,
    ])
    .await?;

    let claims = SessionClaims {
        jti: session_id,
        merchant_id: row.merchant_id.clone(),
        outlet_id: row.outlet_id.clone(),
        user_id: row.id.clone(),
        device_id: device_id.clone(),
        role,
        iat: now_dt.timestamp(),
        exp: expires_dt.timestamp(),
        offline_valid_until: offline_dt.timestamp(),
        shard: (shard_binding != "DB").then(|| shard_binding.to_string()),
    };
    let token = sign_session_token(&claims, token_secret)
        .map_err(|e| ApiFailure::internal(e.to_string()))?;

    Ok(AuthContextDto {
        token,
        expires_at: expires_dt.to_rfc3339(),
        offline_valid_until: offline_dt.to_rfc3339(),
        merchant_id: row.merchant_id,
        merchant_name: row.merchant_name,
        outlet_id: row.outlet_id,
        outlet_name: row.outlet_name,
        sector,
        currency: row.currency,
        timezone: row.timezone,
        user_id: row.id,
        user_name: row.name,
        role,
        device_id,
        device_name,
        latest_outlet_seq: row.last_seq,
    })
}

pub async fn create_staff_device(
    db: &D1Database,
    claims: &SessionClaims,
    req: CreateStaffDeviceRequest,
    token_secret: &[u8],
) -> Result<AuthContextDto, ApiFailure> {
    let email = req.email.trim().to_lowercase();
    if req.name.trim().is_empty() || !email.contains('@') || req.device_name.trim().is_empty() {
        return Err(ApiFailure::bad_request(
            "Name, valid email, and device_name are required",
        ));
    }

    let outlet_id = req.outlet_id.as_deref().unwrap_or(&claims.outlet_id);
    let other_outlet = outlet_id != claims.outlet_id;
    if other_outlet && claims.role != Role::Owner {
        return Err(ApiFailure::forbidden(
            "Hanya pemilik dapat menempatkan staf di outlet lain",
        ));
    }
    let allowed_role = match claims.role {
        Role::Owner => !other_outlet || req.role != Role::Owner,
        Role::Admin => req.role != Role::Owner,
        Role::OutletManager => !matches!(req.role, Role::Owner | Role::Admin | Role::Finance),
        _ => false,
    };
    if !allowed_role {
        return Err(ApiFailure::forbidden(
            "Peran staf berada di luar wewenang Anda",
        ));
    }

    #[derive(Deserialize)]
    struct OrgInfo {
        merchant_name: String,
        sector: String,
        currency: String,
        timezone: String,
        outlet_name: String,
        last_seq: i64,
    }
    let org = db
        .prepare(
            "SELECT m.name AS merchant_name, COALESCE(m.retail_format,m.sector) AS sector, m.currency, m.timezone, o.name AS outlet_name, COALESCE(s.last_seq, 0) AS last_seq \
             FROM merchants m JOIN outlets o ON o.merchant_id = m.id \
             LEFT JOIN outlet_sync_state s ON s.outlet_id = o.id \
             WHERE m.id = ?1 AND o.id = ?2 LIMIT 1",
        )
        .bind(&[d1_str(&claims.merchant_id), d1_str(outlet_id)])?
        .first::<OrgInfo>(None)
        .await?
        .ok_or_else(|| ApiFailure::not_found("Outlet not found"))?;

    let existing = db
        .prepare("SELECT id FROM users WHERE email = ?1 LIMIT 1")
        .bind(&[d1_str(&email)])?
        .first::<IdRow>(None)
        .await?;
    if existing.is_some() {
        return Err(ApiFailure::conflict("Email sudah digunakan"));
    }

    let password_hash = hash_password_edge(&req.password)
        .await
        .map_err(ApiFailure::bad_request)?;
    let now_dt = Utc::now();
    let now = now_dt.to_rfc3339();
    let expires_dt = now_dt + Duration::days(7);
    let offline_dt = now_dt + Duration::hours(72);

    let user_id = new_uuid_v7();
    let device_id = new_uuid_v7();
    let session_id = new_uuid_v7();

    db.batch(vec![
        db.prepare(
            "INSERT INTO users (id, merchant_id, outlet_id, name, email, password_hash, role, active, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8)",
        )
        .bind(&[
            d1_str(&user_id),
            d1_str(&claims.merchant_id),
            d1_str(outlet_id),
            d1_str(req.name.trim()),
            d1_str(&email),
            d1_str(&password_hash),
            d1_str(req.role.as_str()),
            d1_str(&now),
        ])?,
        db.prepare(
            "INSERT INTO devices (id, merchant_id, outlet_id, user_id, device_name, last_seen_at, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        )
        .bind(&[
            d1_str(&device_id),
            d1_str(&claims.merchant_id),
            d1_str(outlet_id),
            d1_str(&user_id),
            d1_str(req.device_name.trim()),
            d1_str(&now),
        ])?,
        db.prepare(
            "INSERT INTO sessions (id, merchant_id, outlet_id, user_id, device_id, expires_at, offline_valid_until, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )
        .bind(&[
            d1_str(&session_id),
            d1_str(&claims.merchant_id),
            d1_str(outlet_id),
            d1_str(&user_id),
            d1_str(&device_id),
            d1_str(&expires_dt.to_rfc3339()),
            d1_str(&offline_dt.to_rfc3339()),
            d1_str(&now),
        ])?,
    ])
    .await?;

    let sector = SectorCode::parse(&org.sector).unwrap_or(SectorCode::Retail);
    let new_claims = SessionClaims {
        jti: session_id,
        merchant_id: claims.merchant_id.clone(),
        outlet_id: outlet_id.to_owned(),
        user_id: user_id.clone(),
        device_id: device_id.clone(),
        role: req.role,
        iat: now_dt.timestamp(),
        exp: expires_dt.timestamp(),
        offline_valid_until: offline_dt.timestamp(),
        shard: claims.shard.clone(),
    };
    let token = sign_session_token(&new_claims, token_secret)
        .map_err(|e| ApiFailure::internal(e.to_string()))?;

    Ok(AuthContextDto {
        token,
        expires_at: expires_dt.to_rfc3339(),
        offline_valid_until: offline_dt.to_rfc3339(),
        merchant_id: claims.merchant_id.clone(),
        merchant_name: org.merchant_name,
        outlet_id: outlet_id.to_owned(),
        outlet_name: org.outlet_name,
        sector,
        currency: org.currency,
        timezone: org.timezone,
        user_id,
        user_name: req.name.trim().to_string(),
        role: req.role,
        device_id,
        device_name: req.device_name.trim().to_string(),
        latest_outlet_seq: org.last_seq,
    })
}

pub async fn verify_active_session(
    db: &D1Database,
    claims: &SessionClaims,
) -> Result<(), ApiFailure> {
    let row = db
        .prepare(
            "SELECT s.revoked_at, u.active AS user_active, u.role, d.revoked_at AS device_revoked_at \
             FROM sessions s \
             JOIN users u ON u.id = s.user_id AND u.merchant_id = s.merchant_id AND u.outlet_id = s.outlet_id \
             JOIN devices d ON d.id = s.device_id AND d.merchant_id = s.merchant_id AND d.outlet_id = s.outlet_id \
             WHERE s.id = ?1 AND s.merchant_id = ?2 AND s.outlet_id = ?3 \
               AND s.user_id = ?4 AND s.device_id = ?5 AND unixepoch(s.expires_at) > ?6 LIMIT 1",
        )
        .bind(&[
            d1_str(&claims.jti),
            d1_str(&claims.merchant_id),
            d1_str(&claims.outlet_id),
            d1_str(&claims.user_id),
            d1_str(&claims.device_id),
            d1_i64(chrono::Utc::now().timestamp())?,
        ])?
        .first::<SessionCheckRow>(None)
        .await?
        .ok_or_else(|| ApiFailure::unauthorized("Sesi tidak ditemukan atau kedaluwarsa"))?;

    if row.revoked_at.is_some()
        || row.device_revoked_at.is_some()
        || row.user_active != 1
        || row.role != claims.role.as_str()
    {
        return Err(ApiFailure::unauthorized(
            "Sesi, perangkat, atau peran sudah tidak berlaku",
        ));
    }
    Ok(())
}

// ============================================================================
// Catalog & Inventory Operations
// ============================================================================

pub async fn list_catalog(
    db: &D1Database,
    claims: &SessionClaims,
) -> Result<CatalogResponse, ApiFailure> {
    catalog_by_status(db, claims, true).await
}

fn validate_photo(data: &str) -> Result<(), ApiFailure> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    if data.len() > 96000
        || !STANDARD
            .decode(data)
            .is_ok_and(|b| b.starts_with(&[255, 216, 255]) && b.ends_with(&[255, 217]))
    {
        return Err(ApiFailure::bad_request(
            "Foto JPEG tidak valid atau terlalu besar",
        ));
    }
    Ok(())
}

pub async fn change_product(
    db: &D1Database,
    claims: &SessionClaims,
    change: newsystem_pos_shared_types::ProductChange,
) -> Result<(), ApiFailure> {
    use newsystem_pos_shared_types::ProductAction::*;
    let (action, value) = match change.action {
        Photo(None) => ("photo", String::new()),
        Photo(Some(data)) => {
            validate_photo(&data)?;
            ("photo", data)
        }
        Rename(n) if (1..=150).contains(&n.trim().chars().count()) => {
            ("rename", n.trim().to_owned())
        }
        Rename(_) => return Err(ApiFailure::bad_request("Nama harus 1–150 karakter")),
        Activate => ("activate", String::new()),
        Deactivate => ("deactivate", String::new()),
        Delete => ("delete", String::new()),
    };
    db.prepare(
        "UPDATE products SET name=CASE WHEN ?5='rename' THEN ?6 ELSE name END,
        photo_jpeg=CASE WHEN ?5='photo' THEN NULLIF(?6,'') WHEN ?5='delete' THEN NULL ELSE photo_jpeg END,
        active=CASE WHEN ?5 IN ('rename','photo') THEN active WHEN ?5='activate' THEN 1 ELSE 0 END,
        deleted_at=CASE WHEN ?5='delete' THEN ?7 END, updated_at=?7,version=version+1
        WHERE merchant_id=?1 AND outlet_id=?2 AND id=?3 AND version=?4 AND deleted_at IS NULL
        RETURNING id",
    )
    .bind(&[
        d1_str(&claims.merchant_id),
        d1_str(&claims.outlet_id),
        d1_str(&change.id),
        d1_i64(change.version)?,
        d1_str(action),
        d1_str(&value),
        d1_str(&Utc::now().to_rfc3339()),
    ])?
    .first::<IdRow>(None)
    .await?
    .ok_or_else(|| ApiFailure::conflict("Produk berubah. Muat ulang katalog."))?;
    Ok(())
}

pub async fn catalog_by_status(
    db: &D1Database,
    claims: &SessionClaims,
    active: bool,
) -> Result<CatalogResponse, ApiFailure> {
    let seq = db
        .prepare(
            "SELECT last_seq FROM outlet_sync_state WHERE outlet_id = ?1 AND merchant_id = ?2 LIMIT 1",
        )
        .bind(&[d1_str(&claims.outlet_id), d1_str(&claims.merchant_id)])?
        .first::<SeqRow>(None)
        .await?
        .map(|r| r.last_seq)
        .unwrap_or(0);

    let rows = db
        .prepare(
            "SELECT p.id, p.is_service, p.merchant_id, p.outlet_id, p.sku, p.barcode, p.name, p.category, p.brand, p.item_code, p.unit, \
                    p.price_idr, p.cost_idr, COALESCE(b.quantity_milli, 0) AS stock_milli, \
                    p.min_stock_milli, p.active, p.version, p.updated_at, (p.photo_jpeg IS NOT NULL) AS has_photo \
             FROM products p \
             LEFT JOIN inventory_balances b \
               ON b.merchant_id = p.merchant_id AND b.outlet_id = p.outlet_id AND b.product_id = p.id \
             WHERE p.merchant_id = ?1 AND p.outlet_id = ?2 AND p.active = ?3 AND p.deleted_at IS NULL \
             ORDER BY p.name ASC",
        )
        .bind(&[d1_str(&claims.merchant_id), d1_str(&claims.outlet_id),d1_i64(active as i64)?])?
        .all()
        .await?
        .results::<ProductDbRow>()?;

    Ok(CatalogResponse {
        merchant_id: claims.merchant_id.clone(),
        outlet_id: claims.outlet_id.clone(),
        latest_outlet_seq: seq,
        server_time: now_utc_rfc3339(),
        products: rows.into_iter().map(Into::into).collect(),
    })
}

pub async fn get_product_stock(
    db: &D1Database,
    claims: &SessionClaims,
    product_id: &str,
) -> Result<ProductStockSnapshot, ApiFailure> {
    db.prepare(
        "SELECT p.id AS product_id, COALESCE(b.quantity_milli, 0) AS stock_milli
        FROM products p LEFT JOIN inventory_balances b
          ON b.merchant_id = p.merchant_id AND b.outlet_id = p.outlet_id AND b.product_id = p.id
        WHERE p.merchant_id = ?1 AND p.outlet_id = ?2 AND p.id = ?3",
    )
    .bind(&[
        d1_str(&claims.merchant_id),
        d1_str(&claims.outlet_id),
        d1_str(product_id),
    ])?
    .first::<StockQueryRow>(None)
    .await?
    .map(|row| ProductStockSnapshot {
        product_id: row.product_id,
        stock_milli: row.stock_milli,
        reconciliation_required: row.stock_milli < 0,
    })
    .ok_or_else(|| ApiFailure::not_found("Produk tidak ditemukan di cabang ini"))
}

#[derive(Deserialize)]
struct StockQueryRow {
    product_id: String,
    stock_milli: i64,
}

pub async fn get_inventory_summary(
    db: &D1Database,
    claims: &SessionClaims,
) -> Result<serde_json::Value, ApiFailure> {
    #[derive(Deserialize, serde::Serialize)]
    struct Counts {
        active_products: i64,
        low_stock_products: i64,
        negative_stock_products: i64,
    }
    let counts = db.prepare("SELECT COUNT(*) AS active_products,
            COALESCE(SUM(CASE WHEN COALESCE(b.quantity_milli, 0) <= p.min_stock_milli THEN 1 ELSE 0 END), 0) AS low_stock_products,
            COALESCE(SUM(CASE WHEN b.quantity_milli < 0 THEN 1 ELSE 0 END), 0) AS negative_stock_products
        FROM products p LEFT JOIN inventory_balances b
          ON b.merchant_id = p.merchant_id AND b.outlet_id = p.outlet_id AND b.product_id = p.id
        WHERE p.merchant_id = ?1 AND p.outlet_id = ?2 AND p.active = 1")
        .bind(&[d1_str(&claims.merchant_id), d1_str(&claims.outlet_id)])?
        .first::<Counts>(None).await?.ok_or_else(|| ApiFailure::internal("Ringkasan stok tidak tersedia"))?;
    Ok(
        serde_json::json!({"merchant_id": claims.merchant_id, "outlet_id": claims.outlet_id,
        "generated_at": now_utc_rfc3339(), "counts": counts}),
    )
}

pub async fn create_product(
    db: &D1Database,
    claims: &SessionClaims,
    req: CreateProductRequest,
) -> Result<(ProductDto, Option<SyncEventEnvelope>, bool), ApiFailure> {
    validate_create_product(&req)?;
    if let Some(photo) = &req.photo_jpeg {
        validate_photo(photo)?;
    }
    if req.is_service
        && (req.cost_idr != 0 || req.opening_stock_milli != 0 || req.min_stock_milli != 0)
    {
        return Err(ApiFailure::bad_request(
            "Layanan tidak memiliki stok atau HPP persediaan",
        ));
    }
    let normalized = |value: Option<&str>| -> Result<Option<String>, ApiFailure> {
        value
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| {
                if value.chars().count() > 80 || value.chars().any(char::is_control) {
                    return Err(ApiFailure::bad_request(
                        "Merek dan kode barang maksimal 80 karakter",
                    ));
                }
                Ok(value.to_owned())
            })
            .transpose()
    };
    let brand = normalized(req.brand.as_deref())?;
    let item_code = normalized(req.item_code.as_deref())?;

    // Idempotency replay check
    if let Some(existing) = db
        .prepare(
            "SELECT response_json FROM idempotency_keys WHERE merchant_id = ?1 AND idempotency_key = ?2 LIMIT 1",
        )
        .bind(&[d1_str(&claims.merchant_id), d1_str(&req.idempotency_key)])?
        .first::<IdemRow>(None)
        .await?
    {
        let prod: ProductDto = serde_json::from_str(&existing.response_json)
            .map_err(|e| ApiFailure::internal(e.to_string()))?;
        return Ok((prod, None, true));
    }

    let now = now_utc_rfc3339();
    let product_id = new_uuid_v7();
    let event_id = new_uuid_v7();
    let audit_id = new_uuid_v7();

    for attempt in 0..3 {
        let last_seq = db
            .prepare(
                "SELECT last_seq FROM outlet_sync_state WHERE outlet_id = ?1 AND merchant_id = ?2 LIMIT 1",
            )
            .bind(&[d1_str(&claims.outlet_id), d1_str(&claims.merchant_id)])?
            .first::<SeqRow>(None)
            .await?
            .map(|r| r.last_seq)
            .unwrap_or(0);
        let next_seq = last_seq + 1;

        let dto = ProductDto {
            has_photo: req.photo_jpeg.is_some(),
            is_service: req.is_service,
            id: product_id.clone(),
            merchant_id: claims.merchant_id.clone(),
            outlet_id: claims.outlet_id.clone(),
            sku: req.sku.trim().to_string(),
            barcode: req
                .barcode
                .as_ref()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            name: req.name.trim().to_string(),
            category: if req.category.trim().is_empty() {
                "Umum".to_string()
            } else {
                req.category.trim().to_string()
            },
            brand: brand.clone(),
            item_code: item_code.clone(),
            unit: req.unit.trim().to_string(),
            price_idr: req.price_idr,
            cost_idr: req.cost_idr,
            stock_milli: req.opening_stock_milli,
            min_stock_milli: req.min_stock_milli,
            active: true,
            version: 1,
            updated_at: now.clone(),
        };

        let envelope = SyncEventEnvelope {
            event_id: event_id.clone(),
            outlet_seq: next_seq,
            merchant_id: claims.merchant_id.clone(),
            outlet_id: claims.outlet_id.clone(),
            device_id: claims.device_id.clone(),
            actor_id: claims.user_id.clone(),
            event_type: "ProductCreated".into(),
            schema_version: 1,
            entity_id: product_id.clone(),
            entity_version: 1,
            client_timestamp: now.clone(),
            accepted_at: now.clone(),
            idempotency_key: req.idempotency_key.clone(),
            payload: serde_json::to_value(&dto).map_err(|e| ApiFailure::internal(e.to_string()))?,
        };

        let mut stmts = Vec::with_capacity(10);
        stmts.push(
            db.prepare(
                "UPDATE outlet_sync_state SET last_seq = ?1, updated_at = ?2 WHERE outlet_id = ?3 AND merchant_id = ?4",
            )
            .bind(&[
                d1_i64(next_seq)?,
                d1_str(&now),
                d1_str(&claims.outlet_id),
                d1_str(&claims.merchant_id),
            ])?,
        );
        stmts.push(
            db.prepare(
                "INSERT INTO products (id, merchant_id, outlet_id, sku, barcode, name, category, unit, price_idr, cost_idr, min_stock_milli, active, version, created_at, updated_at, brand, item_code, is_service, photo_jpeg) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 1, 1, ?12, ?12, ?13, ?14, ?15, ?16)",
            )
            .bind(&[
                d1_str(&dto.id),
                d1_str(&dto.merchant_id),
                d1_str(&dto.outlet_id),
                d1_str(&dto.sku),
                d1_opt_str(dto.barcode.as_deref()),
                d1_str(&dto.name),
                d1_str(&dto.category),
                d1_str(&dto.unit),
                d1_i64(dto.price_idr)?,
                d1_i64(dto.cost_idr)?,
                d1_i64(dto.min_stock_milli)?,
                d1_str(&now),
                d1_opt_str(dto.brand.as_deref()),
                d1_opt_str(dto.item_code.as_deref()),
                d1_i64(i64::from(dto.is_service))?,
                d1_opt_str(req.photo_jpeg.as_deref()),
            ])?,
        );
        stmts.push(
            db.prepare(
                "INSERT INTO inventory_balances (merchant_id, outlet_id, product_id, quantity_milli, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )
            .bind(&[
                d1_str(&claims.merchant_id),
                d1_str(&claims.outlet_id),
                d1_str(&product_id),
                d1_i64(req.opening_stock_milli)?,
                d1_str(&now),
            ])?,
        );

        if req.opening_stock_milli > 0 {
            let mov = ValidatedMovement::new(
                &product_id,
                MovementType::Opening,
                req.opening_stock_milli,
                MoneyIdr(req.cost_idr),
                &product_id,
                Some("Stok awal produk".into()),
            )
            .map_err(|e| ApiFailure::bad_request(e.to_string()))?;

            let mov_id = new_uuid_v7();
            stmts.push(
                db.prepare(
                    "INSERT INTO inventory_movements (id, merchant_id, outlet_id, product_id, movement_type, quantity_delta_milli, unit_cost_idr, reference_id, note, actor_user_id, created_at) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                )
                .bind(&[
                    d1_str(&mov_id),
                    d1_str(&claims.merchant_id),
                    d1_str(&claims.outlet_id),
                    d1_str(&mov.product_id),
                    d1_str(mov.movement_type.as_str()),
                    d1_i64(mov.quantity_delta_milli.0)?,
                    d1_i64(mov.unit_cost_idr.0)?,
                    d1_str(&mov.reference_id),
                    d1_opt_str(mov.note.as_deref()),
                    d1_str(&claims.user_id),
                    d1_str(&now),
                ])?,
            );

            let valuation = QuantityMilli(req.opening_stock_milli)
                .line_total(MoneyIdr(req.cost_idr))
                .map_err(|e| ApiFailure::bad_request(e.to_string()))?;
            if let Some(journal) = build_opening_stock_journal(&product_id, &dto.sku, valuation)
                .map_err(|e| ApiFailure::internal(e.to_string()))?
            {
                let jid = new_uuid_v7();
                append_journal_stmts(
                    db,
                    &mut stmts,
                    &jid,
                    &claims.merchant_id,
                    &claims.outlet_id,
                    &journal,
                    &now,
                )?;
            }
        }

        let dto_json =
            serde_json::to_string(&dto).map_err(|e| ApiFailure::internal(e.to_string()))?;
        stmts.push(
            db.prepare(
                "INSERT INTO event_outbox (event_id, merchant_id, outlet_id, outlet_seq, device_id, actor_id, event_type, schema_version, entity_id, entity_version, client_timestamp, accepted_at, idempotency_key, payload_json) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8, 1, ?9, ?9, ?10, ?11)",
            )
            .bind(&[
                d1_str(&event_id),
                d1_str(&claims.merchant_id),
                d1_str(&claims.outlet_id),
                d1_i64(next_seq)?,
                d1_str(&claims.device_id),
                d1_str(&claims.user_id),
                d1_str("ProductCreated"),
                d1_str(&product_id),
                d1_str(&now),
                d1_str(&req.idempotency_key),
                d1_str(&dto_json),
            ])?,
        );
        stmts.push(
            db.prepare(
                "INSERT INTO audit_events (id, merchant_id, outlet_id, actor_user_id, device_id, action, entity_type, entity_id, details_json, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, 'PRODUCT_CREATED', 'product', ?6, ?7, ?8)",
            )
            .bind(&[
                d1_str(&audit_id),
                d1_str(&claims.merchant_id),
                d1_str(&claims.outlet_id),
                d1_str(&claims.user_id),
                d1_str(&claims.device_id),
                d1_str(&product_id),
                d1_str(&serde_json::json!({"sku": dto.sku, "price_idr": dto.price_idr}).to_string()),
                d1_str(&now),
            ])?,
        );
        stmts.push(
            db.prepare(
                "INSERT INTO idempotency_keys (merchant_id, idempotency_key, command_type, response_json, created_at) \
                 VALUES (?1, ?2, 'CREATE_PRODUCT', ?3, ?4)",
            )
            .bind(&[
                d1_str(&claims.merchant_id),
                d1_str(&req.idempotency_key),
                d1_str(&dto_json),
                d1_str(&now),
            ])?,
        );

        match db.batch(stmts).await {
            Ok(_) => return Ok((dto, Some(envelope), false)),
            Err(err) => {
                let msg = err.to_string();
                if is_sequence_conflict(&msg) && attempt < 2 {
                    continue;
                }
                if msg.contains("products.item_code") || msg.contains("product_item_code_unique") {
                    return Err(ApiFailure::conflict("Kode barang sudah ada di outlet ini"));
                }
                if msg.contains("products.merchant_id")
                    || msg.contains("UNIQUE constraint failed: products")
                {
                    return Err(ApiFailure::conflict("SKU sudah ada di outlet ini"));
                }
                return Err(ApiFailure::from(err));
            }
        }
    }

    Err(ApiFailure::conflict(
        "Concurrent sequence conflict; please retry",
    ))
}

pub async fn adjust_stock(
    db: &D1Database,
    claims: &SessionClaims,
    req: StockAdjustmentRequest,
) -> Result<(ProductStockSnapshot, Option<SyncEventEnvelope>, bool), ApiFailure> {
    if req.delta_milli == 0 || req.reason.trim().is_empty() || req.idempotency_key.trim().is_empty()
    {
        return Err(ApiFailure::bad_request(
            "delta_milli (non-zero), reason, and idempotency_key are required",
        ));
    }

    if let Some(existing) = db
        .prepare(
            "SELECT response_json FROM idempotency_keys WHERE merchant_id = ?1 AND idempotency_key = ?2 LIMIT 1",
        )
        .bind(&[d1_str(&claims.merchant_id), d1_str(&req.idempotency_key)])?
        .first::<IdemRow>(None)
        .await?
    {
        let snap: ProductStockSnapshot = serde_json::from_str(&existing.response_json)
            .map_err(|e| ApiFailure::internal(e.to_string()))?;
        return Ok((snap, None, true));
    }

    let now = now_utc_rfc3339();
    let mov_id = new_uuid_v7();
    let event_id = new_uuid_v7();
    let audit_id = new_uuid_v7();

    for attempt in 0..3 {
        let last_seq = db
            .prepare(
                "SELECT last_seq FROM outlet_sync_state WHERE outlet_id = ?1 AND merchant_id = ?2 LIMIT 1",
            )
            .bind(&[d1_str(&claims.outlet_id), d1_str(&claims.merchant_id)])?
            .first::<SeqRow>(None)
            .await?
            .map(|r| r.last_seq)
            .unwrap_or(0);
        let next_seq = last_seq + 1;
        let prod = db
            .prepare(
                "SELECT p.id, p.is_service, p.merchant_id, p.outlet_id, p.sku, p.barcode, p.name, p.category, p.brand, p.item_code, p.unit, \
                        p.price_idr, p.cost_idr, COALESCE(b.quantity_milli, 0) AS stock_milli, \
                        p.min_stock_milli, p.active, p.version, p.updated_at, (p.photo_jpeg IS NOT NULL) AS has_photo \
                 FROM products p \
                 LEFT JOIN inventory_balances b \
                   ON b.merchant_id = p.merchant_id AND b.outlet_id = p.outlet_id AND b.product_id = p.id \
                 WHERE p.id = ?1 AND p.merchant_id = ?2 AND p.outlet_id = ?3 LIMIT 1",
            )
            .bind(&[
                d1_str(&req.product_id),
                d1_str(&claims.merchant_id),
                d1_str(&claims.outlet_id),
            ])?
            .first::<ProductDbRow>(None)
            .await?
            .ok_or_else(|| ApiFailure::not_found("Product not found"))?;

        if prod.is_service == 1 {
            return Err(ApiFailure::bad_request("Layanan tanpa stok"));
        }
        let unit_cost = req.unit_cost_idr.unwrap_or(prod.cost_idr);
        if unit_cost < 0 {
            return Err(ApiFailure::bad_request("unit_cost_idr cannot be negative"));
        }

        let mov_type = if req.delta_milli > 0 {
            MovementType::AdjustmentIn
        } else {
            MovementType::AdjustmentOut
        };
        let mov = ValidatedMovement::new(
            &prod.id,
            mov_type,
            req.delta_milli,
            MoneyIdr(unit_cost),
            &req.idempotency_key,
            Some(req.reason.trim().to_string()),
        )
        .map_err(|e| ApiFailure::bad_request(e.to_string()))?;

        let new_stock = prod.stock_milli + req.delta_milli;
        let snap = ProductStockSnapshot {
            product_id: prod.id.clone(),
            stock_milli: new_stock,
            reconciliation_required: new_stock < 0,
        };
        let payload = serde_json::json!({
            "product_id": prod.id,
            "sku": prod.sku,
            "delta_milli": req.delta_milli,
            "stock_milli": new_stock,
            "reason": req.reason.trim(),
        });
        let envelope = SyncEventEnvelope {
            event_id: event_id.clone(),
            outlet_seq: next_seq,
            merchant_id: claims.merchant_id.clone(),
            outlet_id: claims.outlet_id.clone(),
            device_id: claims.device_id.clone(),
            actor_id: claims.user_id.clone(),
            event_type: "InventoryAdjusted".into(),
            schema_version: 1,
            entity_id: prod.id.clone(),
            entity_version: prod.version,
            client_timestamp: now.clone(),
            accepted_at: now.clone(),
            idempotency_key: req.idempotency_key.clone(),
            payload: payload.clone(),
        };

        let mut stmts = Vec::with_capacity(8);
        stmts.push(
            db.prepare(
                "UPDATE outlet_sync_state SET last_seq = ?1, updated_at = ?2 WHERE outlet_id = ?3 AND merchant_id = ?4",
            )
            .bind(&[
                d1_i64(next_seq)?,
                d1_str(&now),
                d1_str(&claims.outlet_id),
                d1_str(&claims.merchant_id),
            ])?,
        );
        stmts.push(
            db.prepare(
                "INSERT INTO inventory_movements (id, merchant_id, outlet_id, product_id, movement_type, quantity_delta_milli, unit_cost_idr, reference_id, note, actor_user_id, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            )
            .bind(&[
                d1_str(&mov_id),
                d1_str(&claims.merchant_id),
                d1_str(&claims.outlet_id),
                d1_str(&mov.product_id),
                d1_str(mov.movement_type.as_str()),
                d1_i64(mov.quantity_delta_milli.0)?,
                d1_i64(mov.unit_cost_idr.0)?,
                d1_str(&mov.reference_id),
                d1_opt_str(mov.note.as_deref()),
                d1_str(&claims.user_id),
                d1_str(&now),
            ])?,
        );
        stmts.push(
            db.prepare(
                "UPDATE inventory_balances SET quantity_milli = quantity_milli + ?1, updated_at = ?2 \
                 WHERE merchant_id = ?3 AND outlet_id = ?4 AND product_id = ?5",
            )
            .bind(&[
                d1_i64(req.delta_milli)?,
                d1_str(&now),
                d1_str(&claims.merchant_id),
                d1_str(&claims.outlet_id),
                d1_str(&prod.id),
            ])?,
        );

        let val_abs = QuantityMilli(req.delta_milli.abs())
            .line_total(MoneyIdr(unit_cost))
            .map_err(|e| ApiFailure::bad_request(e.to_string()))?;
        let signed_val = if req.delta_milli > 0 {
            val_abs.0
        } else {
            -val_abs.0
        };
        if let Some(journal) = build_stock_adjustment_journal(&mov_id, &prod.sku, signed_val)
            .map_err(|e| ApiFailure::internal(e.to_string()))?
        {
            let jid = new_uuid_v7();
            append_journal_stmts(
                db,
                &mut stmts,
                &jid,
                &claims.merchant_id,
                &claims.outlet_id,
                &journal,
                &now,
            )?;
        }

        let snap_json =
            serde_json::to_string(&snap).map_err(|e| ApiFailure::internal(e.to_string()))?;
        stmts.push(
            db.prepare(
                "INSERT INTO event_outbox (event_id, merchant_id, outlet_id, outlet_seq, device_id, actor_id, event_type, schema_version, entity_id, entity_version, client_timestamp, accepted_at, idempotency_key, payload_json) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'InventoryAdjusted', 1, ?7, ?8, ?9, ?9, ?10, ?11)",
            )
            .bind(&[
                d1_str(&event_id),
                d1_str(&claims.merchant_id),
                d1_str(&claims.outlet_id),
                d1_i64(next_seq)?,
                d1_str(&claims.device_id),
                d1_str(&claims.user_id),
                d1_str(&prod.id),
                d1_i64(prod.version)?,
                d1_str(&now),
                d1_str(&req.idempotency_key),
                d1_str(&payload.to_string()),
            ])?,
        );
        stmts.push(
            db.prepare(
                "INSERT INTO audit_events (id, merchant_id, outlet_id, actor_user_id, device_id, action, entity_type, entity_id, details_json, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, 'INVENTORY_ADJUSTED', 'product', ?6, ?7, ?8)",
            )
            .bind(&[
                d1_str(&audit_id),
                d1_str(&claims.merchant_id),
                d1_str(&claims.outlet_id),
                d1_str(&claims.user_id),
                d1_str(&claims.device_id),
                d1_str(&prod.id),
                d1_str(&payload.to_string()),
                d1_str(&now),
            ])?,
        );
        stmts.push(
            db.prepare(
                "INSERT INTO idempotency_keys (merchant_id, idempotency_key, command_type, response_json, created_at) \
                 VALUES (?1, ?2, 'STOCK_ADJUST', ?3, ?4)",
            )
            .bind(&[
                d1_str(&claims.merchant_id),
                d1_str(&req.idempotency_key),
                d1_str(&snap_json),
                d1_str(&now),
            ])?,
        );

        match db.batch(stmts).await {
            Ok(_) => return Ok((snap, Some(envelope), false)),
            Err(err) if is_sequence_conflict(&err.to_string()) && attempt < 2 => continue,
            Err(err) if err.to_string().contains("sale_bank_refund_ineligible") => {
                return Err(ApiFailure::conflict(
                    "Refund tidak memenuhi syarat atau sudah dicatat",
                ));
            }
            Err(err) if err.to_string().contains("sale_bank_refunds.") => {
                return Err(ApiFailure::conflict(
                    "Referensi transfer refund sudah dipakai",
                ));
            }
            Err(err) => return Err(ApiFailure::from(err)),
        }
    }

    Err(ApiFailure::conflict("Concurrent sequence conflict"))
}

// ============================================================================
// Authoritative Atomic Cash Sale Commit (Sync Push) & Refund Reversal
// ============================================================================

const SALE_ATTEMPTS: u32 = 6;

async fn wait_for_sale_slot(attempt: u32) {
    // Spread competing D1 writers before re-reading the authoritative outlet sequence.
    let range_ms = (40_u64 << attempt).min(200);
    let jitter_ms = (js_sys::Math::random() * range_ms as f64) as u64;
    worker::Delay::from(std::time::Duration::from_millis(20 + jitter_ms)).await;
}

fn is_sequence_conflict(message: &str) -> bool {
    message.contains("outlet_sequence_conflict")
        || message.contains("UNIQUE constraint failed: event_outbox.merchant_id")
}

async fn replay_cash_sale(
    db: &D1Database,
    claims: &SessionClaims,
    command: &PushCashSaleCommand,
) -> Result<Option<PushSaleResponse>, ApiFailure> {
    let existing = db
        .prepare(
            "SELECT response_json, command_type FROM idempotency_keys
        WHERE merchant_id = ?1 AND idempotency_key = ?2",
        )
        .bind(&[
            d1_str(&claims.merchant_id),
            d1_str(&command.idempotency_key),
        ])?
        .first::<IdemRow>(None)
        .await?;
    let Some(existing) = existing else {
        return Ok(None);
    };
    let conflict =
        || ApiFailure::conflict("Kunci idempotensi sudah digunakan untuk transaksi lain");
    if existing.command_type.as_deref() != Some("CASH_SALE") {
        return Err(conflict());
    }
    let mut response: PushSaleResponse = serde_json::from_str(&existing.response_json)
        .map_err(|_| ApiFailure::internal("Data transaksi tersimpan tidak valid"))?;
    if response.transaction.id != command.transaction_id
        || response.transaction.outlet_id != claims.outlet_id
    {
        return Err(conflict());
    }
    let expected = command.bank_tender.as_ref().map(|tender| {
        (
            tender.full_method,
            tender.amount_idr,
            tender.reference.trim(),
        )
    });
    let recorded = response.transaction.bank_tender.as_ref().map(|tender| {
        (
            tender.full_method,
            tender.amount_idr,
            tender.reference.as_str(),
        )
    });
    if expected != recorded {
        return Err(conflict());
    }
    if let Some(customer_id) = command.customer_id.as_deref() {
        let same_customer = db
            .prepare("SELECT id FROM sales_transactions WHERE id=?1 AND merchant_id=?2 AND outlet_id=?3 AND customer_id=?4")
            .bind(&[
                d1_str(&command.transaction_id),
                d1_str(&claims.merchant_id),
                d1_str(&claims.outlet_id),
                d1_str(customer_id),
            ])?
            .first::<String>(Some("id"))
            .await?;
        if same_customer.is_none() {
            return Err(conflict());
        }
    }
    response.deduplicated = true;
    Ok(Some(response))
}

pub async fn push_cash_sale(
    db: &D1Database,
    claims: &SessionClaims,
    cmd: PushCashSaleCommand,
) -> Result<(PushSaleResponse, Option<SyncEventEnvelope>), ApiFailure> {
    if cmd.idempotency_key.trim().is_empty() || cmd.idempotency_key.len() > 512 {
        return Err(ApiFailure::bad_request(
            "Kunci idempotensi transaksi tidak valid",
        ));
    }

    if let Some(id) = cmd.cashier_shift_id.as_deref() {
        validate_shift_id(id)?;
    }
    if let Some(customer_id) = cmd.customer_id.as_deref() {
        if uuid::Uuid::parse_str(customer_id).is_err() {
            return Err(ApiFailure::bad_request("Identitas pelanggan tidak valid"));
        }
    }
    if let Some(id) = cmd.held_cart_id.as_deref() {
        let canonical_id =
            uuid::Uuid::parse_str(id).is_ok_and(|uuid| !uuid.is_nil() && uuid.to_string() == id);
        if !canonical_id || id != cmd.transaction_id || id != cmd.idempotency_key {
            return Err(ApiFailure::bad_request(
                "ID keranjang tertahan harus sama dengan ID dan kunci transaksi",
            ));
        }
    }

    if cmd.bank_tender.is_some() && !claims.role.has_permission(Permission::ManualBankPayment) {
        return Err(ApiFailure::forbidden(
            "Pencatatan transfer memerlukan kasir berwenang",
        ));
    }

    let product_ids = serde_json::to_string(
        &cmd.items
            .iter()
            .map(|item| item.product_id.as_str())
            .collect::<Vec<_>>(),
    )
    .map_err(|_| ApiFailure::bad_request("Daftar produk transaksi tidak valid"))?;

    // Retry loop for monotonic `outlet_seq` allocation under concurrent multi-device writes
    for attempt in 0..SALE_ATTEMPTS {
        if let Some(response) = replay_cash_sale(db, claims, &cmd).await? {
            return Ok((response, None));
        }
        if let Some(customer_id) = cmd.customer_id.as_deref() {
            let customer = db
                .prepare("SELECT id FROM customers WHERE id=?1 AND merchant_id=?2 AND outlet_id=?3")
                .bind(&[
                    d1_str(customer_id),
                    d1_str(&claims.merchant_id),
                    d1_str(&claims.outlet_id),
                ])?
                .first::<String>(Some("id"))
                .await?;
            if customer.is_none() {
                return Err(ApiFailure::not_found(
                    "Pelanggan tidak ditemukan di cabang ini",
                ));
            }
        }
        let policy_row = db
            .prepare(
                "SELECT m.negative_stock_policy, o.receipt_counter, COALESCE(s.last_seq, 0) AS last_seq \
                 FROM merchants m \
                 JOIN outlets o ON o.merchant_id = m.id \
                 LEFT JOIN outlet_sync_state s ON s.outlet_id = o.id \
                 WHERE m.id = ?1 AND o.id = ?2 LIMIT 1",
            )
            .bind(&[d1_str(&claims.merchant_id), d1_str(&claims.outlet_id)])?
            .first::<OutletPolicyRow>(None)
            .await?
            .ok_or_else(|| ApiFailure::not_found("Outlet not found"))?;

        let stock_policy = match policy_row.negative_stock_policy.as_str() {
            "STRICT_BLOCK" => NegativeStockPolicy::StrictBlock,
            "BLOCK_WHEN_ONLINE_ALLOW_OFFLINE" => NegativeStockPolicy::BlockWhenOnlineAllowOffline,
            _ => NegativeStockPolicy::AllowWithReconciliation,
        };

        // 2. Load merchant outlet products & current stock balances scoped strictly by claims
        let product_rows = db
            .prepare(
                "SELECT p.id, p.is_service, p.merchant_id, p.outlet_id, p.sku, p.barcode, p.name, p.category, p.brand, p.item_code, p.unit, \
                        p.price_idr, p.cost_idr, COALESCE(b.quantity_milli, 0) AS stock_milli, \
                        p.min_stock_milli, p.active, p.version, p.updated_at, (p.photo_jpeg IS NOT NULL) AS has_photo \
                 FROM products p \
                 LEFT JOIN inventory_balances b \
                   ON b.merchant_id = p.merchant_id AND b.outlet_id = p.outlet_id AND b.product_id = p.id \
                 WHERE p.merchant_id = ?1 AND p.outlet_id = ?2 \
                   AND p.id IN (SELECT value FROM json_each(?3) UNION SELECT ingredient FROM recipes WHERE merchant_id=?1 AND outlet_id=?2 AND menu IN (SELECT value FROM json_each(?3)))",
            )
            .bind(&[d1_str(&claims.merchant_id), d1_str(&claims.outlet_id), d1_str(&product_ids)])?
            .all()
            .await?
            .results::<ProductDbRow>()?;

        let product_map: HashMap<String, ProductDbRow> = product_rows
            .into_iter()
            .map(|p| (p.id.clone(), p))
            .collect();

        // 3. Server-side authoritative pricing, HPP snapshot, tax & RBAC validation
        let mut quote = price_cash_sale(&cmd, claims.role, |pid| {
            product_map.get(pid).map(|p| CatalogItemSnapshot {
                id: p.id.clone(),
                sku: p.sku.clone(),
                name: p.name.clone(),
                unit: p.unit.clone(),
                price_idr: MoneyIdr(p.price_idr),
                cost_idr: MoneyIdr(p.cost_idr),
                active: p.active == 1,
            })
        })?;

        // Evaluate inventory deductions per product (accumulating duplicate SKUs in same cart)
        let mut running_stock: HashMap<String, i64> = product_map
            .iter()
            .map(|(k, v)| (k.clone(), v.stock_milli))
            .collect();
        let mut movements = Vec::with_capacity(quote.items.len());
        let mut updated_stock = Vec::with_capacity(quote.items.len());
        let mut any_reconciliation_required = false;

        #[derive(Deserialize)]
        struct Recipe {
            menu: String,
            ingredient: String,
            milli: i64,
        }
        let recipes = db.prepare("SELECT menu,ingredient,milli FROM recipes WHERE merchant_id=?1 AND outlet_id=?2 AND menu IN (SELECT value FROM json_each(?3)) ORDER BY menu,ingredient")
            .bind(&[d1_str(&claims.merchant_id),d1_str(&claims.outlet_id),d1_str(&product_ids)])?
            .all().await?.results::<Recipe>()?;
        let mut deductions = vec![];
        for item in &mut quote.items {
            if product_map[&item.product_id].is_service == 0 {
                deductions.push((
                    item.product_id.clone(),
                    item.quantity_milli,
                    item.unit_cost_idr,
                ));
                continue;
            }
            for recipe in recipes.iter().filter(|r| r.menu == item.product_id) {
                let p = product_map
                    .get(&recipe.ingredient)
                    .filter(|p| p.active == 1 && p.is_service == 0)
                    .ok_or_else(|| ApiFailure::conflict("Periksa bahan dalam resep"))?;
                let qty = item
                    .quantity_milli
                    .checked_mul(recipe.milli)
                    .filter(|n| n % 1000 == 0)
                    .ok_or_else(|| {
                        ApiFailure::bad_request("Jumlah bahan perlu satuan yang lebih kecil")
                    })?
                    / 1000;
                let cost = QuantityMilli(qty)
                    .line_total(MoneyIdr(p.cost_idr))
                    .map_err(|_| ApiFailure::bad_request("Biaya bahan terlalu besar"))?;
                let overflow = |_| ApiFailure::bad_request("HPP di luar batas");
                item.line_cogs_idr = MoneyIdr(item.line_cogs_idr)
                    .checked_add(cost)
                    .map_err(overflow)?
                    .0;
                item.unit_cost_idr = MoneyIdr(item.unit_cost_idr)
                    .checked_add(
                        QuantityMilli(recipe.milli)
                            .line_total(MoneyIdr(p.cost_idr))
                            .map_err(overflow)?,
                    )
                    .map_err(overflow)?
                    .0;
                quote.total_cogs_idr = quote.total_cogs_idr.checked_add(cost).map_err(overflow)?;
                quote.gross_profit_idr =
                    quote.gross_profit_idr.checked_sub(cost).map_err(overflow)?;
                deductions.push((p.id.clone(), qty, p.cost_idr));
            }
        }
        if deductions.len() > 100 {
            return Err(ApiFailure::bad_request(
                "Terlalu banyak bahan, bagi transaksi",
            ));
        }
        for (product_id, qty, cost) in deductions {
            let cur = *running_stock.get(&product_id).unwrap_or(&0);
            let outcome = match evaluate_stock_deduction(
                &product_id,
                cur,
                qty,
                cmd.was_offline,
                stock_policy,
            ) {
                Ok(outcome) => outcome,
                Err(error) => {
                    if let Some(response) = replay_cash_sale(db, claims, &cmd).await? {
                        return Ok((response, None));
                    }
                    return Err(ApiFailure::conflict(error.to_string()));
                }
            };

            running_stock.insert(product_id.clone(), outcome.new_balance_milli.0);
            if outcome.reconciliation_required {
                any_reconciliation_required = true;
            }
            let mov = ValidatedMovement::new(
                &product_id,
                MovementType::SaleOut,
                -qty,
                MoneyIdr(cost),
                &cmd.transaction_id,
                None,
            )
            .map_err(|e| ApiFailure::internal(e.to_string()))?;
            movements.push(mov);
        }

        for (pid, qty) in &running_stock {
            if product_map.get(pid).is_some_and(|p| p.is_service == 0)
                && movements.iter().any(|it| &it.product_id == pid)
            {
                updated_stock.push(ProductStockSnapshot {
                    product_id: pid.clone(),
                    stock_milli: *qty,
                    reconciliation_required: *qty < 0,
                });
            }
        }

        let next_receipt_no = policy_row.receipt_counter + 1;
        let receipt_number = format!("NSP-{next_receipt_no:06}");
        let next_seq = policy_row.last_seq + 1;
        let accepted_at = now_utc_rfc3339();
        let net_revenue = quote
            .subtotal_idr
            .checked_sub(quote.discount_idr)
            .map_err(|e| ApiFailure::internal(e.to_string()))?;

        let bank_amount = MoneyIdr(
            quote
                .bank_tender
                .as_ref()
                .map_or(0, |tender| tender.amount_idr),
        );
        let split = quote.bank_tender.is_some();
        let method = quote
            .bank_tender
            .as_ref()
            .map_or("CASH", BankTender::method_code);
        let journal = build_sale_journal(
            &cmd.transaction_id,
            &receipt_number,
            net_revenue,
            quote.tax_idr,
            quote.total_cogs_idr,
            bank_amount,
        )
        .map_err(|e| ApiFailure::internal(e.to_string()))?;

        let journal_id = new_uuid_v7();
        let payment_id = new_uuid_v7();
        let event_id = new_uuid_v7();
        let audit_id = new_uuid_v7();

        let tx_dto = SaleTransactionDto {
            id: cmd.transaction_id.clone(),
            receipt_number: receipt_number.clone(),
            merchant_id: claims.merchant_id.clone(),
            outlet_id: claims.outlet_id.clone(),
            device_id: claims.device_id.clone(),
            cashier_user_id: claims.user_id.clone(),
            idempotency_key: cmd.idempotency_key.clone(),
            held_cart_id: cmd.held_cart_id.clone(),
            status: "COMPLETED".into(),
            sync_state: if any_reconciliation_required {
                OfflineTxState::ReconciliationRequired
            } else {
                OfflineTxState::CloudConfirmed
            },
            payment_method: if split {
                quote
                    .bank_tender
                    .as_ref()
                    .and_then(|v| v.full_method)
                    .unwrap_or(PaymentMethod::Split)
            } else {
                PaymentMethod::Cash
            },
            payment_verification: if split {
                PaymentVerificationState::ManuallyConfirmed
            } else {
                PaymentVerificationState::PaidVerified
            },
            bank_tender: quote.bank_tender.clone(),
            bank_refund_reference: None,
            subtotal_idr: quote.subtotal_idr.0,
            discount_idr: quote.discount_idr.0,
            tax_idr: quote.tax_idr.0,
            grand_total_idr: quote.grand_total_idr.0,
            total_cogs_idr: quote.total_cogs_idr.0,
            gross_profit_idr: quote.gross_profit_idr.0,
            cash_tendered_idr: quote.cash_tendered_idr.0,
            change_idr: quote.change_idr.0,
            was_offline: cmd.was_offline,
            reconciliation_required: any_reconciliation_required,
            note: cmd.note.clone(),
            client_created_at: cmd.client_created_at.clone(),
            accepted_at: accepted_at.clone(),
            outlet_seq: next_seq,
            items: quote.items.clone(),
        };

        let response = PushSaleResponse {
            deduplicated: false,
            transaction: tx_dto.clone(),
            updated_stock: updated_stock.clone(),
            journal_entry_id: journal_id.clone(),
            outlet_seq: next_seq,
        };
        let response_json =
            serde_json::to_string(&response).map_err(|e| ApiFailure::internal(e.to_string()))?;

        let event_payload = serde_json::json!({
            "transaction": tx_dto,
            "updated_stock": updated_stock,
            "journal_entry_id": journal_id,
        });
        let envelope = SyncEventEnvelope {
            event_id: event_id.clone(),
            outlet_seq: next_seq,
            merchant_id: claims.merchant_id.clone(),
            outlet_id: claims.outlet_id.clone(),
            device_id: claims.device_id.clone(),
            actor_id: claims.user_id.clone(),
            event_type: "SaleCompleted".into(),
            schema_version: 1,
            entity_id: cmd.transaction_id.clone(),
            entity_version: 1,
            client_timestamp: cmd.client_created_at.clone(),
            accepted_at: accepted_at.clone(),
            idempotency_key: cmd.idempotency_key.clone(),
            payload: event_payload.clone(),
        };

        let mut stmts = Vec::with_capacity(20 + quote.items.len() * 3);
        stmts.push(
            db.prepare(
                "UPDATE outlets SET receipt_counter = receipt_counter + 1 WHERE id = ?1 AND merchant_id = ?2",
            )
            .bind(&[d1_str(&claims.outlet_id), d1_str(&claims.merchant_id)])?,
        );
        stmts.push(
            db.prepare(
                "UPDATE outlet_sync_state SET last_seq = ?1, updated_at = ?2 WHERE outlet_id = ?3 AND merchant_id = ?4",
            )
            .bind(&[
                d1_i64(next_seq)?,
                d1_str(&accepted_at),
                d1_str(&claims.outlet_id),
                d1_str(&claims.merchant_id),
            ])?,
        );
        stmts.push(
            db.prepare(
                "INSERT INTO sales_transactions (id, merchant_id, outlet_id, device_id, cashier_user_id, idempotency_key, receipt_number, status, payment_method, payment_verification, subtotal_idr, discount_idr, tax_idr, grand_total_idr, total_cogs_idr, gross_profit_idr, cash_tendered_idr, change_idr, was_offline, reconciliation_required, note, outlet_seq, client_created_at, accepted_at, customer_id, held_cart_id) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'COMPLETED', ?24, ?25, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23)",
            )
            .bind(&[
                d1_str(&cmd.transaction_id),
                d1_str(&claims.merchant_id),
                d1_str(&claims.outlet_id),
                d1_str(&claims.device_id),
                d1_str(&claims.user_id),
                d1_str(&cmd.idempotency_key),
                d1_str(&receipt_number),
                d1_i64(quote.subtotal_idr.0)?,
                d1_i64(quote.discount_idr.0)?,
                d1_i64(quote.tax_idr.0)?,
                d1_i64(quote.grand_total_idr.0)?,
                d1_i64(quote.total_cogs_idr.0)?,
                d1_i64(quote.gross_profit_idr.0)?,
                d1_i64(quote.cash_tendered_idr.0)?,
                d1_i64(quote.change_idr.0)?,
                d1_i64(if cmd.was_offline { 1 } else { 0 })?,
                d1_i64(if any_reconciliation_required { 1 } else { 0 })?,
                d1_opt_str(cmd.note.as_deref()),
                d1_i64(next_seq)?,
                d1_str(&cmd.client_created_at),
                d1_str(&accepted_at),
                d1_opt_str(cmd.customer_id.as_deref()),
                d1_opt_str(cmd.held_cart_id.as_deref()),
                d1_str(method),
                d1_str(if split { "MANUALLY_CONFIRMED" } else { "PAID_VERIFIED" }),
            ])?,
        );

        for item in &quote.items {
            let item_row_id = new_uuid_v7();
            stmts.push(
                db.prepare(
                    "INSERT INTO sales_transaction_items (id, merchant_id, transaction_id, product_id, sku, product_name, unit, quantity_milli, unit_price_idr, unit_cost_idr, discount_idr, line_total_idr, line_cogs_idr) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                )
                .bind(&[
                    d1_str(&item_row_id),
                    d1_str(&claims.merchant_id),
                    d1_str(&cmd.transaction_id),
                    d1_str(&item.product_id),
                    d1_str(&item.sku),
                    d1_str(&item.name),
                    d1_str(&item.unit),
                    d1_i64(item.quantity_milli)?,
                    d1_i64(item.unit_price_idr)?,
                    d1_i64(item.unit_cost_idr)?,
                    d1_i64(item.discount_idr)?,
                    d1_i64(item.line_total_idr)?,
                    d1_i64(item.line_cogs_idr)?,
                ])?,
            );
        }

        if method == "CASH" || method == "SPLIT" {
            stmts.push(
            db.prepare(
                "INSERT INTO payments (id, merchant_id, outlet_id, transaction_id, method, verification_state, amount_idr, tendered_idr, change_idr, created_at) \
                 VALUES (?1, ?2, ?3, ?4, 'CASH', 'PAID_VERIFIED', ?5, ?6, ?7, ?8)",
            )
            .bind(&[
                d1_str(&payment_id),
                d1_str(&claims.merchant_id),
                d1_str(&claims.outlet_id),
                d1_str(&cmd.transaction_id),
                d1_i64(quote.cash_received_idr.0)?,
                d1_i64(quote.cash_tendered_idr.0)?,
                d1_i64(quote.change_idr.0)?,
                d1_str(&accepted_at),
            ])?,
        );
        }
        if let Some(tender) = &quote.bank_tender {
            stmts.push(db.prepare(
                "INSERT INTO payments (id,merchant_id,outlet_id,transaction_id,method,verification_state,amount_idr,tendered_idr,change_idr,created_at,bank_reference)
                 VALUES (?1,?2,?3,?4,?8,'MANUALLY_CONFIRMED',?5,?5,0,?6,?7)"
            ).bind(&[
                d1_str(&new_uuid_v7()), d1_str(&claims.merchant_id), d1_str(&claims.outlet_id),
                d1_str(&cmd.transaction_id), d1_i64(tender.amount_idr)?, d1_str(&accepted_at), d1_str(&tender.reference),d1_str(if method=="SPLIT"{"BANK_TRANSFER"}else{method}),
            ])?);
        }

        if method == "CASH" || method == "SPLIT" {
            stmts.push(payment_entry(
                db,
                claims,
                DrawerPayment {
                    kind: "SALE",
                    amount_idr: quote.cash_received_idr.0,
                    transaction_id: &cmd.transaction_id,
                    shift_id: cmd.cashier_shift_id.as_deref(),
                    is_offline: cmd.was_offline,
                    at: &accepted_at,
                },
            )?);
        }
        for mov in &movements {
            let mov_id = new_uuid_v7();
            stmts.push(
                db.prepare(
                    "INSERT INTO inventory_movements (id, merchant_id, outlet_id, product_id, movement_type, quantity_delta_milli, unit_cost_idr, reference_id, note, actor_user_id, created_at) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, ?9, ?10)",
                )
                .bind(&[
                    d1_str(&mov_id),
                    d1_str(&claims.merchant_id),
                    d1_str(&claims.outlet_id),
                    d1_str(&mov.product_id),
                    d1_str(mov.movement_type.as_str()),
                    d1_i64(mov.quantity_delta_milli.0)?,
                    d1_i64(mov.unit_cost_idr.0)?,
                    d1_str(&mov.reference_id),
                    d1_str(&claims.user_id),
                    d1_str(&accepted_at),
                ])?,
            );
            // Atomic relative update avoids read-modify-write lost-update anomalies
            stmts.push(
                db.prepare(
                    "UPDATE inventory_balances SET quantity_milli = quantity_milli + ?1, updated_at = ?2 \
                     WHERE merchant_id = ?3 AND outlet_id = ?4 AND product_id = ?5",
                )
                .bind(&[
                    d1_i64(mov.quantity_delta_milli.0)?,
                    d1_str(&accepted_at),
                    d1_str(&claims.merchant_id),
                    d1_str(&claims.outlet_id),
                    d1_str(&mov.product_id),
                ])?,
            );
        }

        append_journal_stmts(
            db,
            &mut stmts,
            &journal_id,
            &claims.merchant_id,
            &claims.outlet_id,
            &journal,
            &accepted_at,
        )?;

        if any_reconciliation_required {
            let inc_id = new_uuid_v7();
            stmts.push(
                db.prepare(
                    "INSERT INTO risk_incidents (id, merchant_id, outlet_id, severity, category, summary, reference_id, status, created_at) \
                     VALUES (?1, ?2, ?3, 'MEDIUM', 'NEGATIVE_STOCK_OFFLINE', ?4, ?5, 'OPEN', ?6)",
                )
                .bind(&[
                    d1_str(&inc_id),
                    d1_str(&claims.merchant_id),
                    d1_str(&claims.outlet_id),
                    d1_str(&format!(
                        "Transaksi {receipt_number} menyebabkan stok negatif; perlu rekonsiliasi stok opname."
                    )),
                    d1_str(&cmd.transaction_id),
                    d1_str(&accepted_at),
                ])?,
            );
        }

        stmts.push(
            db.prepare(
                "INSERT INTO event_outbox (event_id, merchant_id, outlet_id, outlet_seq, device_id, actor_id, event_type, schema_version, entity_id, entity_version, client_timestamp, accepted_at, idempotency_key, payload_json) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'SaleCompleted', 1, ?7, 1, ?8, ?9, ?10, ?11)",
            )
            .bind(&[
                d1_str(&event_id),
                d1_str(&claims.merchant_id),
                d1_str(&claims.outlet_id),
                d1_i64(next_seq)?,
                d1_str(&claims.device_id),
                d1_str(&claims.user_id),
                d1_str(&cmd.transaction_id),
                d1_str(&cmd.client_created_at),
                d1_str(&accepted_at),
                d1_str(&cmd.idempotency_key),
                d1_str(&event_payload.to_string()),
            ])?,
        );
        stmts.push(
            db.prepare(
                "INSERT INTO audit_events (id, merchant_id, outlet_id, actor_user_id, device_id, action, entity_type, entity_id, details_json, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, 'CASH_SALE_ACCEPTED', 'sale', ?6, ?7, ?8)",
            )
            .bind(&[
                d1_str(&audit_id),
                d1_str(&claims.merchant_id),
                d1_str(&claims.outlet_id),
                d1_str(&claims.user_id),
                d1_str(&claims.device_id),
                d1_str(&cmd.transaction_id),
                d1_str(
                    &serde_json::json!({
                        "receipt_number": receipt_number,
                        "grand_total_idr": quote.grand_total_idr.0,
                        "was_offline": cmd.was_offline,
                        "held_cart_id": cmd.held_cart_id,
                        "bank_tender": quote.bank_tender,
                        "reconciliation_required": any_reconciliation_required
                    })
                    .to_string(),
                ),
                d1_str(&accepted_at),
            ])?,
        );
        stmts.push(
            db.prepare(
                "INSERT INTO idempotency_keys (merchant_id, idempotency_key, command_type, response_json, created_at) \
                 VALUES (?1, ?2, 'CASH_SALE', ?3, ?4)",
            )
            .bind(&[
                d1_str(&claims.merchant_id),
                d1_str(&cmd.idempotency_key),
                d1_str(&response_json),
                d1_str(&accepted_at),
            ])?,
        );

        match db.batch(stmts).await {
            Ok(_) => return Ok((response, Some(envelope))),
            Err(err) => {
                let msg = err.to_string();
                if msg.contains("invalid_deposit") || msg.contains("duplicate_transfer") {
                    return Err(ApiFailure::conflict(
                        "Periksa saldo DP, total tagihan dan referensi transfer",
                    ));
                }
                if msg.contains("sale_bank_tender_ineligible") {
                    return Err(ApiFailure::forbidden(
                        "Pencatatan transfer memerlukan kasir berwenang",
                    ));
                }
                if msg.contains("cashier_shift_not_eligible") {
                    return Err(ApiFailure::conflict(
                        "Shift transaksi tidak tersedia untuk kasir ini",
                    ));
                }
                if msg.contains("insufficient_authoritative_stock") {
                    return Err(ApiFailure::conflict(
                        "Stok tidak mencukupi saat transaksi disimpan",
                    ));
                }
                if msg.contains("UNIQUE constraint failed") || is_sequence_conflict(&msg) {
                    if let Some(response) = replay_cash_sale(db, claims, &cmd).await? {
                        return Ok((response, None));
                    }
                    if msg.contains("bank_reference") {
                        return Err(ApiFailure::conflict(
                            "Referensi transfer sudah tercatat di cabang ini",
                        ));
                    }
                    if is_sequence_conflict(&msg) {
                        if attempt + 1 < SALE_ATTEMPTS {
                            wait_for_sale_slot(attempt).await;
                            continue;
                        }
                        return Err(ApiFailure::sync_busy());
                    }
                    return Err(ApiFailure::conflict(
                        "Nomor transaksi atau kunci sudah digunakan",
                    ));
                }
                return Err(ApiFailure::from(err));
            }
        }
    }

    Err(ApiFailure::sync_busy())
}

pub async fn refund_sale(
    db: &D1Database,
    claims: &SessionClaims,
    sale_id: &str,
    req: RefundSaleRequest,
) -> Result<(RefundSaleResponse, Option<SyncEventEnvelope>), ApiFailure> {
    if req.idempotency_key.trim().is_empty() || req.reason.trim().is_empty() {
        return Err(ApiFailure::bad_request(
            "idempotency_key and reason are required",
        ));
    }

    let bank_reference = req
        .bank_refund_reference
        .as_deref()
        .map(|value| expense_text(value, "Referensi transfer refund", 100))
        .transpose()?;
    if bank_reference.is_some() && !claims.role.has_permission(Permission::ManualBankPayment) {
        return Err(ApiFailure::forbidden(
            "Pencatatan refund bank memerlukan kasir berwenang",
        ));
    }

    let now = now_utc_rfc3339();
    let journal_id = new_uuid_v7();
    let event_id = new_uuid_v7();
    let audit_id = new_uuid_v7();

    for attempt in 0..SALE_ATTEMPTS {
        let last_seq = db
            .prepare(
                "SELECT last_seq FROM outlet_sync_state WHERE outlet_id = ?1 AND merchant_id = ?2 LIMIT 1",
            )
            .bind(&[d1_str(&claims.outlet_id), d1_str(&claims.merchant_id)])?
            .first::<SeqRow>(None)
            .await?
            .map(|r| r.last_seq)
            .unwrap_or(0);
        let next_seq = last_seq + 1;

        if let Some(existing) = db
            .prepare(
                "SELECT response_json, command_type FROM idempotency_keys WHERE merchant_id = ?1 AND idempotency_key = ?2 LIMIT 1",
            )
            .bind(&[d1_str(&claims.merchant_id), d1_str(&req.idempotency_key)])?
            .first::<IdemRow>(None)
            .await?
        {
            if existing.command_type.as_deref() != Some("REFUND_SALE") {
                return Err(ApiFailure::conflict("Kunci idempotensi sudah digunakan untuk operasi lain"));
            }
            let mut resp: RefundSaleResponse = serde_json::from_str(&existing.response_json)
                .map_err(|e| ApiFailure::internal(e.to_string()))?;
            let in_scope = db.prepare("SELECT id FROM sales_transactions WHERE id = ?1 AND merchant_id = ?2 AND outlet_id = ?3")
                .bind(&[d1_str(sale_id), d1_str(&claims.merchant_id), d1_str(&claims.outlet_id)])?
                .first::<String>(Some("id")).await?;
            if resp.original_transaction_id != sale_id || in_scope.is_none() || resp.bank_refund_reference != bank_reference {
                return Err(ApiFailure::conflict("Kunci idempotensi sudah digunakan untuk transaksi lain"));
            }
            resp.deduplicated = true;
            return Ok((resp, None));
        }

        #[derive(Deserialize)]
        struct SaleHeadRow {
            id: String,
            receipt_number: String,
            payment_method: String,
            status: String,
            subtotal_idr: i64,
            discount_idr: i64,
            tax_idr: i64,
            grand_total_idr: i64,
            total_cogs_idr: i64,
            bank_amount_idr: i64,
        }
        let sale = db
            .prepare(
                "SELECT s.id, s.receipt_number, s.status, s.payment_method, s.subtotal_idr, s.discount_idr,
                    s.tax_idr, s.grand_total_idr, s.total_cogs_idr, COALESCE(p.amount_idr,0) AS bank_amount_idr
                 FROM sales_transactions s LEFT JOIN payments p ON p.transaction_id=s.id AND p.method IN ('BANK_TRANSFER','QRIS_STATIC_MANUAL','CARD','E_WALLET')
                    AND p.merchant_id=s.merchant_id AND p.outlet_id=s.outlet_id AND p.bank_reference IS NOT NULL
                 WHERE s.id = ?1 AND s.merchant_id = ?2 AND s.outlet_id = ?3 LIMIT 1",
            )
            .bind(&[
                d1_str(sale_id),
                d1_str(&claims.merchant_id),
                d1_str(&claims.outlet_id),
            ])?
            .first::<SaleHeadRow>(None)
            .await?
            .ok_or_else(|| ApiFailure::not_found("Sale transaction not found"))?;

        if sale.status == "REFUNDED" {
            return Err(ApiFailure::conflict("Transaksi sudah pernah direfund"));
        }

        let split = sale.payment_method != "CASH";
        if split {
            if bank_reference.is_none() {
                return Err(ApiFailure::bad_request(
                    "Isi referensi transfer pengembalian dana yang sudah dilakukan",
                ));
            }
            if sale.bank_amount_idr <= 0
                || sale.bank_amount_idr > sale.grand_total_idr
                || (sale.payment_method == "SPLIT") != (sale.bank_amount_idr < sale.grand_total_idr)
            {
                return Err(ApiFailure::internal(
                    "Rincian transfer transaksi tidak lengkap",
                ));
            }
        } else if bank_reference.is_some() {
            return Err(ApiFailure::bad_request(
                "Referensi refund bank hanya berlaku untuk pembayaran gabungan",
            ));
        }

        #[derive(Deserialize)]
        struct SaleItemRow {
            product_id: String,
            quantity_milli: i64,
            unit_cost_idr: i64,
            current_stock_milli: i64,
        }
        let items = db
            .prepare(
                "SELECT i.product_id, -i.quantity_delta_milli AS quantity_milli, i.unit_cost_idr,
                    COALESCE(b.quantity_milli,0) AS current_stock_milli
                 FROM inventory_movements i LEFT JOIN inventory_balances b
                 ON b.merchant_id=i.merchant_id AND b.outlet_id=i.outlet_id AND b.product_id=i.product_id
                 WHERE i.reference_id=?1 AND i.merchant_id=?2 AND i.outlet_id=?3 AND i.movement_type='SALE_OUT'",
            )
            .bind(&[
                d1_str(sale_id),
                d1_str(&claims.merchant_id),
                d1_str(&claims.outlet_id),
            ])?
            .all()
            .await?
            .results::<SaleItemRow>()?;

        let net_revenue = MoneyIdr(sale.subtotal_idr - sale.discount_idr);
        let journal = build_refund_journal(
            &sale.id,
            &sale.receipt_number,
            net_revenue,
            MoneyIdr(sale.tax_idr),
            MoneyIdr(sale.total_cogs_idr),
            MoneyIdr(sale.bank_amount_idr),
        )
        .map_err(|e| ApiFailure::internal(e.to_string()))?;

        let mut restored_map: HashMap<String, i64> = HashMap::new();
        for it in &items {
            let entry = restored_map
                .entry(it.product_id.clone())
                .or_insert(it.current_stock_milli);
            *entry += it.quantity_milli;
        }
        let restored_stock: Vec<ProductStockSnapshot> = restored_map
            .into_iter()
            .map(|(product_id, stock_milli)| ProductStockSnapshot {
                product_id,
                stock_milli,
                reconciliation_required: stock_milli < 0,
            })
            .collect();

        let response = RefundSaleResponse {
            deduplicated: false,
            original_transaction_id: sale.id.clone(),
            refund_journal_entry_id: journal_id.clone(),
            refunded_amount_idr: sale.grand_total_idr,
            bank_refund_reference: bank_reference.clone(),
            restored_stock: restored_stock.clone(),
            outlet_seq: next_seq,
        };
        let response_json =
            serde_json::to_string(&response).map_err(|e| ApiFailure::internal(e.to_string()))?;

        let event_payload =
            serde_json::to_value(&response).map_err(|e| ApiFailure::internal(e.to_string()))?;
        let envelope = SyncEventEnvelope {
            event_id: event_id.clone(),
            outlet_seq: next_seq,
            merchant_id: claims.merchant_id.clone(),
            outlet_id: claims.outlet_id.clone(),
            device_id: claims.device_id.clone(),
            actor_id: claims.user_id.clone(),
            event_type: "SaleRefunded".into(),
            schema_version: 1,
            entity_id: sale.id.clone(),
            entity_version: 2,
            client_timestamp: now.clone(),
            accepted_at: now.clone(),
            idempotency_key: req.idempotency_key.clone(),
            payload: event_payload.clone(),
        };

        let mut stmts = Vec::with_capacity(14 + items.len() * 2);
        stmts.push(
            db.prepare(
                "UPDATE outlet_sync_state SET last_seq = ?1, updated_at = ?2 WHERE outlet_id = ?3 AND merchant_id = ?4",
            )
            .bind(&[
                d1_i64(next_seq)?,
                d1_str(&now),
                d1_str(&claims.outlet_id),
                d1_str(&claims.merchant_id),
            ])?,
        );
        if let Some(reference) = &bank_reference {
            stmts.push(db.prepare(
                "INSERT INTO sale_bank_refunds (sale_id,merchant_id,outlet_id,bank_reference,amount_idr,recorded_by,device_id,recorded_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8)"
            ).bind(&[
                d1_str(&sale.id), d1_str(&claims.merchant_id), d1_str(&claims.outlet_id), d1_str(reference),
                d1_i64(sale.bank_amount_idr)?, d1_str(&claims.user_id), d1_str(&claims.device_id), d1_str(&now),
            ])?);
        }
        stmts.push(
            db.prepare(
                "UPDATE sales_transactions SET status = 'REFUNDED', payment_verification = 'REFUNDED' \
                 WHERE id = ?1 AND merchant_id = ?2 AND outlet_id = ?3",
            )
            .bind(&[
                d1_str(&sale.id),
                d1_str(&claims.merchant_id),
                d1_str(&claims.outlet_id),
            ])?,
        );

        if sale.payment_method == "CASH" || sale.payment_method == "SPLIT" {
            stmts.push(payment_entry(
                db,
                claims,
                DrawerPayment {
                    kind: "REFUND",
                    amount_idr: sale.grand_total_idr - sale.bank_amount_idr,
                    transaction_id: &sale.id,
                    shift_id: None,
                    is_offline: false,
                    at: &now,
                },
            )?);
        }

        for it in &items {
            let mov_id = new_uuid_v7();
            stmts.push(
                db.prepare(
                    "INSERT INTO inventory_movements (id, merchant_id, outlet_id, product_id, movement_type, quantity_delta_milli, unit_cost_idr, reference_id, note, actor_user_id, created_at) \
                     VALUES (?1, ?2, ?3, ?4, 'REFUND_IN', ?5, ?6, ?7, ?8, ?9, ?10)",
                )
                .bind(&[
                    d1_str(&mov_id),
                    d1_str(&claims.merchant_id),
                    d1_str(&claims.outlet_id),
                    d1_str(&it.product_id),
                    d1_i64(it.quantity_milli)?,
                    d1_i64(it.unit_cost_idr)?,
                    d1_str(&sale.id),
                    d1_str(req.reason.trim()),
                    d1_str(&claims.user_id),
                    d1_str(&now),
                ])?,
            );
            stmts.push(
                db.prepare(
                    "UPDATE inventory_balances SET quantity_milli = quantity_milli + ?1, updated_at = ?2 \
                     WHERE merchant_id = ?3 AND outlet_id = ?4 AND product_id = ?5",
                )
                .bind(&[
                    d1_i64(it.quantity_milli)?,
                    d1_str(&now),
                    d1_str(&claims.merchant_id),
                    d1_str(&claims.outlet_id),
                    d1_str(&it.product_id),
                ])?,
            );
        }

        append_journal_stmts(
            db,
            &mut stmts,
            &journal_id,
            &claims.merchant_id,
            &claims.outlet_id,
            &journal,
            &now,
        )?;

        stmts.push(
            db.prepare(
                "INSERT INTO event_outbox (event_id, merchant_id, outlet_id, outlet_seq, device_id, actor_id, event_type, schema_version, entity_id, entity_version, client_timestamp, accepted_at, idempotency_key, payload_json) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'SaleRefunded', 1, ?7, 2, ?8, ?8, ?9, ?10)",
            )
            .bind(&[
                d1_str(&event_id),
                d1_str(&claims.merchant_id),
                d1_str(&claims.outlet_id),
                d1_i64(next_seq)?,
                d1_str(&claims.device_id),
                d1_str(&claims.user_id),
                d1_str(&sale.id),
                d1_str(&now),
                d1_str(&req.idempotency_key),
                d1_str(&event_payload.to_string()),
            ])?,
        );
        stmts.push(
            db.prepare(
                "INSERT INTO audit_events (id, merchant_id, outlet_id, actor_user_id, device_id, action, entity_type, entity_id, details_json, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, 'SALE_REFUNDED', 'sale', ?6, ?7, ?8)",
            )
            .bind(&[
                d1_str(&audit_id),
                d1_str(&claims.merchant_id),
                d1_str(&claims.outlet_id),
                d1_str(&claims.user_id),
                d1_str(&claims.device_id),
                d1_str(&sale.id),
                d1_str(&serde_json::json!({"reason": req.reason.trim(), "amount_idr": sale.grand_total_idr, "bank_refund_reference": bank_reference}).to_string()),
                d1_str(&now),
            ])?,
        );
        stmts.push(
            db.prepare(
                "INSERT INTO idempotency_keys (merchant_id, idempotency_key, command_type, response_json, created_at) \
                 VALUES (?1, ?2, 'REFUND_SALE', ?3, ?4)",
            )
            .bind(&[
                d1_str(&claims.merchant_id),
                d1_str(&req.idempotency_key),
                d1_str(&response_json),
                d1_str(&now),
            ])?,
        );

        match db.batch(stmts).await {
            Ok(_) => return Ok((response, Some(envelope))),
            Err(err) if is_sequence_conflict(&err.to_string()) => {
                if attempt + 1 < SALE_ATTEMPTS {
                    wait_for_sale_slot(attempt).await;
                    continue;
                }
                return Err(ApiFailure::sync_busy());
            }
            Err(err) if err.to_string().contains("sale_bank_refund_ineligible") => {
                return Err(ApiFailure::conflict(
                    "Refund tidak memenuhi syarat atau sudah dicatat",
                ));
            }
            Err(err) if err.to_string().contains("sale_bank_refunds.") => {
                return Err(ApiFailure::conflict(
                    "Referensi transfer refund sudah dipakai",
                ));
            }
            Err(err) => return Err(ApiFailure::from(err)),
        }
    }

    Err(ApiFailure::sync_busy())
}

// ============================================================================
// Sync Pull, Sales Listing, Ledgers & Authoritative Financial Reports
// ============================================================================

pub async fn pull_sync_events(
    db: &D1Database,
    claims: &SessionClaims,
    after_seq: i64,
    limit: i64,
) -> Result<SyncPullResponse, ApiFailure> {
    let clamped_limit = limit.clamp(1, 200);
    let latest_seq = db
        .prepare(
            "SELECT last_seq FROM outlet_sync_state WHERE outlet_id = ?1 AND merchant_id = ?2 LIMIT 1",
        )
        .bind(&[d1_str(&claims.outlet_id), d1_str(&claims.merchant_id)])?
        .first::<SeqRow>(None)
        .await?
        .map(|r| r.last_seq)
        .unwrap_or(0);

    let rows = db
        .prepare(
            "SELECT event_id, outlet_seq, merchant_id, outlet_id, device_id, actor_id, event_type, \
                    schema_version, entity_id, entity_version, client_timestamp, accepted_at, \
                    idempotency_key, payload_json \
             FROM event_outbox \
             WHERE merchant_id = ?1 AND outlet_id = ?2 AND outlet_seq > ?3 \
             ORDER BY outlet_seq ASC LIMIT ?4",
        )
        .bind(&[
            d1_str(&claims.merchant_id),
            d1_str(&claims.outlet_id),
            d1_i64(after_seq)?,
            d1_i64(clamped_limit)?,
        ])?
        .all()
        .await?
        .results::<EventDbRow>()?;

    let mut events = Vec::with_capacity(rows.len());
    for r in rows {
        let payload = serde_json::from_str(&r.payload_json).unwrap_or(serde_json::Value::Null);
        events.push(SyncEventEnvelope {
            event_id: r.event_id,
            outlet_seq: r.outlet_seq,
            merchant_id: r.merchant_id,
            outlet_id: r.outlet_id,
            device_id: r.device_id,
            actor_id: r.actor_id,
            event_type: r.event_type,
            schema_version: r.schema_version,
            entity_id: r.entity_id,
            entity_version: r.entity_version,
            client_timestamp: r.client_timestamp,
            accepted_at: r.accepted_at,
            idempotency_key: r.idempotency_key,
            payload,
        });
    }

    Ok(SyncPullResponse {
        merchant_id: claims.merchant_id.clone(),
        outlet_id: claims.outlet_id.clone(),
        after_seq,
        latest_outlet_seq: latest_seq,
        events,
    })
}

pub async fn list_sales(
    db: &D1Database,
    claims: &SessionClaims,
    before_seq: Option<i64>,
    limit: i64,
    sale_id: Option<&str>,
) -> Result<Vec<SaleTransactionDto>, ApiFailure> {
    #[derive(Deserialize)]
    struct SaleRow {
        id: String,
        receipt_number: String,
        merchant_id: String,
        outlet_id: String,
        device_id: String,
        cashier_user_id: String,
        idempotency_key: String,
        held_cart_id: Option<String>,
        payment_method: String,
        bank_amount_idr: Option<i64>,
        bank_reference: Option<String>,
        bank_refund_reference: Option<String>,
        status: String,
        subtotal_idr: i64,
        discount_idr: i64,
        tax_idr: i64,
        grand_total_idr: i64,
        total_cogs_idr: i64,
        gross_profit_idr: i64,
        cash_tendered_idr: i64,
        change_idr: i64,
        was_offline: i64,
        reconciliation_required: i64,
        note: Option<String>,
        outlet_seq: i64,
        client_created_at: String,
        accepted_at: String,
    }
    let rows = db
        .prepare(
            "SELECT s.id,s.receipt_number,s.merchant_id,s.outlet_id,s.device_id,s.cashier_user_id,s.idempotency_key,
                    s.held_cart_id,s.status,s.payment_method,s.subtotal_idr,s.discount_idr,s.tax_idr,s.grand_total_idr,
                    s.total_cogs_idr,s.gross_profit_idr,s.cash_tendered_idr,s.change_idr,s.was_offline,
                    s.reconciliation_required,s.note,s.outlet_seq,s.client_created_at,s.accepted_at,
                    p.amount_idr AS bank_amount_idr,p.bank_reference,b.bank_reference AS bank_refund_reference
             FROM sales_transactions s
             LEFT JOIN payments p ON p.transaction_id=s.id AND p.method IN ('BANK_TRANSFER','QRIS_STATIC_MANUAL','CARD','E_WALLET') AND p.bank_reference IS NOT NULL
                AND p.merchant_id=s.merchant_id AND p.outlet_id=s.outlet_id
             LEFT JOIN sale_bank_refunds b ON b.sale_id=s.id AND b.merchant_id=s.merchant_id AND b.outlet_id=s.outlet_id
             WHERE s.merchant_id = ?1 AND s.outlet_id = ?2
               AND (?3 IS NULL OR s.outlet_seq < ?3) AND (?4 IS NULL OR s.id = ?4)
             ORDER BY s.outlet_seq DESC LIMIT ?5",
        )
        .bind(&[d1_str(&claims.merchant_id), d1_str(&claims.outlet_id),
            before_seq.map(d1_i64).transpose()?.unwrap_or(JsValue::NULL),
            d1_opt_str(sale_id), d1_i64(limit)?])?
        .all()
        .await?
        .results::<SaleRow>()?;

    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let ids = serde_json::to_string(&rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>())
        .map_err(|_| ApiFailure::internal("Tidak dapat memuat baris transaksi"))?;
    #[derive(Deserialize)]
    struct ItemRow {
        transaction_id: String,
        product_id: String,
        sku: String,
        product_name: String,
        unit: String,
        quantity_milli: i64,
        unit_price_idr: i64,
        unit_cost_idr: i64,
        discount_idr: i64,
        line_total_idr: i64,
        line_cogs_idr: i64,
    }
    let item_rows = db
        .prepare(
            "SELECT i.transaction_id, i.product_id, i.sku, i.product_name, i.unit, i.quantity_milli, \
                    i.unit_price_idr, i.unit_cost_idr, i.discount_idr, i.line_total_idr, i.line_cogs_idr \
             FROM sales_transaction_items i \
             JOIN sales_transactions t ON t.id = i.transaction_id \
             WHERE i.merchant_id = ?1 AND t.merchant_id = ?1 AND t.outlet_id = ?2 \
               AND i.transaction_id IN (SELECT value FROM json_each(?3)) ORDER BY i.id",
        )
        .bind(&[d1_str(&claims.merchant_id), d1_str(&claims.outlet_id), d1_str(&ids)])?
        .all()
        .await?
        .results::<ItemRow>()?;

    let mut items_by_tx: HashMap<String, Vec<SaleItemReceiptDto>> = HashMap::new();
    for ir in item_rows {
        items_by_tx
            .entry(ir.transaction_id)
            .or_default()
            .push(SaleItemReceiptDto {
                product_id: ir.product_id,
                sku: ir.sku,
                name: ir.product_name,
                unit: ir.unit,
                quantity_milli: ir.quantity_milli,
                unit_price_idr: ir.unit_price_idr,
                unit_cost_idr: ir.unit_cost_idr,
                discount_idr: ir.discount_idr,
                line_total_idr: ir.line_total_idr,
                line_cogs_idr: ir.line_cogs_idr,
            });
    }

    rows.into_iter()
        .map(|r| {
            Ok(SaleTransactionDto {
                items: items_by_tx.remove(&r.id).unwrap_or_default(),
                id: r.id,
                receipt_number: r.receipt_number,
                merchant_id: r.merchant_id,
                outlet_id: r.outlet_id,
                device_id: r.device_id,
                cashier_user_id: r.cashier_user_id,
                idempotency_key: r.idempotency_key,
                held_cart_id: r.held_cart_id,
                payment_verification: if r.status == "REFUNDED" {
                    PaymentVerificationState::Refunded
                } else if r.payment_method != "CASH" {
                    PaymentVerificationState::ManuallyConfirmed
                } else {
                    PaymentVerificationState::PaidVerified
                },
                status: r.status,
                sync_state: if r.reconciliation_required == 1 {
                    OfflineTxState::ReconciliationRequired
                } else {
                    OfflineTxState::CloudConfirmed
                },
                payment_method: serde_json::from_value(serde_json::Value::String(
                    r.payment_method.clone(),
                ))
                .map_err(|_| ApiFailure::internal("Metode transaksi tidak dikenal"))?,
                bank_tender: r.bank_amount_idr.zip(r.bank_reference).map(
                    |(amount_idr, reference)| BankTender {
                        full_method: if r.payment_method == "SPLIT" {
                            None
                        } else {
                            serde_json::from_value(serde_json::Value::String(
                                r.payment_method.clone(),
                            ))
                            .ok()
                        },
                        amount_idr,
                        reference,
                    },
                ),
                bank_refund_reference: r.bank_refund_reference,
                subtotal_idr: r.subtotal_idr,
                discount_idr: r.discount_idr,
                tax_idr: r.tax_idr,
                grand_total_idr: r.grand_total_idr,
                total_cogs_idr: r.total_cogs_idr,
                gross_profit_idr: r.gross_profit_idr,
                cash_tendered_idr: r.cash_tendered_idr,
                change_idr: r.change_idr,
                was_offline: r.was_offline == 1,
                reconciliation_required: r.reconciliation_required == 1,
                note: r.note,
                client_created_at: r.client_created_at,
                accepted_at: r.accepted_at,
                outlet_seq: r.outlet_seq,
            })
        })
        .collect()
}

pub async fn get_financial_report_summary(
    db: &D1Database,
    claims: &SessionClaims,
) -> Result<FinancialReportSummaryDto, ApiFailure> {
    let latest_seq = db
        .prepare(
            "SELECT last_seq FROM outlet_sync_state WHERE outlet_id = ?1 AND merchant_id = ?2 LIMIT 1",
        )
        .bind(&[d1_str(&claims.outlet_id), d1_str(&claims.merchant_id)])?
        .first::<SeqRow>(None)
        .await?
        .map(|r| r.last_seq)
        .unwrap_or(0);

    #[derive(Deserialize)]
    struct SalesAgg {
        sales_count: i64,
        refunded_count: i64,
        pending_reconciliation_sales: i64,
    }
    let sales_agg = db
        .prepare(
            "SELECT \
                COALESCE(SUM(CASE WHEN status = 'COMPLETED' THEN 1 ELSE 0 END), 0) AS sales_count, \
                COALESCE(SUM(CASE WHEN status = 'REFUNDED' THEN 1 ELSE 0 END), 0) AS refunded_count, \
                COALESCE(SUM(CASE WHEN reconciliation_required = 1 THEN 1 ELSE 0 END), 0) AS pending_reconciliation_sales \
             FROM sales_transactions WHERE merchant_id = ?1 AND outlet_id = ?2",
        )
        .bind(&[d1_str(&claims.merchant_id), d1_str(&claims.outlet_id)])?
        .first::<SalesAgg>(None)
        .await?
        .unwrap_or(SalesAgg {
            sales_count: 0,
            refunded_count: 0,
            pending_reconciliation_sales: 0,
        });

    #[derive(Deserialize)]
    struct AcctAggRow {
        code: String,
        name: String,
        category: String,
        debit_total_idr: i64,
        credit_total_idr: i64,
    }
    let acct_rows = db
        .prepare(
            "SELECT a.code, a.name, a.category, \
                    COALESCE(SUM(l.debit_idr), 0) AS debit_total_idr, \
                    COALESCE(SUM(l.credit_idr), 0) AS credit_total_idr \
             FROM accounts a \
             LEFT JOIN journal_lines l \
               ON l.merchant_id = a.merchant_id AND l.outlet_id = ?2 AND l.account_code = a.code \
             WHERE a.merchant_id = ?1 \
             GROUP BY a.code, a.name, a.category \
             ORDER BY a.code ASC",
        )
        .bind(&[d1_str(&claims.merchant_id), d1_str(&claims.outlet_id)])?
        .all()
        .await?
        .results::<AcctAggRow>()?;

    let mut trial_debit = 0_i64;
    let mut trial_credit = 0_i64;
    let mut cash_balance = 0_i64;
    let mut inventory_value = 0_i64;
    let mut gross_sales = 0_i64;
    let mut returns = 0_i64;
    let mut total_cogs = 0_i64;
    let mut tax_collected = 0_i64;

    let mut accounts = Vec::with_capacity(acct_rows.len());
    for a in acct_rows {
        trial_debit += a.debit_total_idr;
        trial_credit += a.credit_total_idr;
        let net_balance = match a.category.as_str() {
            "ASSET" | "EXPENSE" => a.debit_total_idr - a.credit_total_idr,
            _ => a.credit_total_idr - a.debit_total_idr,
        };
        match a.code.as_str() {
            "1000" => cash_balance = a.debit_total_idr - a.credit_total_idr,
            "1200" => inventory_value = a.debit_total_idr - a.credit_total_idr,
            "2100" => tax_collected = a.credit_total_idr - a.debit_total_idr,
            "4000" => gross_sales = a.credit_total_idr - a.debit_total_idr,
            "4100" => returns = a.debit_total_idr - a.credit_total_idr,
            "5000" => total_cogs = a.debit_total_idr - a.credit_total_idr,
            _ => {}
        }
        accounts.push(AccountBalanceDto {
            code: a.code,
            name: a.name,
            category: a.category,
            debit_total_idr: a.debit_total_idr,
            credit_total_idr: a.credit_total_idr,
            net_balance_idr: net_balance,
        });
    }

    // Reconcile materialized inventory_balances against append-only inventory_movements
    #[derive(Deserialize)]
    struct DiscRow {
        discrepancy_count: i64,
    }
    let disc = db
        .prepare(
            "SELECT COUNT(*) AS discrepancy_count \
             FROM inventory_balances b \
             LEFT JOIN ( \
                SELECT product_id, COALESCE(SUM(quantity_delta_milli), 0) AS ledger_qty \
                FROM inventory_movements \
                WHERE merchant_id = ?1 AND outlet_id = ?2 \
                GROUP BY product_id \
             ) m ON m.product_id = b.product_id \
             WHERE b.merchant_id = ?1 AND b.outlet_id = ?2 \
               AND b.quantity_milli <> COALESCE(m.ledger_qty, 0)",
        )
        .bind(&[d1_str(&claims.merchant_id), d1_str(&claims.outlet_id)])?
        .first::<DiscRow>(None)
        .await?
        .map(|r| r.discrepancy_count)
        .unwrap_or(0);

    let net_revenue = gross_sales - returns;
    let gross_profit = net_revenue - total_cogs;

    Ok(FinancialReportSummaryDto {
        merchant_id: claims.merchant_id.clone(),
        outlet_id: claims.outlet_id.clone(),
        generated_at: now_utc_rfc3339(),
        latest_outlet_seq: latest_seq,
        sales_count: sales_agg.sales_count,
        refunded_count: sales_agg.refunded_count,
        gross_sales_idr: gross_sales,
        returns_idr: returns,
        net_revenue_idr: net_revenue,
        total_cogs_idr: total_cogs,
        gross_profit_idr: gross_profit,
        tax_collected_idr: tax_collected,
        cash_balance_idr: cash_balance,
        inventory_value_idr: inventory_value,
        trial_balance_debit_idr: trial_debit,
        trial_balance_credit_idr: trial_credit,
        trial_balance_balanced: trial_debit == trial_credit,
        inventory_ledger_reconciled: disc == 0,
        inventory_discrepancy_count: disc,
        pending_reconciliation_sales: sales_agg.pending_reconciliation_sales,
        accounts,
    })
}

pub async fn list_inventory_ledger(
    db: &D1Database,
    claims: &SessionClaims,
) -> Result<Vec<InventoryMovementDto>, ApiFailure> {
    let rows = db
        .prepare(
            "SELECT m.id, m.product_id, p.sku, p.name AS product_name, m.movement_type, \
                    m.quantity_delta_milli, m.unit_cost_idr, m.reference_id, m.note, m.created_at \
             FROM inventory_movements m \
             JOIN products p ON p.id = m.product_id AND p.merchant_id = m.merchant_id \
             WHERE m.merchant_id = ?1 AND m.outlet_id = ?2 \
             ORDER BY m.created_at DESC LIMIT 100",
        )
        .bind(&[d1_str(&claims.merchant_id), d1_str(&claims.outlet_id)])?
        .all()
        .await?
        .results::<InventoryMovementDto>()?;
    Ok(rows)
}

pub async fn list_journals(
    db: &D1Database,
    claims: &SessionClaims,
) -> Result<Vec<JournalEntryDto>, ApiFailure> {
    #[derive(Deserialize)]
    struct JHead {
        id: String,
        entry_type: String,
        reference_id: String,
        description: String,
        total_debit_idr: i64,
        total_credit_idr: i64,
        created_at: String,
    }
    let heads = db
        .prepare(
            "SELECT id, entry_type, reference_id, description, total_debit_idr, total_credit_idr, created_at \
             FROM journal_entries \
             WHERE merchant_id = ?1 AND outlet_id = ?2 \
             ORDER BY created_at DESC LIMIT 50",
        )
        .bind(&[d1_str(&claims.merchant_id), d1_str(&claims.outlet_id)])?
        .all()
        .await?
        .results::<JHead>()?;

    if heads.is_empty() {
        return Ok(Vec::new());
    }

    let head_ids = serde_json::to_string(&heads.iter().map(|h| h.id.as_str()).collect::<Vec<_>>())
        .map_err(|_| ApiFailure::internal("Tidak dapat memuat baris jurnal"))?;

    #[derive(Deserialize)]
    struct JLine {
        journal_entry_id: String,
        account_code: String,
        account_name: String,
        debit_idr: i64,
        credit_idr: i64,
    }
    let lines = db
        .prepare(
            "SELECT l.journal_entry_id, l.account_code, COALESCE(a.name, l.account_code) AS account_name, \
                    l.debit_idr, l.credit_idr \
             FROM journal_lines l \
             LEFT JOIN accounts a ON a.merchant_id = l.merchant_id AND a.code = l.account_code \
             WHERE l.merchant_id = ?1 AND l.outlet_id = ?2 \
               AND l.journal_entry_id IN (SELECT value FROM json_each(?3))",
        )
        .bind(&[
            d1_str(&claims.merchant_id),
            d1_str(&claims.outlet_id),
            d1_str(&head_ids),
        ])?
        .all()
        .await?
        .results::<JLine>()?;

    let mut line_map: HashMap<String, Vec<JournalLineDto>> = HashMap::new();
    for l in lines {
        line_map
            .entry(l.journal_entry_id)
            .or_default()
            .push(JournalLineDto {
                account_code: l.account_code,
                account_name: l.account_name,
                debit_idr: l.debit_idr,
                credit_idr: l.credit_idr,
            });
    }

    Ok(heads
        .into_iter()
        .map(|h| JournalEntryDto {
            lines: line_map.remove(&h.id).unwrap_or_default(),
            id: h.id,
            entry_type: h.entry_type,
            reference_id: h.reference_id,
            description: h.description,
            total_debit_idr: h.total_debit_idr,
            total_credit_idr: h.total_credit_idr,
            created_at: h.created_at,
        })
        .collect())
}
