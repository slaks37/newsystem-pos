use newsystem_pos_domain::{expense_text, normalize_supplier_payment};
use newsystem_pos_finance::{accounts, BalancedJournal, JournalLineSpec};
use newsystem_pos_security::{enforce_permission, SessionClaims};
use newsystem_pos_shared_types::{
    new_uuid_v7, now_utc_rfc3339, MoneyIdr, Permission, RecordSupplierPayment,
    ReverseSupplierPayment, SupplierPayable, SupplierPayableDetail, SupplierPayablePage,
    SupplierPayment,
};
use serde::de::DeserializeOwned;
use worker::{D1Database, D1PreparedStatement, Method, Request, Response};

use crate::{
    db::{append_journal_stmts, d1_i64, d1_opt_str, d1_str, ApiFailure},
    json_response,
};

const BASE: &str = "/api/v1/finance/supplier-payables";
const PAYABLES: &str = "SELECT p.*,p.total_idr-p.paid_idr AS outstanding_idr FROM (
    SELECT o.id AS order_id,o.supplier_code,o.supplier_name,r.document_reference,o.received_at,o.total_idr,
        COALESCE((SELECT SUM(CASE WHEN e.reverses_id IS NULL THEN e.amount_idr ELSE -e.amount_idr END)
            FROM supplier_payment_entries e WHERE e.order_id=o.id),0) AS paid_idr
    FROM purchase_orders o JOIN purchase_receipts r ON r.order_id=o.id
    WHERE o.merchant_id=?1 AND o.outlet_id=?2 AND o.status='RECEIVED' AND o.total_idr>0";
const PAYMENTS: &str =
    "SELECT p.id,p.amount_idr,p.bank_reference,p.recorded_at,p.actor_id AS recorded_by,
    p.reverses_id,p.reversal_reason,r.recorded_at AS reversed_at
    FROM supplier_payment_entries p LEFT JOIN supplier_payment_entries r ON r.reverses_id=p.id";

fn is_id(value: &str) -> bool {
    uuid::Uuid::parse_str(value)
        .is_ok_and(|id| !id.is_nil() && id.hyphenated().to_string() == value)
}

fn check_id(value: &str) -> Result<(), ApiFailure> {
    if is_id(value) {
        Ok(())
    } else {
        Err(ApiFailure::bad_request(
            "ID atau kunci pembayaran tidak valid",
        ))
    }
}

fn missing() -> ApiFailure {
    ApiFailure::not_found("Utang atau pembayaran pemasok tidak ditemukan")
}

fn before(req: &Request) -> Result<(Option<String>, Option<String>), ApiFailure> {
    let url = req.url()?;
    let before = url
        .query_pairs()
        .find(|(key, _)| key == "before")
        .map(|(_, value)| value.into_owned());
    match before.as_deref() {
        None => Ok((None, None)),
        Some(cursor) => {
            let (time, id) = cursor
                .split_once('|')
                .filter(|(time, id)| {
                    time.len() <= 35
                        && chrono::DateTime::parse_from_rfc3339(time).is_ok()
                        && is_id(id)
                })
                .ok_or_else(|| ApiFailure::bad_request("Kursor pembayaran tidak valid"))?;
            Ok((Some(time.into()), Some(id.into())))
        }
    }
}

fn payable_query(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
) -> Result<D1PreparedStatement, ApiFailure> {
    Ok(db.prepare(format!("{PAYABLES} AND o.id=?3) p")).bind(&[
        d1_str(&claims.merchant_id),
        d1_str(&claims.outlet_id),
        d1_str(id),
    ])?)
}

async fn find(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
) -> Result<SupplierPayable, ApiFailure> {
    payable_query(db, claims, id)?
        .first(None)
        .await?
        .ok_or_else(missing)
}

