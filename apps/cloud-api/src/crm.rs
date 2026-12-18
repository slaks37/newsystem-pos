mod daily;
use newsystem_pos_security::SessionClaims;
use newsystem_pos_shared_types::{
    can_manage_customers, now_utc_rfc3339, CreateReceivable, Customer, CustomerContact,
    CustomerMembership, CustomerPage, CustomerReceivable, LookupMembership, Permission,
    ReceivablePage, SaveCustomer,
};
use serde::{de::DeserializeOwned, Deserialize};
use worker::{D1Database, Method, Request, Response};

use crate::{
    db::{d1_i64, d1_opt_str, d1_str, ApiFailure},
    json_response,
};

const CUSTOMERS: &str = "/api/v1/crm/customers";
const RECEIVABLES: &str = "/api/v1/crm/receivables";
const CUSTOMER_FIELDS: &str = "id,revision,name,phone,member_code,note";
const RECEIVABLE_FIELDS: &str =
    "r.id,r.customer_id,c.name AS customer_name,r.reference,r.amount_idr,r.due_on,r.paid_at";
const RECEIVABLE_SOURCE: &str = "FROM customer_receivables r JOIN customers c
    ON c.id=r.customer_id AND c.merchant_id=r.merchant_id AND c.outlet_id=r.outlet_id";

#[derive(Deserialize)]
struct CustomerRow {
    #[serde(flatten)]
    customer: Customer,
    actor_id: String,
    mutation_key: String,
}

fn check_id(value: &str) -> Result<(), ApiFailure> {
    if uuid::Uuid::parse_str(value)
        .is_ok_and(|id| !id.is_nil() && id.hyphenated().to_string() == value)
    {
        Ok(())
    } else {
        Err(ApiFailure::bad_request(
            "ID atau kunci permintaan tidak valid",
        ))
    }
}

fn clean(value: &str, max: usize) -> Result<&str, ApiFailure> {
    let value = value.trim();
    if value.len() > max || value.chars().any(char::is_control) {
        return Err(ApiFailure::bad_request(
            "Panjang atau karakter isian tidak valid",
        ));
    }
    Ok(value)
}

fn optional(value: Option<String>, max: usize) -> Result<Option<String>, ApiFailure> {
    let value = clean(value.as_deref().unwrap_or_default(), max)?;
    Ok((!value.is_empty()).then(|| value.to_owned()))
}

fn normalize(input: CustomerContact) -> Result<CustomerContact, ApiFailure> {
    let name = clean(&input.name, 150)?.to_owned();
    if name.is_empty() {
        return Err(ApiFailure::bad_request("Nama pelanggan wajib diisi"));
    }
    let member_code = optional(input.member_code, 48)?;
    if member_code.as_ref().is_some_and(|code| {
        !code
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    }) {
        return Err(ApiFailure::bad_request(
            "Kode anggota hanya boleh berisi huruf, angka, tanda hubung atau garis bawah",
        ));
    }
    Ok(CustomerContact {
        name,
        phone: optional(input.phone, 40)?,
        member_code,
        note: optional(input.note, 500)?,
    })
}

pub(super) fn valid_due_date(value: &str) -> bool {
    value.len() == 10
        && chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d")
            .is_ok_and(|day| day.to_string() == value && !value.starts_with("0000"))
}

fn customer_not_found() -> ApiFailure {
    ApiFailure::not_found("Pelanggan tidak ditemukan")
}

async fn customer(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
) -> Result<CustomerRow, ApiFailure> {
    db.prepare(format!(
        "SELECT {CUSTOMER_FIELDS},actor_id,mutation_key FROM customers
         WHERE merchant_id=?1 AND outlet_id=?2 AND id=?3",
    ))
    .bind(&[
        d1_str(&claims.merchant_id),
        d1_str(&claims.outlet_id),
        d1_str(id),
    ])?
    .first::<CustomerRow>(None)
    .await?
    .ok_or_else(customer_not_found)
}

