use newsystem_pos_security::SessionClaims;
use newsystem_pos_shared_types::{new_uuid_v7, now_utc_rfc3339, CreateGrowthOutlet, GrowthOutlet};
use worker::D1Database;

use crate::db::{d1_opt_str, d1_str, ApiFailure};

use super::{first, parse_id};

const OUTLETS: &str = "SELECT id,name,address,created_at FROM outlets WHERE merchant_id=?1";

pub(super) async fn list(db: &D1Database, merchant: &str) -> Result<Vec<GrowthOutlet>, ApiFailure> {
    Ok(db
        .prepare(format!("{OUTLETS} ORDER BY created_at,id"))
        .bind(&[d1_str(merchant)])?
        .all()
        .await?
        .results()?)
}

pub(super) async fn create(
    db: &D1Database,
    claims: &SessionClaims,
    request: CreateGrowthOutlet,
) -> Result<(bool, GrowthOutlet), ApiFailure> {
    let key = parse_id(&request.idempotency_key)?;
    let name = request.name.trim();
    let address = request
        .address
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if name.is_empty()
        || name.chars().count() > 80
        || address.is_some_and(|value| value.chars().count() > 240)
    {
        return Err(ApiFailure::bad_request(
            "Isi nama outlet hingga 80 karakter dan alamat hingga 240 karakter",
        ));
    }
    let merchant = &claims.merchant_id;
    let id = new_uuid_v7();
    let now = now_utc_rfc3339();
    let results = db
        .batch(vec![
            db.prepare(
                "INSERT INTO outlets(id,merchant_id,name,address,created_at,growth_create_key)
            VALUES (?1,?2,?3,?4,?5,?6) ON CONFLICT(merchant_id,growth_create_key) DO NOTHING",
            )
            .bind(&[
                d1_str(&id),
                d1_str(merchant),
                d1_str(name),
                d1_opt_str(address),
                d1_str(&now),
                d1_str(&key),
            ])?,
            db.prepare(
                "INSERT INTO outlet_sync_state(outlet_id,merchant_id,last_seq,updated_at)
            SELECT id,merchant_id,0,created_at FROM outlets WHERE id=?1 AND merchant_id=?2",
            )
            .bind(&[d1_str(&id), d1_str(merchant)])?,
            db.prepare(
                "INSERT INTO audit_events(id,merchant_id,outlet_id,actor_user_id,device_id,action,
            entity_type,entity_id,details_json,created_at)
            SELECT ?1,merchant_id,id,?2,?3,'OUTLET_CREATED','outlet',id,'{}',?4
            FROM outlets WHERE id=?5 AND merchant_id=?6",
            )
            .bind(&[
                d1_str(&new_uuid_v7()),
                d1_str(&claims.user_id),
                d1_str(&claims.device_id),
                d1_str(&now),
                d1_str(&id),
                d1_str(merchant),
            ])?,
            db.prepare(format!("{OUTLETS} AND growth_create_key=?2"))
                .bind(&[d1_str(merchant), d1_str(&key)])?,
        ])
        .await?;
    let outlet = first::<GrowthOutlet>(&results[3])?
        .ok_or_else(|| ApiFailure::internal("Outlet tersimpan tidak tersedia"))?;
    if outlet.name != name || outlet.address.as_deref() != address {
        return Err(ApiFailure::conflict(
            "Kunci permintaan sudah dipakai untuk outlet berbeda",
        ));
    }
    Ok((outlet.id == id, outlet))
}