async fn list(
    db: &D1Database,
    claims: &SessionClaims,
    req: &Request,
) -> Result<SupplierPayablePage, ApiFailure> {
    let (time, id) = before(req)?;
    let mut payables = db.prepare(format!("{PAYABLES}
        AND (?3 IS NULL OR (o.received_at,o.id)<(?3,?4))
        ORDER BY o.received_at DESC,o.id DESC LIMIT 51) p ORDER BY p.received_at DESC,p.order_id DESC"))
        .bind(&[d1_str(&claims.merchant_id),d1_str(&claims.outlet_id),d1_opt_str(time.as_deref()),d1_opt_str(id.as_deref())])?
        .all().await?.results::<SupplierPayable>()?;
    let next_before = if payables.len() > 50 {
        payables.pop();
        payables
            .last()
            .map(|p| format!("{}|{}", p.received_at, p.order_id))
    } else {
        None
    };
    Ok(SupplierPayablePage {
        payables,
        next_before,
    })
}

async fn detail(
    db: &D1Database,
    claims: &SessionClaims,
    order: &str,
    cursor: (Option<String>, Option<String>),
) -> Result<SupplierPayableDetail, ApiFailure> {
    let (time, id) = cursor;
    let history = db
        .prepare(format!(
            "{PAYMENTS}
        JOIN purchase_orders o ON o.id=p.order_id AND o.merchant_id=?4 AND o.outlet_id=?5
        WHERE p.order_id=?1 AND (?2 IS NULL OR (p.recorded_at,p.id)<(?2,?3))
        ORDER BY p.recorded_at DESC,p.id DESC LIMIT 51"
        ))
        .bind(&[
            d1_str(order),
            d1_opt_str(time.as_deref()),
            d1_opt_str(id.as_deref()),
            d1_str(&claims.merchant_id),
            d1_str(&claims.outlet_id),
        ])?;
    let reads = db
        .batch(vec![payable_query(db, claims, order)?, history])
        .await?;
    let [header, history] = reads.as_slice() else {
        return Err(ApiFailure::internal("Riwayat pembayaran tidak tersedia"));
    };
    let payable = header
        .results::<SupplierPayable>()?
        .pop()
        .ok_or_else(missing)?;
    let mut entries = history.results::<SupplierPayment>()?;
    let next_before = if entries.len() > 50 {
        entries.pop();
        entries
            .last()
            .map(|p| format!("{}|{}", p.recorded_at, p.id))
    } else {
        None
    };
    Ok(SupplierPayableDetail {
        payable,
        entries,
        next_before,
    })
}

struct PaymentPosting<'a> {
    order_id: &'a str,
    id: &'a str,
    amount_idr: i64,
    bank_reference: &'a str,
    reversal: Option<(&'a str, &'a str)>,
}

impl PaymentPosting<'_> {
    async fn post(
        &self,
        db: &D1Database,
        claims: &SessionClaims,
    ) -> Result<SupplierPayableDetail, ApiFailure> {
        let (reverses_id, reason) = self.reversal.unzip();
        let now = now_utc_rfc3339();
        let insert = db.prepare("INSERT INTO supplier_payment_entries (id,order_id,amount_idr,bank_reference,reverses_id,reversal_reason,
            actor_id,device_id,recorded_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)")
            .bind(&[d1_str(self.id),d1_str(self.order_id),d1_i64(self.amount_idr)?,d1_str(self.bank_reference),
              d1_opt_str(reverses_id),d1_opt_str(reason),d1_str(&claims.user_id),d1_str(&claims.device_id),d1_str(&now)])?;
        let (entry_type, description, debit, credit) = if self.reversal.is_some() {
            (
                "SUPPLIER_PAYMENT_REVERSAL",
                "Pembalik pembayaran pemasok",
                accounts::BANK_SETTLEMENT,
                accounts::ACCOUNTS_PAYABLE,
            )
        } else {
            (
                "SUPPLIER_PAYMENT",
                "Pembayaran pemasok melalui bank",
                accounts::ACCOUNTS_PAYABLE,
                accounts::BANK_SETTLEMENT,
            )
        };
        let amount = MoneyIdr(self.amount_idr);
        let journal = BalancedJournal::build(
            entry_type,
            self.id,
            description,
            vec![
                JournalLineSpec::debit(debit, amount),
                JournalLineSpec::credit(credit, amount),
            ],
        )
        .map_err(|error| ApiFailure::bad_request(error.to_string()))?;
        let mut batch = vec![insert];
        append_journal_stmts(
            db,
            &mut batch,
            &new_uuid_v7(),
            &claims.merchant_id,
            &claims.outlet_id,
            &journal,
            &now,
        )?;
        if let Err(error) = db.batch(batch).await {
            let message = error.to_string();
            if message.contains("supplier_payment_ineligible") {
                return Err(ApiFailure::forbidden(
                    "Pembayaran harus dicatat oleh petugas keuangan cabang",
                ));
            }
            let same = db.prepare(
                "SELECT 1 AS ok FROM supplier_payment_entries WHERE id=?1 AND order_id=?2 AND amount_idr=?3
                AND bank_reference=?4 COLLATE BINARY AND reverses_id IS ?5 AND reversal_reason IS ?6 AND actor_id=?7"
            ).bind(&[d1_str(self.id),d1_str(self.order_id),d1_i64(self.amount_idr)?,d1_str(self.bank_reference),
                d1_opt_str(reverses_id),d1_opt_str(reason),d1_str(&claims.user_id)])?.first::<i32>(Some("ok")).await?;
            if same.is_none() {
                return if message.contains("supplier_payment_reference_used") {
                    Err(ApiFailure::conflict(
                        "Referensi bank sudah tercatat pada pesanan ini",
                    ))
                } else if message.contains("supplier_payment_exceeds_balance") {
                    Err(ApiFailure::conflict("Pembayaran melebihi sisa utang"))
                } else if message.contains("supplier_payment_reversal_ineligible")
                    || message.contains("supplier_payment_entries.")
                {
                    Err(ApiFailure::conflict(
                        "Pembayaran sudah dibalik atau kunci sudah dipakai",
                    ))
                } else {
                    Err(error.into())
                };
            }
        }
        detail(db, claims, self.order_id, (None, None)).await
    }
}