async fn list_customers(
    db: &D1Database,
    claims: &SessionClaims,
    req: &Request,
) -> Result<CustomerPage, ApiFailure> {
    let mut query = None;
    let mut after = None;
    for (key, value) in req.url()?.query_pairs() {
        match key.as_ref() {
            "q" => query = optional(Some(value.into_owned()), 100)?,
            "after" => {
                check_id(&value)?;
                after = Some(value.into_owned());
            }
            _ => {}
        }
    }
    let mut customers = db
        .prepare(format!(
            "SELECT {CUSTOMER_FIELDS} FROM customers
         WHERE merchant_id=?1 AND outlet_id=?2 AND id>COALESCE(?3,'')
           AND (?4 IS NULL OR instr(lower(name),lower(?4))>0 OR instr(phone,?4)>0
                OR instr(lower(member_code),lower(?4))>0)
         ORDER BY id LIMIT 51",
        ))
        .bind(&[
            d1_str(&claims.merchant_id),
            d1_str(&claims.outlet_id),
            d1_opt_str(after.as_deref()),
            d1_opt_str(query.as_deref()),
        ])?
        .all()
        .await?
        .results::<Customer>()?;
    let next_after = if customers.len() > 50 {
        customers.pop();
        customers.last().map(|item| item.id.clone())
    } else {
        None
    };
    Ok(CustomerPage {
        customers,
        next_after,
    })
}

async fn save_customer(
    db: &D1Database,
    claims: &SessionClaims,
    route_id: Option<&str>,
    input: SaveCustomer,
) -> Result<Customer, ApiFailure> {
    check_id(&input.idempotency_key)?;
    let contact = normalize(input.contact)?;
    let id = route_id.unwrap_or(&input.idempotency_key);
    let expected = match (route_id, input.revision) {
        (None, None) => 0,
        (Some(_), Some(revision)) if revision > 0 => revision,
        _ => return Err(ApiFailure::bad_request("Revisi pelanggan tidak valid")),
    };
    let now = now_utc_rfc3339();
    let fields = [
        d1_str(&claims.merchant_id),
        d1_str(&claims.outlet_id),
        d1_str(id),
        d1_str(&contact.name),
        d1_opt_str(contact.phone.as_deref()),
        d1_opt_str(contact.member_code.as_deref()),
        d1_opt_str(contact.note.as_deref()),
        d1_str(&claims.user_id),
        d1_str(&claims.device_id),
        d1_str(&now),
        d1_str(&input.idempotency_key),
        d1_i64(expected)?,
    ];
    let sql = if route_id.is_none() {
        "INSERT INTO customers (merchant_id,outlet_id,id,name,phone,member_code,note,created_by,
           actor_id,device_id,created_at,updated_at,mutation_key,revision)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?8,?9,?10,?10,?11,?12+1)
         ON CONFLICT DO NOTHING"
    } else {
        "UPDATE customers SET name=?4,phone=?5,member_code=?6,note=?7,actor_id=?8,device_id=?9,
           updated_at=?10,mutation_key=?11,revision=revision+1
         WHERE merchant_id=?1 AND outlet_id=?2 AND id=?3 AND revision=?12 AND mutation_key<>?11"
    };
    if let Err(error) = db.prepare(sql).bind(&fields)?.run().await {
        if error.to_string().contains("UNIQUE constraint") {
            return Err(ApiFailure::conflict(
                "Kode anggota sudah digunakan di cabang ini",
            ));
        }
        return Err(error.into());
    }
    match customer(db, claims, id).await {
        Ok(row)
            if row.actor_id == claims.user_id
                && row.mutation_key == input.idempotency_key
                && expected.checked_add(1) == Some(row.customer.revision)
                && row.customer.contact == contact =>
        {
            Ok(row.customer)
        }
        Err(error) if route_id.is_some() => Err(error),
        Err(error) if error.status != 404 => Err(error),
        _ => Err(ApiFailure::conflict(
            "Pelanggan sudah berubah atau kode anggota sudah dipakai",
        )),
    }
}

async fn receivable(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
) -> Result<CustomerReceivable, ApiFailure> {
    db.prepare(format!(
        "SELECT {RECEIVABLE_FIELDS} {RECEIVABLE_SOURCE}
         WHERE r.merchant_id=?1 AND r.outlet_id=?2 AND r.id=?3",
    ))
    .bind(&[
        d1_str(&claims.merchant_id),
        d1_str(&claims.outlet_id),
        d1_str(id),
    ])?
    .first::<CustomerReceivable>(None)
    .await?
    .ok_or_else(|| ApiFailure::not_found("Tagihan pelanggan tidak ditemukan"))
}

