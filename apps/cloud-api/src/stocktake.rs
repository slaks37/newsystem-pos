use std::collections::BTreeSet;

use newsystem_pos_domain::{checked_stocktake_counts, stocktake_valuation, MAX_STOCKTAKE_PRODUCTS};
use newsystem_pos_finance::{accounts, BalancedJournal, JournalLineSpec};
use newsystem_pos_security::{enforce_permission, SessionClaims};
use newsystem_pos_shared_types::{
    new_uuid_v7, now_utc_rfc3339, FinalizeStocktake, Permission, SaveStocktake, StartStocktake,
    Stocktake, StocktakeLine, StocktakePage, StocktakeStatus, StocktakeSummary, SyncEventEnvelope,
};
use serde::de::DeserializeOwned;
use worker::{D1Database, Env, Method, Request, Response};

use crate::{
    broadcast_outlet_event,
    db::{append_journal_stmts, d1_i64, d1_opt_str, d1_str, ApiFailure},
    json_response,
};

const BASE: &str = "/api/v1/inventory/stocktakes";
const SUMMARY: &str = "s.id, s.status, s.revision, s.note, s.created_by, s.created_at,
    p.created_at AS finalized_at, p.actor_id AS finalized_by";
const SUMMARY_FROM: &str =
    "FROM stocktakes s LEFT JOIN stocktake_postings p ON p.stocktake_id = s.id";

fn is_uuid(value: &str) -> bool {
    uuid::Uuid::parse_str(value)
        .is_ok_and(|id| !id.is_nil() && id.hyphenated().to_string() == value)
}

fn check_uuid(value: &str) -> Result<(), ApiFailure> {
    if is_uuid(value) {
        Ok(())
    } else {
        Err(ApiFailure::bad_request(
            "ID opname atau kunci idempotensi tidak valid",
        ))
    }
}

fn not_found() -> ApiFailure {
    ApiFailure::not_found("Opname tidak ditemukan")
}

fn stale_revision() -> ApiFailure {
    ApiFailure::conflict("Opname sudah berubah. Muat ulang laporan sebelum melanjutkan.")
}

async fn get(db: &D1Database, claims: &SessionClaims, id: &str) -> Result<Stocktake, ApiFailure> {
    let summary = db
        .prepare(format!(
            "SELECT {SUMMARY} {SUMMARY_FROM}
        WHERE s.id = ?1 AND s.merchant_id = ?2 AND s.outlet_id = ?3"
        ))
        .bind(&[
            d1_str(id),
            d1_str(&claims.merchant_id),
            d1_str(&claims.outlet_id),
        ])?
        .first::<StocktakeSummary>(None)
        .await?
        .ok_or_else(not_found)?;
    let lines = db
        .prepare(
            "SELECT l.product_id, l.sku, l.name, l.unit, l.book_milli,
        q.value AS counted_milli, q.value - l.book_milli AS difference_milli, l.unit_cost_idr
        FROM stocktake_lines l JOIN stocktakes s ON s.id = l.stocktake_id
        LEFT JOIN json_each(s.counted_json) q ON q.key = l.product_id
        WHERE s.id = ?1 AND s.merchant_id = ?2 AND s.outlet_id = ?3 ORDER BY l.sku, l.product_id",
        )
        .bind(&[
            d1_str(id),
            d1_str(&claims.merchant_id),
            d1_str(&claims.outlet_id),
        ])?
        .all()
        .await?
        .results::<StocktakeLine>()?;
    Ok(Stocktake { summary, lines })
}