async fn record(
    db: &D1Database,
    claims: &SessionClaims,
    order: &str,
    input: RecordSupplierPayment,
) -> Result<SupplierPayableDetail, ApiFailure> {
    let input = normalize_supplier_payment(input)?;
    check_id(&input.idempotency_key)?;
    find(db, claims, order).await?;
    PaymentPosting {
        order_id: order,
        id: &input.idempotency_key,
        amount_idr: input.amount_idr,
        bank_reference: &input.bank_reference,
        reversal: None,
    }
    .post(db, claims)
    .await
}

async fn reverse(
    db: &D1Database,
    claims: &SessionClaims,
    order: &str,
    payment_id: &str,
    input: ReverseSupplierPayment,
) -> Result<SupplierPayableDetail, ApiFailure> {
    check_id(payment_id)?;
    check_id(&input.idempotency_key)?;
    let reason = expense_text(&input.reason, "Alasan pembalik", 200)?;
    find(db, claims, order).await?;
    let original = db
        .prepare(format!(
            "{PAYMENTS} WHERE p.order_id=?1 AND p.id=?2 AND p.reverses_id IS NULL"
        ))
        .bind(&[d1_str(order), d1_str(payment_id)])?
        .first::<SupplierPayment>(None)
        .await?
        .ok_or_else(missing)?;
    PaymentPosting {
        order_id: order,
        id: &input.idempotency_key,
        amount_idr: original.amount_idr,
        bank_reference: &original.bank_reference,
        reversal: Some((payment_id, &reason)),
    }
    .post(db, claims)
    .await
}

async fn decode<T: DeserializeOwned>(req: &mut Request) -> Result<T, ApiFailure> {
    req.json()
        .await
        .map_err(|_| ApiFailure::bad_request("Data pembayaran pemasok tidak valid"))
}

pub fn is_route(path: &str) -> bool {
    path == BASE
        || path
            .strip_prefix(BASE)
            .is_some_and(|suffix| suffix.starts_with('/'))
}

pub async fn handle(
    req: &mut Request,
    db: &D1Database,
    claims: &SessionClaims,
    path: &str,
    method: &Method,
) -> Result<Response, ApiFailure> {
    let permission = if method == &Method::Get {
        Permission::FinanceRead
    } else {
        Permission::FinanceWrite
    };
    enforce_permission(claims, permission)
        .map_err(|error| ApiFailure::forbidden(error.to_string()))?;
    if path == BASE && method == &Method::Get {
        return Ok(json_response(200, &list(db, claims, req).await?)?);
    }
    let rest = path
        .strip_prefix(BASE)
        .and_then(|suffix| suffix.strip_prefix('/'))
        .ok_or_else(missing)?;
    let parts: Vec<_> = rest.split('/').collect();
    let response = match (method, parts.as_slice()) {
        (Method::Get, [id]) => {
            check_id(id)?;
            detail(db, claims, id, before(req)?).await?
        }
        (Method::Post, [id, "payments"]) => {
            check_id(id)?;
            record(db, claims, id, decode(req).await?).await?
        }
        (Method::Post, [id, "payments", payment_id, "reverse"]) => {
            check_id(id)?;
            reverse(db, claims, id, payment_id, decode(req).await?).await?
        }
        _ => return Err(missing()),
    };
    Ok(json_response(200, &response)?)
}
