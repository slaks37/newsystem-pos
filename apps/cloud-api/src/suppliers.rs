use newsystem_pos_domain::{normalize_supplier_contact, supplier_code};
use newsystem_pos_security::{enforce_permission, SessionClaims};
use newsystem_pos_shared_types::{
    now_utc_rfc3339, CreateSupplier, Permission, Supplier, SupplierContact, SupplierPage,
    UpdateSupplier,
};
use serde::{de::DeserializeOwned, Deserialize};
use wasm_bindgen::JsValue;
use worker::{D1Database, Method, Request, Response};

use crate::{
    db::{d1_i64, d1_opt_str, d1_str, ApiFailure},
    json_response,
};

const BASE: &str = "/api/v1/inventory/suppliers";
const COLUMNS: &str = "id,code,name,contact_name,email,phone,note,active,revision,created_at,updated_at,actor_id,mutation_key";

#[derive(Deserialize)]
struct SupplierRow {
    id: String,
    code: String,
    #[serde(flatten)]
    contact: SupplierContact,
    active: i64,
    revision: i64,
    created_at: String,
    updated_at: String,
    actor_id: String,
    mutation_key: String,
}

impl From<SupplierRow> for Supplier {
    fn from(row: SupplierRow) -> Self {
        Self {
            id: row.id,
            code: row.code,
            contact: row.contact,
            active: row.active == 1,
            revision: row.revision,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

fn validate_id(input: &str) -> Result<(), ApiFailure> {
    if uuid::Uuid::parse_str(input)
        .is_ok_and(|id| !id.is_nil() && id.hyphenated().to_string() == input)
    {
        Ok(())
    } else {
        Err(ApiFailure::bad_request(
            "ID pemasok atau kunci idempotensi tidak valid",
        ))
    }
}

fn contact_values(contact: &SupplierContact) -> [JsValue; 5] {
    [
        d1_str(&contact.name),
        d1_opt_str(contact.contact_name.as_deref()),
        d1_opt_str(contact.email.as_deref()),
        d1_opt_str(contact.phone.as_deref()),
        d1_opt_str(contact.note.as_deref()),
    ]
}

async fn get(db: &D1Database, claims: &SessionClaims, id: &str) -> Result<SupplierRow, ApiFailure> {
    db.prepare(format!(
        "SELECT {COLUMNS} FROM suppliers WHERE id = ?1 AND merchant_id = ?2 AND outlet_id = ?3"
    ))
    .bind(&[
        d1_str(id),
        d1_str(&claims.merchant_id),
        d1_str(&claims.outlet_id),
    ])?
    .first::<SupplierRow>(None)
    .await?
    .ok_or_else(|| ApiFailure::not_found("Pemasok tidak ditemukan"))
}

async fn list(
    db: &D1Database,
    claims: &SessionClaims,
    req: &Request,
) -> Result<SupplierPage, ApiFailure> {
    let mut after = None;
    let mut query = None;
    let mut active = None;
    for (key, value) in req.url()?.query_pairs() {
        match key.as_ref() {
            "after_code" => after = Some(supplier_code(&value)?),
            "q" => {
                if value.len() > 100 {
                    return Err(ApiFailure::bad_request(
                        "Pencarian pemasok maksimal 100 byte",
                    ));
                }
                query = Some(value.trim().to_owned());
            }
            "status" => {
                active = match value.as_ref() {
                    "active" => Some(1.0),
                    "archived" => Some(0.0),
                    "all" => None,
                    _ => return Err(ApiFailure::bad_request("Status pemasok tidak valid")),
                }
            }
            _ => {}
        }
    }
    let mut rows = db
        .prepare(format!(
            "SELECT {COLUMNS} FROM suppliers
        WHERE merchant_id = ?1 AND outlet_id = ?2 AND code > COALESCE(?3, '')
          AND (?4 IS NULL OR instr(lower(name), lower(?4)) > 0 OR instr(lower(code), lower(?4)) > 0)
          AND (?5 IS NULL OR active = ?5)
        ORDER BY code LIMIT 51"
        ))
        .bind(&[
            d1_str(&claims.merchant_id),
            d1_str(&claims.outlet_id),
            d1_opt_str(after.as_deref()),
            d1_opt_str(query.as_deref()),
            active.map(JsValue::from_f64).unwrap_or(JsValue::NULL),
        ])?
        .all()
        .await?
        .results::<SupplierRow>()?;
    let next_after_code = if rows.len() > 50 {
        rows.pop();
        rows.last().map(|row| row.code.clone())
    } else {
        None
    };
    Ok(SupplierPage {
        suppliers: rows.into_iter().map(Supplier::from).collect(),
        next_after_code,
    })
}

async fn create(
    db: &D1Database,
    claims: &SessionClaims,
    input: CreateSupplier,
) -> Result<Supplier, ApiFailure> {
    let id = &input.idempotency_key;
    validate_id(id)?;
    let code = supplier_code(&input.code)?;
    let contact = normalize_supplier_contact(input.contact)?;
    let [name, contact_name, email, phone, note] = contact_values(&contact);
    let now = now_utc_rfc3339();
    let created = db.prepare("INSERT INTO suppliers (id,merchant_id,outlet_id,code,name,contact_name,email,phone,note,
        created_at,updated_at,actor_id,device_id,mutation_key)
        VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?10,?11,?12,?1)
        ON CONFLICT DO NOTHING RETURNING id")
        .bind(&[d1_str(id),d1_str(&claims.merchant_id),d1_str(&claims.outlet_id),d1_str(&code),name,contact_name,email,phone,note,
            d1_str(&now),d1_str(&claims.user_id),d1_str(&claims.device_id)])?.first::<String>(Some("id")).await?;
    let outcome = get(db, claims, id).await;
    match outcome {
        Ok(row)
            if created.is_some()
                || (row.revision == 1
                    && row.actor_id == claims.user_id
                    && row.code == code
                    && row.contact == contact) =>
        {
            Ok(row.into())
        }
        Ok(_) | Err(ApiFailure { status: 404, .. }) => Err(ApiFailure::conflict(
            "Kode pemasok atau kunci permintaan sudah digunakan",
        )),
        Err(error) => Err(error),
    }
}

async fn update(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
    input: UpdateSupplier,
) -> Result<Supplier, ApiFailure> {
    validate_id(&input.idempotency_key)?;
    let prior = get(db, claims, id).await?;
    let contact = normalize_supplier_contact(input.contact)?;
    let active = i64::from(input.active);
    let replay = |row: &SupplierRow| {
        row.mutation_key == input.idempotency_key
            && row.actor_id == claims.user_id
            && input.revision.checked_add(1) == Some(row.revision)
            && row.contact == contact
            && row.active == active
    };
    if replay(&prior) {
        return Ok(prior.into());
    }
    if prior.revision != input.revision || prior.mutation_key == input.idempotency_key {
        return Err(ApiFailure::conflict(
            "Pemasok sudah berubah. Muat ulang sebelum menyimpan.",
        ));
    }
    let [name, contact_name, email, phone, note] = contact_values(&contact);
    let change = db.prepare("UPDATE suppliers SET name = ?5, contact_name = ?6, email = ?7, phone = ?8, note = ?9,
        active = ?10, revision = revision + 1, updated_at = ?11, actor_id = ?12, device_id = ?13, mutation_key = ?14
        WHERE id = ?1 AND merchant_id = ?2 AND outlet_id = ?3 AND revision = ?4 AND mutation_key <> ?14 RETURNING id")
        .bind(&[d1_str(id),d1_str(&claims.merchant_id),d1_str(&claims.outlet_id),d1_i64(input.revision)?,
            name,contact_name,email,phone,note,d1_i64(active)?,d1_str(&now_utc_rfc3339()),d1_str(&claims.user_id),
            d1_str(&claims.device_id),d1_str(&input.idempotency_key)])?.first::<String>(Some("id")).await;
    match change {
        Ok(changed) => {
            let latest = get(db, claims, id).await?;
            if changed.is_some() || replay(&latest) {
                Ok(latest.into())
            } else {
                Err(ApiFailure::conflict(
                    "Pemasok sudah berubah. Muat ulang sebelum menyimpan.",
                ))
            }
        }
        Err(error) if error.to_string().contains("UNIQUE constraint") => Err(ApiFailure::conflict(
            "Kunci perubahan metadata sudah digunakan",
        )),
        Err(error) => Err(error.into()),
    }
}

async fn body<T: DeserializeOwned>(req: &mut Request) -> Result<T, ApiFailure> {
    req.json()
        .await
        .map_err(|_| ApiFailure::bad_request("Data pemasok tidak valid"))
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
            _ => Err(ApiFailure::not_found("Endpoint pemasok tidak ditemukan")),
        };
    }
    let id = suffix.strip_prefix('/').unwrap_or_default();
    validate_id(id)?;
    let result = match method {
        Method::Get => get(db, claims, id).await?.into(),
        Method::Put => update(db, claims, id, body(req).await?).await?,
        _ => return Err(ApiFailure::not_found("Endpoint pemasok tidak ditemukan")),
    };
    Ok(json_response(200, &result)?)
}

pub const PRODUCT_CODES: &str = "/api/v1/inventory/supplier-product-codes";
pub const MATCH_CODES: &str = "/api/v1/inventory/supplier-product-codes/match";

fn item_code(value: &str) -> Result<&str, ApiFailure> {
    let value = value.trim();
    if value.is_empty() || value.len() > 80 || value.chars().any(char::is_control) {
        return Err(ApiFailure::bad_request(
            "Kode barang pemasok maksimal 80 byte",
        ));
    }
    Ok(value)
}

pub async fn handle_product_codes(
    req: &mut Request,
    db: &D1Database,
    claims: &SessionClaims,
    path: &str,
    method: &Method,
) -> Result<Response, ApiFailure> {
    use newsystem_pos_shared_types::{MatchPurchaseCodes, PurchaseCodeMatch, SupplierProductCode};
    match (path, method) {
        (PRODUCT_CODES, Method::Put) => {
            enforce_permission(claims, Permission::InventoryAdjust)
                .map_err(|error| ApiFailure::forbidden(error.to_string()))?;
            let mut input: SupplierProductCode = body(req).await?;
            validate_id(&input.supplier_id)?;
            validate_id(&input.product_id)?;
            input.supplier_sku = item_code(&input.supplier_sku)?.to_owned();
            let saved = db.prepare(
                "INSERT INTO supplier_product_codes (merchant_id,outlet_id,supplier_id,supplier_sku,product_id)
                 SELECT s.merchant_id,s.outlet_id,s.id,?4,p.id FROM suppliers s JOIN products p
                    ON p.merchant_id=s.merchant_id AND p.outlet_id=s.outlet_id AND p.active=1
                 WHERE s.merchant_id=?1 AND s.outlet_id=?2 AND s.id=?3 AND s.active=1 AND p.id=?5
                 ON CONFLICT(merchant_id,outlet_id,supplier_id,supplier_sku) DO UPDATE
                   SET product_id=excluded.product_id
                 RETURNING product_id",
            ).bind(&[
                d1_str(&claims.merchant_id), d1_str(&claims.outlet_id), d1_str(&input.supplier_id),
                d1_str(&input.supplier_sku), d1_str(&input.product_id),
            ])?.first::<String>(Some("product_id")).await?;
            if saved.is_none() {
                return Err(ApiFailure::not_found(
                    "Pemasok atau produk aktif tidak ditemukan",
                ));
            }
            Ok(json_response(200, &input)?)
        }
        (MATCH_CODES, Method::Post) => {
            enforce_permission(claims, Permission::InventoryRead)
                .map_err(|error| ApiFailure::forbidden(error.to_string()))?;
            let input: MatchPurchaseCodes = body(req).await?;
            validate_id(&input.supplier_id)?;
            if !(1..=newsystem_pos_domain::MAX_PURCHASE_LINES).contains(&input.codes.len()) {
                return Err(ApiFailure::bad_request("Cocokkan 1–20 kode per nota"));
            }
            if get(db, claims, &input.supplier_id).await?.active != 1 {
                return Err(ApiFailure::not_found("Pemasok aktif tidak ditemukan"));
            }
            let codes = input
                .codes
                .iter()
                .map(|value| item_code(value))
                .collect::<Result<Vec<_>, _>>()?;
            let encoded = serde_json::to_string(&codes)
                .map_err(|_| ApiFailure::internal("Kode barang tidak tersedia"))?;
            let matched = db
                .prepare(
                    "WITH codes AS (SELECT DISTINCT value FROM json_each(?4))
                 SELECT c.value AS code,p.id AS product_id FROM codes c JOIN products p
                    ON p.merchant_id=?1 AND p.outlet_id=?2 AND p.active=1 AND p.sku=c.value COLLATE NOCASE
                 UNION
                 SELECT c.value,p.id FROM codes c JOIN products p
                    ON p.merchant_id=?1 AND p.outlet_id=?2 AND p.active=1 AND p.item_code=c.value COLLATE NOCASE
                 UNION
                 SELECT c.value,p.id FROM codes c JOIN products p
                    ON p.merchant_id=?1 AND p.outlet_id=?2 AND p.active=1 AND p.barcode=c.value
                 UNION
                 SELECT c.value,p.id FROM codes c JOIN supplier_product_codes m
                    ON m.merchant_id=?1 AND m.outlet_id=?2 AND m.supplier_id=?3 AND m.supplier_sku=c.value
                 JOIN products p ON p.id=m.product_id AND p.merchant_id=?1 AND p.outlet_id=?2 AND p.active=1",
                )
                .bind(&[
                    d1_str(&claims.merchant_id),
                    d1_str(&claims.outlet_id),
                    d1_str(&input.supplier_id),
                    d1_str(&encoded),
                ])?
                .all()
                .await?
                .results::<PurchaseCodeMatch>()?;
            Ok(json_response(200, &matched)?)
        }
        _ => Err(ApiFailure::not_found(
            "Endpoint kode barang pemasok tidak ditemukan",
        )),
    }
}