async fn list_receivables(
    db: &D1Database,
    claims: &SessionClaims,
    req: &Request,
) -> Result<ReceivablePage, ApiFailure> {
    let mut after = None;
    let mut customer_id = None;
    let mut paid = false;
    for (key, value) in req.url()?.query_pairs() {
        match key.as_ref() {
            "customer_id" => {
                check_id(&value)?;
                customer_id = Some(value.into_owned());
            }
            "after" => after = Some(value.into_owned()),
            "status" => {
                paid = match value.as_ref() {
                    "open" => false,
                    "paid" => true,
                    _ => return Err(ApiFailure::bad_request("Status tagihan tidak valid")),
                }
            }
            _ => {}
        }
    }
    let (day, id) = if let Some(after) = after.as_deref() {
        let (day, id) = after
            .split_once('|')
            .filter(|(day, _)| valid_due_date(day))
            .ok_or_else(|| ApiFailure::bad_request("Kursor tagihan tidak valid"))?;
        check_id(id)?;
        (Some(day), Some(id))
    } else {
        (None, None)
    };
    let mut receivables = db
        .prepare(format!(
            "SELECT {RECEIVABLE_FIELDS} {RECEIVABLE_SOURCE}
         WHERE r.merchant_id=?1 AND r.outlet_id=?2 AND (?3 IS NULL OR r.customer_id=?3)
           AND (r.paid_at IS NOT NULL)=?4 AND (?5 IS NULL OR (r.due_on,r.id)>(?5,?6))
         ORDER BY r.due_on,r.id LIMIT 51",
        ))
        .bind(&[
            d1_str(&claims.merchant_id),
            d1_str(&claims.outlet_id),
            d1_opt_str(customer_id.as_deref()),
            d1_i64(i64::from(paid))?,
            d1_opt_str(day),
            d1_opt_str(id),
        ])?
        .all()
        .await?
        .results::<CustomerReceivable>()?;
    let next_after = if receivables.len() > 50 {
        receivables.pop();
        receivables
            .last()
            .map(|last| format!("{}|{}", last.due_on, last.id))
    } else {
        None
    };
    Ok(ReceivablePage {
        receivables,
        next_after,
    })
}

async fn create_receivable(
    db: &D1Database,
    claims: &SessionClaims,
    input: CreateReceivable,
) -> Result<CustomerReceivable, ApiFailure> {
    let id = &input.idempotency_key;
    check_id(id)?;
    check_id(&input.customer_id)?;
    let reference = clean(&input.reference, 120)?;
    if reference.is_empty()
        || !valid_due_date(&input.due_on)
        || !(1..=1_000_000_000_000).contains(&input.amount_idr)
    {
        return Err(ApiFailure::bad_request(
            "Isi referensi, nominal Rupiah dan tanggal jatuh tempo yang valid",
        ));
    }
    customer(db, claims, &input.customer_id).await?;
    db.prepare(
        "INSERT INTO customer_receivables (id,merchant_id,outlet_id,customer_id,reference,amount_idr,due_on,
           created_by,actor_id,device_id,created_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?8,?9,?10) ON CONFLICT DO NOTHING",
    ).bind(&[
        d1_str(id), d1_str(&claims.merchant_id), d1_str(&claims.outlet_id), d1_str(&input.customer_id),
        d1_str(reference), d1_i64(input.amount_idr)?, d1_str(&input.due_on),
        d1_str(&claims.user_id), d1_str(&claims.device_id), d1_str(&now_utc_rfc3339()),
    ])?.run().await?;
    let author = db.prepare(
        "SELECT created_by FROM customer_receivables WHERE id=?1 AND merchant_id=?2 AND outlet_id=?3",
    ).bind(&[d1_str(id), d1_str(&claims.merchant_id), d1_str(&claims.outlet_id)])?
        .first::<String>(Some("created_by")).await?;
    if author.as_deref() == Some(&claims.user_id) {
        let record = receivable(db, claims, id).await?;
        if record.customer_id == input.customer_id
            && record.reference == reference
            && record.due_on == input.due_on
            && record.amount_idr == input.amount_idr
        {
            return Ok(record);
        }
    }
    Err(ApiFailure::conflict(
        "Referensi tagihan atau kunci permintaan sudah digunakan",
    ))
}

