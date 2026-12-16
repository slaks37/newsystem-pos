use newsystem_pos_domain::{
    can_supervise_cashier_shifts, validate_cashier_amount, validate_cashier_note,
};
use newsystem_pos_security::{enforce_permission, SessionClaims};
use newsystem_pos_shared_types::{
    new_uuid_v7, now_utc_rfc3339, ApproveCashierShift, CashierEntryKind, CashierShift,
    CashierShiftDetail, CashierShiftEntry, CashierShiftList, CashierShiftStatus, CloseCashierShift,
    OpenCashierShift, Permission, RecordCashierMovement,
};
use serde::{de::DeserializeOwned, Deserialize};
use wasm_bindgen::JsValue;
use worker::{D1Database, D1PreparedStatement, Method, Request, Response};

use crate::{
    db::{d1_i64, d1_opt_str, d1_str, ApiFailure},
    json_response,
};

const BASE_PATH: &str = "/api/v1/cashier/shifts";
const EXPECTED: &str =
    "opening_cash_idr + sales_idr + deposits_idr - refunds_idr - withdrawals_idr";
const REPORT_COLUMNS: &str = "s.id, s.outlet_id, s.cashier_user_id, u.name AS cashier_name,
    s.status, s.opening_cash_idr, s.sales_idr, s.refunds_idr, s.deposits_idr, s.withdrawals_idr, s.late_sales_idr,
    COALESCE(s.closing_expected_idr, s.opening_cash_idr + s.sales_idr + s.deposits_idr - s.refunds_idr - s.withdrawals_idr)
        AS expected_cash_idr,
    s.actual_cash_idr, s.actual_cash_idr - s.closing_expected_idr AS discrepancy_idr, s.opened_at,
    s.closed_at, s.approved_at, s.approved_by_user_id, s.approval_note";

fn valid_id(value: &str) -> bool {
    uuid::Uuid::parse_str(value)
        .is_ok_and(|id| !id.is_nil() && id.hyphenated().to_string() == value)
}

pub fn validate_shift_id(value: &str) -> Result<(), ApiFailure> {
    if valid_id(value) {
        Ok(())
    } else {
        Err(ApiFailure::bad_request(
            "ID shift atau kunci idempotensi tidak valid",
        ))
    }
}

fn scope(claims: &SessionClaims) -> [JsValue; 3] {
    [
        d1_str(&claims.merchant_id),
        d1_str(&claims.outlet_id),
        d1_str(&claims.user_id),
    ]
}

fn cursor(time: &str, id: &str) -> String {
    format!("{time}|{id}")
}

fn parse_cursor(req: &Request) -> Result<(Option<String>, Option<String>), ApiFailure> {
    let url = req.url()?;
    let Some((_, value)) = url.query_pairs().find(|(key, _)| key == "before") else {
        return Ok((None, None));
    };
    let (time, id) = value
        .split_once('|')
        .filter(|(time, id)| {
            time.len() <= 35 && chrono::DateTime::parse_from_rfc3339(time).is_ok() && valid_id(id)
        })
        .ok_or_else(|| ApiFailure::bad_request("Kursor shift tidak valid"))?;
    Ok((Some(time.to_owned()), Some(id.to_owned())))
}

