use super::*;
use newsystem_pos_shared_types::{
    ContactLog, CustomerHistory, CustomerSale, FollowUp, OutletPromo, Role,
};

pub(super) async fn promos(
    req: &mut Request,
    db: &D1Database,
    c: &SessionClaims,
    method: &Method,
) -> Result<Response, ApiFailure> {
    if !c.role.has_permission(Permission::DiscountOverride)
        || (*method != Method::Get && c.role != Role::Owner)
    {
        return Err(ApiFailure::forbidden("Tidak dapat mengelola promo"));
    }
    let scope = [d1_str(&c.merchant_id), d1_str(&c.outlet_id)];
    match method {
        Method::Post => {
            let p: OutletPromo = body(req).await?;
            if p.code.is_empty()
                || p.code.len() > 32
                || !p
                    .code
                    .bytes()
                    .all(|v| v.is_ascii_uppercase() || v.is_ascii_digit() || v == b'-')
                || !(1..=999999999999).contains(&p.amount)
                || !(0..=999999999999).contains(&p.minimum)
            {
                return Err(ApiFailure::bad_request("Periksa kode dan nilai promo"));
            }
            match (&p.first_product, &p.second_product) {
                (None, None) => {}
                (Some(a), Some(b)) if a != b => {
                    check_id(a)?;
                    check_id(b)?;
                    let n=db.prepare("SELECT count(*) AS n FROM products WHERE merchant_id=?1 AND outlet_id=?2 AND active=1 AND id IN (?3,?4)").bind(&[scope[0].clone(),scope[1].clone(),d1_str(a),d1_str(b)])?.first::<i32>(Some("n")).await?;
                    if n != Some(2) {
                        return Err(ApiFailure::bad_request("Pilih dua produk aktif"));
                    }
                }
                _ => return Err(ApiFailure::bad_request("Pilih dua produk berbeda")),
            }
            let result=db.prepare("INSERT OR IGNORE INTO outlet_promos(merchant_id,outlet_id,code,amount,minimum,first_product,second_product) VALUES(?1,?2,?3,?4,?5,?6,?7)").bind(&[scope[0].clone(),scope[1].clone(),d1_str(&p.code),d1_i64(p.amount)?,d1_i64(p.minimum)?,d1_opt_str(p.first_product.as_deref()),d1_opt_str(p.second_product.as_deref())])?.run().await?;
            if result.meta()?.and_then(|m| m.changes) == Some(0) {
                return Err(ApiFailure::conflict("Kode sudah digunakan"));
            }
        }
        Method::Put => {
            let code: String = body(req).await?;
            db.prepare(
                "DELETE FROM outlet_promos WHERE merchant_id=?1 AND outlet_id=?2 AND code=?3",
            )
            .bind(&[scope[0].clone(), scope[1].clone(), d1_str(&code)])?
            .run()
            .await?;
        }
        Method::Get => {}
        _ => return Err(ApiFailure::bad_request("Metode tidak didukung")),
    }
    let list=db.prepare("SELECT code,amount,minimum,first_product,second_product FROM outlet_promos WHERE merchant_id=?1 AND outlet_id=?2 ORDER BY code").bind(&scope)?.all().await?.results::<OutletPromo>()?;
    Ok(json_response(200, &list)?)
}

pub(super) async fn history(
    req: &mut Request,
    db: &D1Database,
    c: &SessionClaims,
    id: &str,
    method: &Method,
) -> Result<Response, ApiFailure> {
    check_id(id)?;
    customer(db, c, id).await?;
    let scope = [d1_str(&c.merchant_id), d1_str(&c.outlet_id), d1_str(id)];
    if *method == Method::Post {
        let log: ContactLog = body(req).await?;
        check_id(&log.id)?;
        let msg = clean(&log.message, 300)?;
        if msg.is_empty() || log.follow_up.as_deref().is_some_and(|d| !valid_due_date(d)) {
            return Err(ApiFailure::bad_request("Periksa catatan dan tanggal"));
        }
        db.prepare("INSERT OR IGNORE INTO customer_contacts(merchant_id,outlet_id,customer_id,id,actor_id,recorded_at,message,follow_up) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)").bind(&[scope[0].clone(),scope[1].clone(),scope[2].clone(),d1_str(&log.id),d1_str(&c.user_id),d1_str(&now_utc_rfc3339()),d1_str(msg),d1_opt_str(log.follow_up.as_deref())])?.run().await?;
    }
    let contacts=db.prepare("SELECT id,recorded_at,message,follow_up FROM customer_contacts WHERE merchant_id=?1 AND outlet_id=?2 AND customer_id=?3 ORDER BY recorded_at DESC,id DESC LIMIT 30").bind(&scope)?.all().await?.results::<ContactLog>()?;
    let sales = if c.role.has_permission(Permission::SalesRead) {
        db.prepare("SELECT receipt_number,grand_total_idr,accepted_at FROM sales_transactions WHERE merchant_id=?1 AND outlet_id=?2 AND customer_id=?3 AND status='COMPLETED' AND payment_verification='PAID_VERIFIED' AND reconciliation_required=0 ORDER BY accepted_at DESC LIMIT 30").bind(&scope)?.all().await?.results::<CustomerSale>()?
    } else {
        vec![]
    };
    Ok(json_response(200, &CustomerHistory { sales, contacts })?)
}

pub(super) async fn followups(db: &D1Database, c: &SessionClaims) -> Result<Response, ApiFailure> {
    let rows=db.prepare("SELECT l.customer_id,c.name,l.message,l.follow_up FROM customer_contacts l JOIN customers c ON c.id=l.customer_id AND c.merchant_id=l.merchant_id AND c.outlet_id=l.outlet_id WHERE l.merchant_id=?1 AND l.outlet_id=?2 AND l.follow_up IS NOT NULL AND l.id=(SELECT x.id FROM customer_contacts x WHERE x.merchant_id=l.merchant_id AND x.outlet_id=l.outlet_id AND x.customer_id=l.customer_id ORDER BY recorded_at DESC,id DESC LIMIT 1) ORDER BY l.follow_up LIMIT 100").bind(&[d1_str(&c.merchant_id),d1_str(&c.outlet_id)])?.all().await?.results::<FollowUp>()?;
    Ok(json_response(200, &rows)?)
}
