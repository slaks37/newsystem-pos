use std::collections::BTreeMap;

use newsystem_pos_domain::{can_approve_purchase, received_average_cost, validate_purchase_lines};
use newsystem_pos_finance::{accounts, BalancedJournal, JournalLineSpec};
use newsystem_pos_security::{enforce_permission, SessionClaims};
use newsystem_pos_shared_types::{
    new_uuid_v7, now_utc_rfc3339, CreatePurchase, MoneyIdr, Permission, PurchaseLine,
    PurchaseOrder, PurchasePage, PurchaseStatus, PurchaseSummary, ReceivePurchase,
    SyncEventEnvelope, UpdatePurchaseStatus,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use worker::{D1Database, Env, Method, Request, Response};

use crate::{
    broadcast_outlet_event,
    db::{append_journal_stmts, d1_i64, d1_opt_str, d1_str, ApiFailure},
    json_response,
};

const BASE: &str = "/api/v1/inventory/purchases";
const HEADER: &str =
    "o.id,o.supplier_id,o.supplier_code,o.supplier_name,o.status,o.revision,o.note,
    o.total_idr,o.created_at,o.approved_at,o.received_at,r.document_reference,r.due_on";
const SOURCE: &str = "FROM purchase_orders o LEFT JOIN purchase_receipts r ON r.order_id=o.id";

fn valid_id(input: &str) -> bool {
    uuid::Uuid::parse_str(input)
        .is_ok_and(|id| !id.is_nil() && id.hyphenated().to_string() == input)
}
fn check_id(input: &str) -> Result<(), ApiFailure> {
    if valid_id(input) {
        Ok(())
    } else {
        Err(ApiFailure::bad_request(
            "ID pembelian atau kunci idempotensi tidak valid",
        ))
    }
}
fn not_found() -> ApiFailure {
    ApiFailure::not_found("Pesanan pembelian tidak ditemukan")
}
fn changed() -> ApiFailure {
    ApiFailure::conflict("Pesanan sudah berubah. Muat ulang sebelum melanjutkan.")
}
fn note(value: &str, label: &str, max: usize) -> Result<String, ApiFailure> {
    let value = value.trim();
    if value.is_empty() || value.len() > max || value.chars().any(char::is_control) {
        return Err(ApiFailure::bad_request(format!(
            "{label} wajib diisi hingga {max} byte"
        )));
    }
    Ok(value.to_owned())
}

async fn get(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
) -> Result<PurchaseOrder, ApiFailure> {
    let summary = db
        .prepare(format!(
            "SELECT {HEADER} {SOURCE}
        WHERE o.id=?1 AND o.merchant_id=?2 AND o.outlet_id=?3"
        ))
        .bind(&[
            d1_str(id),
            d1_str(&claims.merchant_id),
            d1_str(&claims.outlet_id),
        ])?
        .first::<PurchaseSummary>(None)
        .await?
        .ok_or_else(not_found)?;
    let lines = db.prepare("SELECT l.product_id,l.sku,l.name,l.unit,l.quantity_milli,l.unit_cost_idr,l.line_total_idr
        FROM purchase_order_lines l JOIN purchase_orders o ON o.id=l.order_id
        WHERE l.order_id=?1 AND o.merchant_id=?2 AND o.outlet_id=?3 ORDER BY l.sku,l.product_id")
        .bind(&[d1_str(id),d1_str(&claims.merchant_id),d1_str(&claims.outlet_id)])?
        .all().await?.results::<PurchaseLine>()?;
    Ok(PurchaseOrder { summary, lines })
}

async fn list(
    db: &D1Database,
    claims: &SessionClaims,
    req: &Request,
) -> Result<PurchasePage, ApiFailure> {
    let url = req.url()?;
    let by_due_date = url
        .query_pairs()
        .any(|(key, value)| key == "sort" && value == "due_on");
    let cursor = url
        .query_pairs()
        .find(|(key, _)| key == "before")
        .map(|(_, value)| value.into_owned());
    let (time, id) = match cursor.as_deref() {
        None => (None, None),
        Some(value) => {
            let (time, id) = value
                .split_once('|')
                .filter(|(time, id)| {
                    valid_id(id)
                        && if by_due_date {
                            crate::crm::valid_due_date(time)
                        } else {
                            time.len() <= 35 && chrono::DateTime::parse_from_rfc3339(time).is_ok()
                        }
                })
                .ok_or_else(|| ApiFailure::bad_request("Kursor pembelian tidak valid"))?;
            (Some(time), Some(id))
        }
    };
    let position = if by_due_date {
        "AND r.due_on IS NOT NULL AND (?3 IS NULL OR (r.due_on,o.id)>(?3,?4))
         ORDER BY r.due_on,o.id LIMIT 51"
    } else {
        "AND (?3 IS NULL OR (o.created_at,o.id)<(?3,?4))
         ORDER BY o.created_at DESC,o.id DESC LIMIT 51"
    };
    let mut orders = db
        .prepare(format!(
            "SELECT {HEADER} {SOURCE} WHERE o.merchant_id=?1 AND o.outlet_id=?2 {position}",
        ))
        .bind(&[
            d1_str(&claims.merchant_id),
            d1_str(&claims.outlet_id),
            d1_opt_str(time),
            d1_opt_str(id),
        ])?
        .all()
        .await?
        .results::<PurchaseSummary>()?;
    let next_before = if orders.len() > 50 {
        orders.pop();
        orders.last().map(|order| {
            let position = if by_due_date {
                order.due_on.as_deref().unwrap_or_default()
            } else {
                &order.created_at
            };
            format!("{position}|{}", order.id)
        })
    } else {
        None
    };
    Ok(PurchasePage {
        orders,
        next_before,
    })
}

async fn create(
    db: &D1Database,
    claims: &SessionClaims,
    input: CreatePurchase,
) -> Result<PurchaseOrder, ApiFailure> {
    let id = &input.idempotency_key;
    check_id(id)?;
    check_id(&input.supplier_id)?;
    let note = note(&input.note, "Catatan pembelian", 300)?;
    let (totals, total) = validate_purchase_lines(&input.lines)?;
    let now = now_utc_rfc3339();
    let mut batch=vec![db.prepare("INSERT INTO purchase_orders (id,merchant_id,outlet_id,supplier_id,supplier_code,supplier_name,
        note,total_idr,created_by,created_at,actor_id,device_id,state_key,state_at)
        SELECT ?1,?2,?3,?4,s.code,s.name,?5,?6,?7,?8,?7,?9,?1,?8
        FROM (SELECT 1) LEFT JOIN suppliers s ON s.id=?4 AND s.merchant_id=?2 AND s.outlet_id=?3 AND s.active=1")
        .bind(&[d1_str(id),d1_str(&claims.merchant_id),d1_str(&claims.outlet_id),d1_str(&input.supplier_id),d1_str(&note),
            d1_i64(total)?,d1_str(&claims.user_id),d1_str(&now),d1_str(&claims.device_id)])?];
    for (line, total) in input.lines.iter().zip(totals) {
        batch.push(db.prepare("INSERT INTO purchase_order_lines (order_id,product_id,sku,name,unit,quantity_milli,unit_cost_idr,line_total_idr)
            SELECT ?1,?2,p.sku,p.name,p.unit,?5,?6,?7 FROM (SELECT 1)
            LEFT JOIN products p ON p.id=?2 AND p.merchant_id=?3 AND p.outlet_id=?4 AND p.active=1 AND p.is_service=0")
            .bind(&[d1_str(id),d1_str(&line.product_id),d1_str(&claims.merchant_id),d1_str(&claims.outlet_id),
                d1_i64(line.quantity_milli)?, d1_i64(line.unit_cost_idr)?,d1_i64(total)?])?);
    }
    match db.batch(batch).await {
        Ok(_) => get(db, claims, id).await,
        Err(error) if error.to_string().contains("NOT NULL constraint failed") => Err(
            ApiFailure::not_found("Pemasok atau produk aktif tidak tersedia di cabang"),
        ),
        Err(error) if error.to_string().contains("UNIQUE constraint") => {
            let existing = get(db, claims, id).await?;
            let creator=db.prepare("SELECT created_by FROM purchase_orders WHERE id=?1 AND merchant_id=?2 AND outlet_id=?3")
                .bind(&[d1_str(id),d1_str(&claims.merchant_id),d1_str(&claims.outlet_id)])?
                .first::<String>(Some("created_by")).await?;
            let equal_lines = existing.lines.len() == input.lines.len()
                && input
                    .lines
                    .iter()
                    .all(|expected| existing.lines.iter().any(|line| &line.ordered == expected));
            if creator.as_deref() == Some(&claims.user_id)
                && equal_lines
                && existing.summary.supplier_id == input.supplier_id
                && existing.summary.note == note
            {
                Ok(existing)
            } else {
                Err(changed())
            }
        }
        Err(error) => Err(error.into()),
    }
}

async fn change(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
    expected: UpdatePurchaseStatus,
    approve: bool,
) -> Result<PurchaseOrder, ApiFailure> {
    check_id(&expected.idempotency_key)?;
    let prior = get(db, claims, id).await?;
    let authorized = can_approve_purchase(claims.role);
    if !authorized && (approve || prior.summary.approved_at.is_some()) {
        return Err(ApiFailure::forbidden(
            "Persetujuan dan pembatalan pesanan yang disetujui memerlukan pengelola cabang",
        ));
    }
    let status = if approve { "APPROVED" } else { "CANCELLED" };
    let update = db.prepare("UPDATE purchase_orders SET status=?6,revision=revision+1,actor_id=?7,device_id=?8,state_key=?5,state_at=?9,
          approved_at=CASE WHEN ?6='APPROVED' THEN ?9 ELSE approved_at END,
          approved_by=CASE WHEN ?6='APPROVED' THEN ?7 ELSE approved_by END
        WHERE id=?1 AND merchant_id=?2 AND outlet_id=?3 AND revision=?4 AND state_key<>?5
          AND (status='DRAFT' OR (status='APPROVED' AND ?6='CANCELLED' AND ?10=1))
          AND (?6='CANCELLED' OR EXISTS (SELECT 1 FROM suppliers s WHERE s.id=purchase_orders.supplier_id
            AND s.merchant_id=?2 AND s.outlet_id=?3 AND s.active=1))")
        .bind(&[d1_str(id),d1_str(&claims.merchant_id),d1_str(&claims.outlet_id),d1_i64(expected.revision)?,
            d1_str(&expected.idempotency_key),d1_str(status),d1_str(&claims.user_id),d1_str(&claims.device_id),
            d1_str(&now_utc_rfc3339()),d1_i64(i64::from(authorized))?])?.run().await;
    if let Err(error) = update {
        return if error.to_string().contains("UNIQUE constraint") {
            Err(changed())
        } else {
            Err(error.into())
        };
    }
    let saved = db
        .prepare(
            "SELECT 1 AS ok FROM purchase_orders WHERE id=?1 AND merchant_id=?2 AND outlet_id=?3
        AND state_key=?4 AND status=?5 AND actor_id=?6 AND revision=?7+1",
        )
        .bind(&[
            d1_str(id),
            d1_str(&claims.merchant_id),
            d1_str(&claims.outlet_id),
            d1_str(&expected.idempotency_key),
            d1_str(status),
            d1_str(&claims.user_id),
            d1_i64(expected.revision)?,
        ])?
        .first::<i64>(Some("ok"))
        .await?;
    if saved.is_none() {
        return Err(changed());
    }
    get(db, claims, id).await
}

#[derive(Deserialize, Serialize)]
struct CostSnapshot {
    product_id: String,
    prior_milli: i64,
    prior_cost_idr: i64,
    product_version: i64,
    balance_updated_at: String,
    #[serde(default)]
    new_cost_idr: i64,
    #[serde(default)]
    movement_id: String,
}

async fn is_receipt_replay(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
    input: &ReceivePurchase,
    reference: &str,
) -> Result<bool, ApiFailure> {
    Ok(db
        .prepare(
            "SELECT 1 AS ok FROM purchase_receipts r JOIN purchase_orders o ON o.id=r.order_id
        WHERE o.id=?1 AND o.merchant_id=?2 AND o.outlet_id=?3 AND r.id=?4 AND r.expected_revision=?5
          AND r.actor_id=?6 AND r.document_reference=?7 AND r.due_on IS ?8 AND r.prevent_duplicate_reference=?9",
        )
        .bind(&[
            d1_str(id),
            d1_str(&claims.merchant_id),
            d1_str(&claims.outlet_id),
            d1_str(&input.expected.idempotency_key),
            d1_i64(input.expected.revision)?,
            d1_str(&claims.user_id),
            d1_str(reference),
            d1_opt_str(input.due_on.as_deref()),
            d1_i64(i64::from(input.prevent_duplicate_reference))?,
        ])?
        .first::<i64>(Some("ok"))
        .await?
        .is_some())
}

async fn receive(
    db: &D1Database,
    env: &Env,
    claims: &SessionClaims,
    id: &str,
    input: ReceivePurchase,
) -> Result<PurchaseOrder, ApiFailure> {
    check_id(&input.expected.idempotency_key)?;
    let reference = note(&input.document_reference, "Referensi penerimaan", 120)?;
    if input
        .due_on
        .as_deref()
        .is_some_and(|value| !crate::crm::valid_due_date(value))
    {
        return Err(ApiFailure::bad_request(
            "Jatuh tempo harus berupa tanggal yang valid",
        ));
    }
    let order = get(db, claims, id).await?;
    if order.summary.status != PurchaseStatus::Approved
        || order.summary.revision != input.expected.revision
    {
        return if is_receipt_replay(db, claims, id, &input, &reference).await? {
            Ok(order)
        } else {
            Err(changed())
        };
    }
    let mut snapshots=db.prepare("SELECT p.id AS product_id,p.cost_idr AS prior_cost_idr,p.version AS product_version,
        b.quantity_milli AS prior_milli,b.updated_at AS balance_updated_at
        FROM purchase_order_lines l JOIN products p ON p.id=l.product_id AND p.merchant_id=?2 AND p.outlet_id=?3 AND p.active=1 AND p.is_service=0
        JOIN inventory_balances b ON b.product_id=p.id AND b.merchant_id=?2 AND b.outlet_id=?3 WHERE l.order_id=?1")
        .bind(&[d1_str(id),d1_str(&claims.merchant_id),d1_str(&claims.outlet_id)])?.all().await?.results::<CostSnapshot>()?;
    let ordered: BTreeMap<_, _> = order
        .lines
        .iter()
        .map(|line| (line.ordered.product_id.as_str(), &line.ordered))
        .collect();
    if snapshots.len() != ordered.len() {
        return Err(ApiFailure::conflict(
            "Produk penerimaan sudah tidak tersedia",
        ));
    }
    for snap in &mut snapshots {
        let line = ordered.get(snap.product_id.as_str()).ok_or_else(changed)?;
        d1_i64(
            snap.prior_milli
                .checked_add(line.quantity_milli)
                .ok_or_else(changed)?,
        )?;
        snap.new_cost_idr = received_average_cost(snap.prior_milli, snap.prior_cost_idr, line)?;
        snap.movement_id = new_uuid_v7();
    }
    let encoded = serde_json::to_string(&snapshots)
        .map_err(|_| ApiFailure::internal("Data penerimaan tidak tersedia"))?;
    let now = now_utc_rfc3339();
    let mut batch=vec![db.prepare("INSERT INTO purchase_receipts(id,order_id,expected_revision,document_reference,snapshot_json,actor_id,device_id,received_at,due_on,prevent_duplicate_reference)
        VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)")
        .bind(&[d1_str(&input.expected.idempotency_key),d1_str(id),d1_i64(input.expected.revision)?,d1_str(&reference),
            d1_str(&encoded),d1_str(&claims.user_id),d1_str(&claims.device_id),d1_str(&now),d1_opt_str(input.due_on.as_deref()),d1_i64(i64::from(input.prevent_duplicate_reference))?])?];
    if order.summary.total_idr > 0 {
        let total = MoneyIdr(order.summary.total_idr);
        let entry = BalancedJournal::build(
            "PURCHASE_RECEIPT",
            id,
            "Penerimaan pembelian pemasok",
            vec![
                JournalLineSpec::debit(accounts::INVENTORY_ASSET, total),
                JournalLineSpec::credit(accounts::ACCOUNTS_PAYABLE, total),
            ],
        )
        .map_err(|error| ApiFailure::bad_request(error.to_string()))?;
        append_journal_stmts(
            db,
            &mut batch,
            &new_uuid_v7(),
            &claims.merchant_id,
            &claims.outlet_id,
            &entry,
            &now,
        )?;
    }
    let event_id = new_uuid_v7();
    let payload = serde_json::json!({"purchase_id":id,"products":order.lines.len()});
    batch.push(db.prepare("UPDATE outlet_sync_state SET last_seq=last_seq+1,updated_at=?3 WHERE merchant_id=?1 AND outlet_id=?2")
        .bind(&[d1_str(&claims.merchant_id),d1_str(&claims.outlet_id),d1_str(&now)])?);
    batch.push(db.prepare("INSERT INTO event_outbox(event_id,merchant_id,outlet_id,outlet_seq,device_id,actor_id,event_type,
        schema_version,entity_id,entity_version,client_timestamp,accepted_at,idempotency_key,payload_json)
        SELECT ?1,merchant_id,outlet_id,last_seq,?4,?5,'PurchaseReceived',1,?6,?7,?8,?8,?9,?10
        FROM outlet_sync_state WHERE merchant_id=?2 AND outlet_id=?3")
        .bind(&[d1_str(&event_id),d1_str(&claims.merchant_id),d1_str(&claims.outlet_id),d1_str(&claims.device_id),d1_str(&claims.user_id),
            d1_str(id),d1_i64(input.expected.revision+1)?,d1_str(&now),d1_str(&input.expected.idempotency_key),d1_str(&payload.to_string())])?);
    if let Err(error) = db.batch(batch).await {
        if is_receipt_replay(db, claims, id, &input, &reference).await? {
            return get(db, claims, id).await;
        }
        let message = error.to_string();
        if message.contains("purchase_document_already_received") {
            return Err(ApiFailure::conflict(
                "Nomor nota ini sudah diterima untuk pemasok yang sama.",
            ));
        }
        if message.contains("purchase_inventory_changed") {
            return Err(ApiFailure::conflict(
                "Stok berubah saat penerimaan. Ulangi dengan permintaan yang sama.",
            ));
        }
        if message.contains("purchase_receipt_not_eligible")
            || message.contains("UNIQUE constraint")
        {
            return Err(changed());
        }
        return Err(error.into());
    }
    if let Some(outlet_seq)=db.prepare("SELECT outlet_seq FROM event_outbox WHERE event_id=?1 AND merchant_id=?2 AND outlet_id=?3")
        .bind(&[d1_str(&event_id),d1_str(&claims.merchant_id),d1_str(&claims.outlet_id)])?.first::<i64>(Some("outlet_seq")).await? {
        broadcast_outlet_event(env,&SyncEventEnvelope{
            event_id,outlet_seq,merchant_id:claims.merchant_id.clone(),outlet_id:claims.outlet_id.clone(),
            device_id:claims.device_id.clone(),actor_id:claims.user_id.clone(),event_type:"PurchaseReceived".into(),
            schema_version:1,entity_id:id.into(),entity_version: input.expected.revision+1,client_timestamp:now.clone(),
            accepted_at:now,idempotency_key:input.expected.idempotency_key,payload,
        }).await;
    }
    get(db, claims, id).await
}

async fn body<T: DeserializeOwned>(req: &mut Request) -> Result<T, ApiFailure> {
    req.json()
        .await
        .map_err(|_| ApiFailure::bad_request("Data pembelian tidak valid"))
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
    env: &Env,
    claims: &SessionClaims,
    path: &str,
    method: &Method,
) -> Result<Response, ApiFailure> {
    let permission = if method == &Method::Get {
        Permission::InventoryRead
    } else {
        Permission::InventoryAdjust
    };
    enforce_permission(claims, permission)
        .map_err(|error| ApiFailure::forbidden(error.to_string()))?;
    let suffix = path.strip_prefix(BASE).unwrap_or_default();
    if suffix.is_empty() {
        return match method {
            Method::Get => Ok(json_response(200, &list(db, claims, req).await?)?),
            Method::Post => Ok(json_response(
                200,
                &create(db, claims, body(req).await?).await?,
            )?),
            _ => Err(not_found()),
        };
    }
    let suffix = suffix.strip_prefix('/').unwrap_or_default();
    let (id, action) = suffix.split_once('/').unwrap_or((suffix, ""));
    check_id(id)?;
    let result = match (method, action) {
        (Method::Get, "") => get(db, claims, id).await?,
        (Method::Post, "approve") => change(db, claims, id, body(req).await?, true).await?,
        (Method::Post, "cancel") => change(db, claims, id, body(req).await?, false).await?,
        (Method::Post, "receive") => receive(db, env, claims, id, body(req).await?).await?,
        _ => return Err(not_found()),
    };
    Ok(json_response(200, &result)?)
}