async fn report_shift(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
) -> Result<CashierShift, ApiFailure> {
    let [merchant, outlet, user] = scope(claims);
    db.prepare(format!("SELECT {REPORT_COLUMNS} FROM cashier_shifts s JOIN users u ON u.id = s.cashier_user_id
        WHERE s.id = ?1 AND s.merchant_id = ?2 AND s.outlet_id = ?3 AND (s.cashier_user_id = ?4 OR ?5 = 1)"))
        .bind(&[d1_str(id), merchant, outlet, user, d1_i64(i64::from(can_supervise_cashier_shifts(claims.role)))?])?
        .first::<CashierShift>(None).await?
        .ok_or_else(|| ApiFailure::not_found("Shift kasir tidak ditemukan"))
}

async fn list_shifts(
    db: &D1Database,
    claims: &SessionClaims,
    req: &Request,
) -> Result<CashierShiftList, ApiFailure> {
    let (before, before_id) = parse_cursor(req)?;
    let [merchant, outlet, user] = scope(claims);
    let mut shifts = db
        .prepare(format!(
            "SELECT {REPORT_COLUMNS}
        FROM cashier_shifts s JOIN users u ON u.id = s.cashier_user_id
        WHERE s.merchant_id = ?1 AND s.outlet_id = ?2 AND (s.cashier_user_id = ?3 OR ?4 = 1)
          AND (?5 IS NULL OR (s.opened_at, s.id) < (?5, ?6))
        ORDER BY s.opened_at DESC, s.id DESC LIMIT 51"
        ))
        .bind(&[
            merchant.clone(),
            outlet.clone(),
            user.clone(),
            d1_i64(i64::from(can_supervise_cashier_shifts(claims.role)))?,
            d1_opt_str(before.as_deref()),
            d1_opt_str(before_id.as_deref()),
        ])?
        .all()
        .await?
        .results::<CashierShift>()?;
    let next_before = if shifts.len() > 50 {
        shifts.pop();
        shifts
            .last()
            .map(|shift| cursor(&shift.opened_at, &shift.id))
    } else {
        None
    };
    let active_shift = db.prepare(format!("SELECT {REPORT_COLUMNS}
        FROM cashier_shifts s JOIN users u ON u.id = s.cashier_user_id
        WHERE s.merchant_id = ?1 AND s.outlet_id = ?2 AND s.cashier_user_id = ?3 AND s.status = 'OPEN'"))
        .bind(&[merchant, outlet, user])?.first::<CashierShift>(None).await?;
    Ok(CashierShiftList {
        shifts,
        active_shift,
        next_before,
    })
}

async fn report_detail(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
    req: &Request,
) -> Result<CashierShiftDetail, ApiFailure> {
    #[derive(Deserialize)]
    struct Row {
        id: String,
        kind: CashierEntryKind,
        amount_idr: i64,
        transaction_id: Option<String>,
        late: i64,
        note: Option<String>,
        created_at: String,
    }
    let shift = report_shift(db, claims, id).await?;
    let (before, before_id) = parse_cursor(req)?;
    let mut entries = db
        .prepare(
            "SELECT id, kind, amount_idr, transaction_id, late, note, created_at
        FROM cashier_shift_entries WHERE shift_id = ?1 AND merchant_id = ?2 AND outlet_id = ?3
        AND (?4 IS NULL OR (created_at, id) < (?4, ?5))
        ORDER BY created_at DESC, id DESC LIMIT 101",
        )
        .bind(&[
            d1_str(id),
            d1_str(&claims.merchant_id),
            d1_str(&claims.outlet_id),
            d1_opt_str(before.as_deref()),
            d1_opt_str(before_id.as_deref()),
        ])?
        .all()
        .await?
        .results::<Row>()?;
    let next_before = if entries.len() > 100 {
        entries.pop();
        entries
            .last()
            .map(|entry| cursor(&entry.created_at, &entry.id))
    } else {
        None
    };
    let entries = entries
        .into_iter()
        .map(|entry| CashierShiftEntry {
            id: entry.id,
            kind: entry.kind,
            amount_idr: entry.amount_idr,
            transaction_id: entry.transaction_id,
            late: entry.late != 0,
            note: entry.note,
            created_at: entry.created_at,
        })
        .collect();
    Ok(CashierShiftDetail {
        shift,
        entries,
        next_before,
    })
}

async fn open_shift(
    db: &D1Database,
    claims: &SessionClaims,
    input: OpenCashierShift,
) -> Result<CashierShift, ApiFailure> {
    validate_shift_id(&input.idempotency_key)?;
    validate_cashier_amount(input.opening_cash_idr, true)?;
    let [merchant, outlet, user] = scope(claims);
    db.prepare(
        "INSERT INTO cashier_shifts
        (id, merchant_id, outlet_id, cashier_user_id, opened_device_id, opening_cash_idr, opened_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT DO NOTHING",
    )
    .bind(&[
        d1_str(&input.idempotency_key),
        merchant,
        outlet,
        user,
        d1_str(&claims.device_id),
        d1_i64(input.opening_cash_idr)?,
        d1_str(&now_utc_rfc3339()),
    ])?
    .run()
    .await?;
    match report_shift(db, claims, &input.idempotency_key).await {
        Ok(shift)
            if shift.cashier_user_id == claims.user_id
                && shift.opening_cash_idr == input.opening_cash_idr =>
        {
            Ok(shift)
        }
        Ok(_) | Err(ApiFailure { status: 404, .. }) => Err(ApiFailure::conflict(
            "Masih ada shift terbuka atau kunci pembukaan sudah digunakan",
        )),
        Err(error) => Err(error),
    }
}

async fn record_movement(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
    input: RecordCashierMovement,
) -> Result<CashierShift, ApiFailure> {
    validate_shift_id(&input.idempotency_key)?;
    validate_cashier_amount(input.amount_idr, false)?;
    let note = validate_cashier_note(&input.note)?;
    let shift = report_shift(db, claims, id).await?;
    if shift.cashier_user_id != claims.user_id {
        return Err(ApiFailure::forbidden(
            "Hanya kasir shift ini yang dapat mencatat setoran atau penarikan",
        ));
    }
    let [merchant, outlet, user] = scope(claims);
    let written = db.prepare("INSERT INTO cashier_shift_entries
        (id, shift_id, merchant_id, outlet_id, actor_user_id, device_id, kind, amount_idr, note, created_at)
        SELECT ?1, s.id, s.merchant_id, s.outlet_id, s.cashier_user_id, ?6, ?7, ?8, ?9, ?10
        FROM cashier_shifts s WHERE s.id = ?2 AND s.merchant_id = ?3 AND s.outlet_id = ?4
          AND s.cashier_user_id = ?5 AND s.status = 'OPEN'
          AND NOT EXISTS (SELECT 1 FROM cashier_shift_entries WHERE id = ?1)")
        .bind(&[d1_str(&input.idempotency_key), d1_str(id), merchant, outlet, user, d1_str(&claims.device_id),
            d1_str(input.kind.as_str()), d1_i64(input.amount_idr)?, d1_str(note), d1_str(&now_utc_rfc3339())])?.run().await;
    if let Err(error) = written {
        if error
            .to_string()
            .contains("cashier_drawer_insufficient_cash")
        {
            return Err(ApiFailure::conflict("Penarikan melebihi saldo laci kas"));
        }
        return Err(error.into());
    }
    let saved = db
        .prepare(
            "SELECT 1 AS saved FROM cashier_shift_entries WHERE id = ?1 AND shift_id = ?2
        AND actor_user_id = ?3 AND kind = ?4 AND amount_idr = ?5 AND note = ?6",
        )
        .bind(&[
            d1_str(&input.idempotency_key),
            d1_str(id),
            d1_str(&claims.user_id),
            d1_str(input.kind.as_str()),
            d1_i64(input.amount_idr)?,
            d1_str(note),
        ])?
        .first::<i64>(Some("saved"))
        .await?;
    if saved.is_none() {
        return Err(ApiFailure::conflict(
            "Shift sudah ditutup atau kunci pergerakan sudah digunakan",
        ));
    }
    report_shift(db, claims, id).await
}

async fn close_shift(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
    input: CloseCashierShift,
) -> Result<CashierShift, ApiFailure> {
    validate_shift_id(&input.idempotency_key)?;
    validate_cashier_amount(input.actual_cash_idr, true)?;
    let shift = report_shift(db, claims, id).await?;
    if shift.cashier_user_id != claims.user_id {
        return Err(ApiFailure::forbidden(
            "Hanya kasir shift ini yang dapat menghitung kas penutupan",
        ));
    }
    let [merchant, outlet, user] = scope(claims);
    db.prepare(format!("UPDATE cashier_shifts SET status = CASE WHEN ({EXPECTED}) = ?5 THEN 'CLOSED' ELSE 'REVIEW' END,
        actual_cash_idr = ?5, closing_expected_idr = ({EXPECTED}), closed_at = ?6, closed_device_id = ?7, close_key = ?8
        WHERE id = ?1 AND merchant_id = ?2 AND outlet_id = ?3 AND cashier_user_id = ?4 AND status = 'OPEN'"))
        .bind(&[d1_str(id), merchant, outlet, user, d1_i64(input.actual_cash_idr)?, d1_str(&now_utc_rfc3339()),
            d1_str(&claims.device_id), d1_str(&input.idempotency_key)])?.run().await?;
    let saved = db.prepare("SELECT close_key FROM cashier_shifts WHERE id = ?1 AND cashier_user_id = ?2 AND actual_cash_idr = ?3")
        .bind(&[d1_str(id), d1_str(&claims.user_id), d1_i64(input.actual_cash_idr)?])?.first::<String>(Some("close_key")).await?;
    if saved.as_deref() != Some(&input.idempotency_key) {
        return Err(ApiFailure::conflict(
            "Shift sudah ditutup dengan hitung kas lain",
        ));
    }
    report_shift(db, claims, id).await
}

async fn approve_shift(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
    input: ApproveCashierShift,
) -> Result<CashierShift, ApiFailure> {
    if !can_supervise_cashier_shifts(claims.role) {
        return Err(ApiFailure::forbidden(
            "Persetujuan selisih kas memerlukan supervisor atau pengelola",
        ));
    }
    validate_shift_id(&input.idempotency_key)?;
    let note = validate_cashier_note(&input.note)?;
    let shift = report_shift(db, claims, id).await?;
    if shift.cashier_user_id == claims.user_id {
        return Err(ApiFailure::forbidden(
            "Persetujuan harus dilakukan oleh petugas lain",
        ));
    }
    let [merchant, outlet, user] = scope(claims);
    db.prepare("UPDATE cashier_shifts SET status = 'CLOSED', approved_at = ?5, approved_by_user_id = ?4,
        approved_device_id = ?6, approval_note = ?7, approval_key = ?8
        WHERE id = ?1 AND merchant_id = ?2 AND outlet_id = ?3 AND cashier_user_id <> ?4 AND status = 'REVIEW'")
        .bind(&[d1_str(id), merchant, outlet, user, d1_str(&now_utc_rfc3339()), d1_str(&claims.device_id),
            d1_str(note), d1_str(&input.idempotency_key)])?.run().await?;
    let saved = db.prepare("SELECT approval_key FROM cashier_shifts WHERE id = ?1 AND approved_by_user_id = ?2 AND approval_note = ?3")
        .bind(&[d1_str(id), d1_str(&claims.user_id), d1_str(note)])?.first::<String>(Some("approval_key")).await?;
    if saved.as_deref() != Some(&input.idempotency_key) {
        return Err(ApiFailure::conflict("Shift tidak menunggu persetujuan ini"));
    }
    let result = report_shift(db, claims, id).await?;
    debug_assert_eq!(result.status, CashierShiftStatus::Closed);
    Ok(result)
}

pub fn is_route(path: &str) -> bool {
    path == BASE_PATH
        || path
            .strip_prefix(BASE_PATH)
            .is_some_and(|suffix| suffix.starts_with('/'))
}

async fn body<T: DeserializeOwned>(req: &mut Request) -> Result<T, ApiFailure> {
    req.json()
        .await
        .map_err(|_| ApiFailure::bad_request("Data shift tidak valid"))
}

pub async fn handle(
    req: &mut Request,
    db: &D1Database,
    claims: &SessionClaims,
    path: &str,
    method: &Method,
) -> Result<Response, ApiFailure> {
    enforce_permission(claims, Permission::SalesCreate)
        .map_err(|err| ApiFailure::forbidden(err.to_string()))?;
    let path = path.strip_prefix(BASE_PATH).unwrap_or_default();
    if path.is_empty() {
        return match method {
            Method::Get => Ok(json_response(200, &list_shifts(db, claims, req).await?)?),
            Method::Post => Ok(json_response(
                200,
                &open_shift(db, claims, body(req).await?).await?,
            )?),
            _ => Err(ApiFailure::not_found("Endpoint shift tidak ditemukan")),
        };
    }
    let suffix = path.strip_prefix('/').unwrap_or_default();
    let (id, action) = suffix.split_once('/').unwrap_or((suffix, ""));
    validate_shift_id(id)?;
    match (method, action) {
        (Method::Get, "") => Ok(json_response(
            200,
            &report_detail(db, claims, id, req).await?,
        )?),
        (Method::Post, "movements") => Ok(json_response(
            200,
            &record_movement(db, claims, id, body(req).await?).await?,
        )?),
        (Method::Post, "close") => Ok(json_response(
            200,
            &close_shift(db, claims, id, body(req).await?).await?,
        )?),
        (Method::Post, "approve") => Ok(json_response(
            200,
            &approve_shift(db, claims, id, body(req).await?).await?,
        )?),
        _ => Err(ApiFailure::not_found("Endpoint shift tidak ditemukan")),
    }
}

/// This statement belongs to the authoritative sale/refund batch. D1 matches the active cashier
/// inside the write transaction so the report cannot race with shift closure.
pub fn payment_entry(
    db: &D1Database,
    claims: &SessionClaims,
    payment: DrawerPayment<'_>,
) -> Result<D1PreparedStatement, ApiFailure> {
    let [merchant, outlet, user] = scope(claims);
    Ok(db.prepare("INSERT INTO cashier_shift_entries
        (id, shift_id, merchant_id, outlet_id, actor_user_id, device_id, kind, amount_idr, transaction_id, late, created_at)
        SELECT ?1, COALESCE(?9, active.id), ?2, ?3, ?4, ?5, ?6, ?7, ?8,
            CASE WHEN ?10 = 1 AND COALESCE(target.status, 'OPEN') <> 'OPEN' THEN 1 ELSE 0 END, ?11
        FROM (SELECT 1)
        LEFT JOIN cashier_shifts active ON active.merchant_id = ?2 AND active.outlet_id = ?3
          AND active.cashier_user_id = ?4 AND active.status = 'OPEN' AND ?10 = 0
        LEFT JOIN cashier_shifts target ON target.id = ?9 AND target.merchant_id = ?2
          AND target.outlet_id = ?3 AND target.cashier_user_id = ?4
        WHERE ?7 > 0 AND (?9 IS NOT NULL OR active.id IS NOT NULL)")
        .bind(&[d1_str(&new_uuid_v7()), merchant, outlet, user, d1_str(&claims.device_id), d1_str(payment.kind),
            d1_i64(payment.amount_idr)?, d1_str(payment.transaction_id), d1_opt_str(payment.shift_id),
            d1_i64(i64::from(payment.is_offline))?, d1_str(payment.at)])?)
}

pub struct DrawerPayment<'a> {
    pub kind: &'static str,
    pub amount_idr: i64,
    pub transaction_id: &'a str,
    pub shift_id: Option<&'a str>,
    pub is_offline: bool,
    pub at: &'a str,
}