async fn list(
    db: &D1Database,
    claims: &SessionClaims,
    req: &Request,
) -> Result<StocktakePage, ApiFailure> {
    let url = req.url()?;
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
                    time.len() <= 35
                        && chrono::DateTime::parse_from_rfc3339(time).is_ok()
                        && is_uuid(id)
                })
                .ok_or_else(|| ApiFailure::bad_request("Kursor opname tidak valid"))?;
            (Some(time), Some(id))
        }
    };
    let mut stocktakes = db.prepare(format!("SELECT {SUMMARY} {SUMMARY_FROM}
        WHERE s.merchant_id = ?1 AND s.outlet_id = ?2 AND (?3 IS NULL OR (s.created_at, s.id) < (?3, ?4))
        ORDER BY s.created_at DESC, s.id DESC LIMIT 51"))
        .bind(&[d1_str(&claims.merchant_id), d1_str(&claims.outlet_id), d1_opt_str(time), d1_opt_str(id)])?
        .all().await?.results::<StocktakeSummary>()?;
    let next_before = if stocktakes.len() > 50 {
        stocktakes.pop();
        stocktakes
            .last()
            .map(|row| format!("{}|{}", row.created_at, row.id))
    } else {
        None
    };
    Ok(StocktakePage {
        stocktakes,
        next_before,
    })
}

async fn start(
    db: &D1Database,
    claims: &SessionClaims,
    input: StartStocktake,
) -> Result<Stocktake, ApiFailure> {
    let id = &input.idempotency_key;
    check_uuid(id)?;
    let note = input.note.trim();
    let product_ids: BTreeSet<_> = input.product_ids.iter().map(String::as_str).collect();
    if product_ids.len() != input.product_ids.len()
        || !(1..=MAX_STOCKTAKE_PRODUCTS).contains(&product_ids.len())
        || note.is_empty()
        || note.len() > 300
        || product_ids
            .iter()
            .any(|value| value.is_empty() || value.len() > 128)
    {
        return Err(ApiFailure::bad_request(
            "Pilih 1–20 produk unik dan isi catatan opname",
        ));
    }
    let now = now_utc_rfc3339();
    let mut statements = vec![
        db.prepare("INSERT INTO stocktakes (id,merchant_id,outlet_id,note,created_by,created_at) VALUES (?1,?2,?3,?4,?5,?6)")
            .bind(&[d1_str(id),d1_str(&claims.merchant_id),d1_str(&claims.outlet_id),d1_str(note),d1_str(&claims.user_id),d1_str(&now)])?
    ];
    for product_id in &product_ids {
        statements.push(db.prepare("INSERT INTO stocktake_lines (stocktake_id,product_id,sku,name,unit,book_milli,
            unit_cost_idr,balance_updated_at,movement_id)
            SELECT ?1, ?2, p.sku,p.name,p.unit,b.quantity_milli,p.cost_idr,b.updated_at,?5
            FROM (SELECT 1) LEFT JOIN products p ON p.id = ?2 AND p.merchant_id = ?3 AND p.outlet_id = ?4 AND p.active = 1 AND p.is_service=0
            LEFT JOIN inventory_balances b ON b.product_id = p.id AND b.merchant_id = ?3 AND b.outlet_id = ?4")
            .bind(&[d1_str(id),d1_str(product_id),d1_str(&claims.merchant_id),d1_str(&claims.outlet_id),d1_str(&new_uuid_v7())])?);
    }
    statements.push(
        db.prepare(
            "INSERT INTO audit_events (id,merchant_id,outlet_id,actor_user_id,device_id,action,
        entity_type,entity_id,details_json,created_at)
        VALUES (?1,?2,?3,?4,?5,'STOCKTAKE_STARTED','stocktake',?6,json_object('products',?7),?8)",
        )
        .bind(&[
            d1_str(&new_uuid_v7()),
            d1_str(&claims.merchant_id),
            d1_str(&claims.outlet_id),
            d1_str(&claims.user_id),
            d1_str(&claims.device_id),
            d1_str(id),
            d1_i64(product_ids.len() as i64)?,
            d1_str(&now),
        ])?,
    );
    match db.batch(statements).await {
        Ok(_) => get(db, claims, id).await,
        Err(error) if error.to_string().contains("stocktake_lines.") => Err(ApiFailure::not_found(
            "Produk aktif tidak ditemukan di cabang ini",
        )),
        Err(error) if error.to_string().contains("UNIQUE constraint") => {
            let found = get(db, claims, id).await?;
            let saved_products: BTreeSet<_> = found
                .lines
                .iter()
                .map(|line| line.product_id.as_str())
                .collect();
            if saved_products == product_ids
                && found.summary.note == note
                && found.summary.created_by == claims.user_id
            {
                Ok(found)
            } else {
                Err(ApiFailure::conflict(
                    "Kunci pembukaan opname sudah digunakan",
                ))
            }
        }
        Err(error) => Err(error.into()),
    }
}

