use crate::{
    db::{d1_i64, d1_str, ApiFailure},
    json_response,
};
use newsystem_pos_security::SessionClaims;
use newsystem_pos_shared_types::{now_utc_rfc3339, Permission};
use serde::Deserialize;
use worker::{D1Database, Method, Request, Response};

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
enum Action {
    Share {
        note: String,
        items: String,
        last_step: i64,
    },
    Park {
        note: String,
        items: String,
        last_step: i64,
        cart: Vec<Line>,
    },
    Take,
    Received,
    Advance,
    Archive,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
    product_id: String,
    quantity_milli: i64,
}
#[derive(Deserialize)]
struct Command {
    id: String,
    step: i64,
    #[serde(flatten)]
    action: Action,
}

pub async fn handle(
    req: &mut Request,
    db: &D1Database,
    c: &SessionClaims,
    method: &Method,
) -> Result<Response, ApiFailure> {
    if !c.role.has_permission(Permission::SalesCreate) {
        return Err(ApiFailure::forbidden("Perlu akses kasir"));
    }
    let m = d1_str(&c.merchant_id);
    let o = d1_str(&c.outlet_id);
    if method == &Method::Post {
        let Command { id, step, action } = req
            .json()
            .await
            .map_err(|_| ApiFailure::bad_request("Perintah tidak valid"))?;
        if !uuid::Uuid::parse_str(&id).is_ok_and(|v| !v.is_nil() && v.to_string() == id)
            || !(0..=5).contains(&step)
        {
            return Err(ApiFailure::bad_request("Kode atau tahap tidak valid"));
        }
        let args = [m.clone(), o.clone(), d1_str(&id), d1_i64(step)?];
        let stmt = match action {
            Action::Take=>db.prepare("UPDATE outlet_board SET claimed_by=?5 WHERE merchant_id=?1 AND outlet_id=?2 AND id=?3 AND step=?4 AND closed=0 AND cart IS NOT NULL AND (claimed_by IS NULL OR claimed_by=?5) RETURNING id").bind(&[args.as_slice(),&[d1_str(&c.device_id)]].concat())?,
            Action::Received=>db.prepare("UPDATE outlet_board SET closed=1,note='',items='',cart=NULL WHERE merchant_id=?1 AND outlet_id=?2 AND id=?3 AND step=?4 AND claimed_by=?5 RETURNING id").bind(&[args.as_slice(),&[d1_str(&c.device_id)]].concat())?,
            Action::Park{note,items,last_step,cart}=>{
                if !(1..=100).contains(&cart.len())||note.trim().is_empty()||note.chars().count()>120||items.len()>4096||step>last_step||!matches!(last_step,1|3|5){return Err(ApiFailure::bad_request("Periksa keranjang"))}
                let mut lines=Vec::new();
                for l in cart{
                    if uuid::Uuid::parse_str(&l.product_id).is_err()||!(1..=999999999).contains(&l.quantity_milli){return Err(ApiFailure::bad_request("Periksa item"))}
                    lines.push(serde_json::json!({"product_id":l.product_id,"quantity_milli":l.quantity_milli}));
                }
                db.prepare("INSERT INTO outlet_board(merchant_id,outlet_id,id,step,creator,note,items,last_step,created,cart)
                 SELECT ?1,?2,?3,?4,?5,?6,?7,?8,?9,?10 WHERE (SELECT count(*) FROM outlet_board WHERE merchant_id=?1 AND outlet_id=?2 AND closed=0)<100
                 AND NOT EXISTS (SELECT 1 FROM json_each(?10) j WHERE NOT EXISTS (SELECT 1 FROM products WHERE merchant_id=?1 AND outlet_id=?2 AND id=json_extract(j.value,'$.product_id') AND active=1))
                 ON CONFLICT(merchant_id,outlet_id,id) DO UPDATE SET step=outlet_board.step WHERE cart=?10 AND creator=?5 AND closed=0 RETURNING id")
                 .bind(&[args.as_slice(),&[d1_str(&c.user_id),d1_str(&note),d1_str(&items),d1_i64(last_step)?,d1_str(&now_utc_rfc3339()),d1_str(&serde_json::Value::Array(lines).to_string())]].concat())?
            }
            Action::Share { note, items, last_step } => {
                if !matches!(last_step, 1 | 3 | 5)
                    || step > last_step
                    || note.trim().is_empty()
                    || items.trim().is_empty()
                    || note.chars().count() > 120
                    || items.len() > 4096
                    || note.chars().chain(items.chars()).any(char::is_control)
                {
                    return Err(ApiFailure::bad_request("Periksa panjang dan isi pesanan"));
                }
                // A retry must not rewind work already started on another device.
                db.prepare(
                    "INSERT INTO outlet_board(merchant_id,outlet_id,id,step,creator,note,items,last_step,created)
                     SELECT ?1,?2,?3,?4,?5,?6,?7,?8,?9 FROM merchants WHERE id=?1
                       AND ?8=CASE WHEN retail_format='minimarket' THEN 1 WHEN sector='laundry' THEN 5 ELSE 3 END
                       AND (SELECT COUNT(*) FROM outlet_board WHERE merchant_id=?1 AND outlet_id=?2 AND closed=0)<100
                     ON CONFLICT(merchant_id,outlet_id,id) DO UPDATE SET step=outlet_board.step
                     WHERE closed=0 AND creator=?5 AND note=?6 AND items=?7 AND last_step=?8 RETURNING id"
                ).bind(&[args.as_slice(), &[
                    d1_str(&c.user_id), d1_str(&note), d1_str(&items),
                    d1_i64(last_step)?, d1_str(&now_utc_rfc3339()),
                ]].concat())?
            }
            Action::Advance => db.prepare(
                "UPDATE outlet_board SET step=step+1 WHERE merchant_id=?1 AND outlet_id=?2
                 AND id=?3 AND step=?4 AND closed=0 AND cart IS NULL AND step<last_step RETURNING id"
            ).bind(&args)?,
            Action::Archive => db.prepare(
                "UPDATE outlet_board SET closed=1,items='',note='' WHERE merchant_id=?1 AND outlet_id=?2
                 AND id=?3 AND step=?4 AND closed=0 AND cart IS NULL AND (step=last_step OR creator=?5) RETURNING id"
            ).bind(&[args.as_slice(), &[d1_str(&c.user_id)]].concat())?,
        };
        if stmt.first::<String>(Some("id")).await?.is_none() {
            return Err(ApiFailure::conflict(
                "Muat ulang antrean. Periksa tahap, akses, atau batas 100 pesanan.",
            ));
        }
    } else if method != &Method::Get {
        return Err(ApiFailure::bad_request("Metode tidak tersedia"));
    }
    let rows = db
        .prepare(
            "SELECT id,note,items,step,last_step,created,creator=?3 AS mine,cart,COALESCE(claimed_by=?4,0) AS taken FROM outlet_board
         WHERE merchant_id=?1 AND outlet_id=?2 AND closed=0 AND (claimed_by IS NULL OR claimed_by=?4) ORDER BY created,id LIMIT 100",
        )
        .bind(&[m, o, d1_str(&c.user_id),d1_str(&c.device_id)])?
        .all()
        .await?
        .results::<serde_json::Value>()?;
    Ok(json_response(200, &rows)?)
}