async fn mark_paid(
    db: &D1Database,
    claims: &SessionClaims,
    id: &str,
) -> Result<CustomerReceivable, ApiFailure> {
    db.prepare(
        "UPDATE customer_receivables SET paid_at=?4,actor_id=?5,device_id=?6
         WHERE id=?1 AND merchant_id=?2 AND outlet_id=?3 AND paid_at IS NULL",
    )
    .bind(&[
        d1_str(id),
        d1_str(&claims.merchant_id),
        d1_str(&claims.outlet_id),
        d1_str(&now_utc_rfc3339()),
        d1_str(&claims.user_id),
        d1_str(&claims.device_id),
    ])?
    .run()
    .await?;
    receivable(db, claims, id).await
}

async fn body<T: DeserializeOwned>(req: &mut Request) -> Result<T, ApiFailure> {
    req.json()
        .await
        .map_err(|_| ApiFailure::bad_request("Isian pelanggan tidak valid"))
}

pub fn is_route(path: &str) -> bool {
    path.starts_with("/api/v1/crm/")
}

pub async fn handle(
    req: &mut Request,
    db: &D1Database,
    claims: &SessionClaims,
    path: &str,
    method: &Method,
) -> Result<Response, ApiFailure> {
    if path == "/api/v1/crm/membership/lookup" && method == &Method::Post {
        if !claims.role.has_permission(Permission::SalesCreate) {
            return Err(ApiFailure::forbidden(
                "Peran ini tidak dapat memilih anggota di kasir",
            ));
        }
        let input: LookupMembership = body(req).await?;
        let code = clean(&input.member_code, 48)?;
        if code.is_empty()
            || !code
                .bytes()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, b'-' | b'_'))
        {
            return Err(ApiFailure::bad_request("Kode anggota tidak valid"));
        }
        let member = db.prepare(
            "SELECT id AS customer_id,member_code FROM customers WHERE merchant_id=?1 AND outlet_id=?2 AND member_code=?3"
        ).bind(&[d1_str(&claims.merchant_id),d1_str(&claims.outlet_id),d1_str(code)])?
        .first::<CustomerMembership>(None).await?
        .ok_or_else(|| ApiFailure::not_found("Kode anggota tidak ditemukan di outlet ini"))?;
        return Ok(json_response(200, &member)?);
    }
    if path == "/api/v1/crm/promos" {
        return daily::promos(req, db, claims, method).await;
    }
    if !can_manage_customers(claims.role) {
        return Err(ApiFailure::forbidden(
            "Peran ini tidak dapat mengakses data pelanggan",
        ));
    }
    if path == "/api/v1/crm/follow-ups" && *method == Method::Get {
        return daily::followups(db, claims).await;
    }
    if let Some(id) = path
        .strip_prefix("/api/v1/crm/history/")
        .filter(|_| matches!(method, Method::Get | Method::Post))
    {
        return daily::history(req, db, claims, id, method).await;
    }
    match (path, method) {
        (CUSTOMERS, Method::Get) => {
            Ok(json_response(200, &list_customers(db, claims, req).await?)?)
        }
        (CUSTOMERS, Method::Post) => Ok(json_response(
            201,
            &save_customer(db, claims, None, body(req).await?).await?,
        )?),
        (RECEIVABLES, Method::Get) => Ok(json_response(
            200,
            &list_receivables(db, claims, req).await?,
        )?),
        (RECEIVABLES, Method::Post) => Ok(json_response(
            201,
            &create_receivable(db, claims, body(req).await?).await?,
        )?),
        (path, Method::Get) if path.starts_with("/api/v1/crm/customers/") => {
            let id = path.trim_start_matches("/api/v1/crm/customers/");
            check_id(id)?;
            Ok(json_response(
                200,
                &customer(db, claims, id).await?.customer,
            )?)
        }
        (path, Method::Put) if path.starts_with("/api/v1/crm/customers/") => {
            let id = path.trim_start_matches("/api/v1/crm/customers/");
            check_id(id)?;
            Ok(json_response(
                200,
                &save_customer(db, claims, Some(id), body(req).await?).await?,
            )?)
        }
        (path, Method::Post)
            if path.starts_with("/api/v1/crm/receivables/") && path.ends_with("/paid") =>
        {
            let id = path
                .strip_prefix("/api/v1/crm/receivables/")
                .and_then(|suffix| suffix.strip_suffix("/paid"))
                .ok_or_else(|| ApiFailure::not_found("Endpoint tagihan tidak ditemukan"))?;
            check_id(id)?;
            Ok(json_response(200, &mark_paid(db, claims, id).await?)?)
        }
        _ => Err(ApiFailure::not_found("Endpoint pelanggan tidak ditemukan")),
    }
}