async fn save(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
    input: SaveStocktake,
) -> Result<Stocktake, ApiFailure> {
    check_uuid(&input.idempotency_key)?;
    let counted = checked_stocktake_counts(input.counts)?;
    let prior = get(db, claims, id).await?;
    if counted
        .keys()
        .any(|id| !prior.lines.iter().any(|line| &line.product_id == id))
    {
        return Err(ApiFailure::bad_request(
            "Produk hitung fisik tidak ada pada opname",
        ));
    }
    let patch = serde_json::to_string(&counted)
        .map_err(|_| ApiFailure::bad_request("Data hitung fisik tidak valid"))?;
    let change = db.prepare("UPDATE stocktakes SET counted_json = json_patch(counted_json, ?5), revision = revision + 1,
        last_edit_key = ?6, counted_by = ?7, counting_device_id = ?8, counted_at = ?9
        WHERE id = ?1 AND merchant_id = ?2 AND outlet_id = ?3 AND revision = ?4 AND status = 'DRAFT'
          AND last_edit_key IS NOT ?6 RETURNING revision")
        .bind(&[d1_str(id),d1_str(&claims.merchant_id),d1_str(&claims.outlet_id),d1_i64(input.revision)?,d1_str(&patch),
            d1_str(&input.idempotency_key),d1_str(&claims.user_id),d1_str(&claims.device_id),d1_str(&now_utc_rfc3339())])?
        .first::<i64>(Some("revision")).await;
    match change {
        Ok(Some(_)) => get(db, claims, id).await,
        Ok(None) => {
            let matching = db.prepare("SELECT 1 AS ok FROM stocktakes WHERE id = ?1 AND merchant_id = ?2 AND outlet_id = ?3
                AND status = 'DRAFT' AND last_edit_key = ?4 AND counted_by = ?5 AND revision = ?6 + 1
                AND json_patch(counted_json, ?7) = counted_json")
                .bind(&[d1_str(id),d1_str(&claims.merchant_id),d1_str(&claims.outlet_id),d1_str(&input.idempotency_key),
                    d1_str(&claims.user_id),d1_i64(input.revision)?,d1_str(&patch)])?
                .first::<i64>(Some("ok")).await?.is_some();
            if matching {
                get(db, claims, id).await
            } else {
                Err(stale_revision())
            }
        }
        Err(error) if error.to_string().contains("UNIQUE constraint") => Err(stale_revision()),
        Err(error) => Err(error.into()),
    }
}

async fn finalized_matches(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
    input: &FinalizeStocktake,
    action: &str,
) -> Result<bool, ApiFailure> {
    Ok(db
        .prepare(
            "SELECT 1 AS ok FROM stocktake_postings p JOIN stocktakes s ON s.id = p.stocktake_id
        WHERE s.id = ?1 AND s.merchant_id = ?2 AND s.outlet_id = ?3 AND p.id = ?4 AND p.action = ?5
          AND p.actor_id = ?6 AND p.expected_revision = ?7",
        )
        .bind(&[
            d1_str(id),
            d1_str(&claims.merchant_id),
            d1_str(&claims.outlet_id),
            d1_str(&input.idempotency_key),
            d1_str(action),
            d1_str(&claims.user_id),
            d1_i64(input.revision)?,
        ])?
        .first::<i64>(Some("ok"))
        .await?
        .is_some())
}

async fn finalize(
    db: &D1Database,
    env: &Env,
    claims: &SessionClaims,
    id: &str,
    input: FinalizeStocktake,
    action: &str,
) -> Result<Stocktake, ApiFailure> {
    check_uuid(&input.idempotency_key)?;
    let stocktake = get(db, claims, id).await?;
    if stocktake.summary.status != StocktakeStatus::Draft
        || input.revision != stocktake.summary.revision
    {
        return if finalized_matches(db, claims, id, &input, action).await? {
            Ok(stocktake)
        } else {
            Err(stale_revision())
        };
    }
    let now = now_utc_rfc3339();
    let event_id = new_uuid_v7();
    let mut statements = vec![db.prepare("INSERT INTO stocktake_postings (id,stocktake_id,action,expected_revision,actor_id,device_id,created_at)
        VALUES (?1,?2,?3,?4,?5,?6,?7)")
        .bind(&[d1_str(&input.idempotency_key),d1_str(id),d1_str(action),d1_i64(input.revision)?,
            d1_str(&claims.user_id),d1_str(&claims.device_id),d1_str(&now)])?];
    let applied = action == "APPLIED";
    let payload = if applied {
        let (gains, losses) = stocktake_valuation(&stocktake.lines)?;
        let mut lines = Vec::with_capacity(4);
        if gains.0 > 0 {
            lines.extend([
                JournalLineSpec::debit(accounts::INVENTORY_ASSET, gains),
                JournalLineSpec::credit(accounts::INVENTORY_ADJUSTMENT, gains),
            ]);
        }
        if losses.0 > 0 {
            lines.extend([
                JournalLineSpec::debit(accounts::INVENTORY_ADJUSTMENT, losses),
                JournalLineSpec::credit(accounts::INVENTORY_ASSET, losses),
            ]);
        }
        if !lines.is_empty() {
            let journal = BalancedJournal::build("STOCKTAKE", id, "Penyesuaian stok fisik", lines)
                .map_err(|error| ApiFailure::bad_request(error.to_string()))?;
            append_journal_stmts(
                db,
                &mut statements,
                &new_uuid_v7(),
                &claims.merchant_id,
                &claims.outlet_id,
                &journal,
                &now,
            )?;
        }
        let payload = serde_json::json!({"stocktake_id": id, "affected_products":
            stocktake.lines.iter().filter(|line| matches!(line.difference_milli, Some(value) if value != 0)).count()});
        statements.push(
            db.prepare(
                "UPDATE outlet_sync_state SET last_seq = last_seq + 1, updated_at = ?3
            WHERE merchant_id = ?1 AND outlet_id = ?2",
            )
            .bind(&[
                d1_str(&claims.merchant_id),
                d1_str(&claims.outlet_id),
                d1_str(&now),
            ])?,
        );
        statements.push(db.prepare("INSERT INTO event_outbox (event_id,merchant_id,outlet_id,outlet_seq,device_id,actor_id,event_type,
            schema_version,entity_id,entity_version,client_timestamp,accepted_at,idempotency_key,payload_json)
            SELECT ?1,merchant_id,outlet_id,last_seq,?4,?5,'InventoryCountApplied',1,?6,?7,?8,?8,?9,?10
            FROM outlet_sync_state WHERE merchant_id = ?2 AND outlet_id = ?3")
            .bind(&[d1_str(&event_id),d1_str(&claims.merchant_id),d1_str(&claims.outlet_id),d1_str(&claims.device_id),
                d1_str(&claims.user_id),d1_str(id),d1_i64(input.revision + 1)?,d1_str(&now),
                d1_str(&input.idempotency_key),d1_str(&payload.to_string())])?);
        Some(payload)
    } else {
        None
    };
    if let Err(error) = db.batch(statements).await {
        if finalized_matches(db, claims, id, &input, action).await? {
            return get(db, claims, id).await;
        }
        let message = error.to_string();
        if message.contains("stocktake_inventory_changed") {
            return Err(ApiFailure::conflict(
                "Stok atau biaya berubah sejak opname dimulai. Buat lembar baru dan hitung ulang.",
            ));
        }
        if message.contains("stocktake_incomplete")
            || message.contains("stocktake_revision_conflict")
            || message.contains("UNIQUE constraint")
        {
            return Err(stale_revision());
        }
        return Err(error.into());
    }
    if let Some(payload) = payload {
        if let Some(outlet_seq) = db.prepare("SELECT outlet_seq FROM event_outbox WHERE event_id = ?1 AND merchant_id = ?2 AND outlet_id = ?3")
            .bind(&[d1_str(&event_id),d1_str(&claims.merchant_id),d1_str(&claims.outlet_id)])?
            .first::<i64>(Some("outlet_seq")).await? {
            broadcast_outlet_event(env, &SyncEventEnvelope {
                event_id, outlet_seq, merchant_id: claims.merchant_id.clone(), outlet_id: claims.outlet_id.clone(),
                device_id: claims.device_id.clone(), actor_id: claims.user_id.clone(), event_type: "InventoryCountApplied".into(),
                schema_version: 1, entity_id: id.into(), entity_version: input.revision + 1, client_timestamp: now.clone(),
                accepted_at: now, idempotency_key: input.idempotency_key, payload,
            }).await;
        }
    }
    get(db, claims, id).await
}

async fn body<T: DeserializeOwned>(req: &mut Request) -> Result<T, ApiFailure> {
    req.json()
        .await
        .map_err(|_| ApiFailure::bad_request("Data stok opname tidak valid"))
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
                &start(db, claims, body(req).await?).await?,
            )?),
            _ => Err(not_found()),
        };
    }
    let suffix = suffix.strip_prefix('/').unwrap_or_default();
    let (id, action) = suffix.split_once('/').unwrap_or((suffix, ""));
    check_uuid(id)?;
    let result = match (method, action) {
        (Method::Get, "") => get(db, claims, id).await?,
        (Method::Post, "counts") => save(db, claims, id, body(req).await?).await?,
        (Method::Post, "apply") => {
            finalize(db, env, claims, id, body(req).await?, "APPLIED").await?
        }
        (Method::Post, "cancel") => {
            finalize(db, env, claims, id, body(req).await?, "CANCELLED").await?
        }
        _ => return Err(not_found()),
    };
    Ok(json_response(200, &result)?)
}
