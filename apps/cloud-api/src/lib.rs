//! KarsaOS Cloud Edge Worker (`workers-rs 0.9.0`).
//! Serves `/api/v1/*` with strict tenant isolation, RBAC, D1 atomic ledger commits,
//! Durable Object WebSocket Hibernation fan-out, and delegates SPA routes to Workers Static Assets.

mod coordinator;
mod crypto;
mod db;

pub use coordinator::OutletCoordinator;

use chrono::Utc;
use db::ApiFailure;
use karsa_security::{enforce_permission, outlet_coordinator_key, verify_session_token, SessionClaims};
use karsa_shared_types::{
    new_uuid_v7, now_utc_rfc3339, ApiErrorBody, CreateProductRequest, CreateStaffDeviceRequest,
    LoginRequest, Permission, PushCashSaleCommand, RefundSaleRequest, RegisterMerchantRequest,
    StockAdjustmentRequest, SyncEventEnvelope,
};
use worker::*;

fn json_response<T: serde::Serialize>(status: u16, value: &T) -> Result<Response> {
    let mut resp = Response::from_json(value)?.with_status(status);
    let headers = resp.headers_mut();
    let _ = headers.set("Cache-Control", "no-store, private");
    let _ = headers.set("X-Content-Type-Options", "nosniff");
    let _ = headers.set("Access-Control-Allow-Origin", "*");
    let _ = headers.set(
        "Access-Control-Allow-Headers",
        "Authorization, Content-Type",
    );
    let _ = headers.set(
        "Access-Control-Allow-Methods",
        "GET, POST, PUT, PATCH, DELETE, OPTIONS",
    );
    Ok(resp)
}

fn failure_response(err: ApiFailure) -> Result<Response> {
    json_response(
        err.status,
        &ApiErrorBody {
            code: err.code.into(),
            message: err.message,
            details: None,
        },
    )
}

fn token_secret(env: &Env) -> std::result::Result<Vec<u8>, ApiFailure> {
    if let Ok(sec) = env.secret("AUTH_TOKEN_SECRET") {
        let val = sec.to_string();
        if val.len() >= 16 {
            return Ok(val.into_bytes());
        }
    }
    if let Ok(var) = env.var("AUTH_TOKEN_SECRET") {
        let val = var.to_string();
        if val.len() >= 16 {
            return Ok(val.into_bytes());
        }
    }
    // Only allow fallback in explicit local development environment
    let app_env = env
        .var("APP_ENV")
        .map(|v| v.to_string())
        .unwrap_or_default();
    if app_env == "development" {
        return Ok(b"karsa-os-local-dev-only-secret-do-not-use-prod".to_vec());
    }
    Err(ApiFailure::internal(
        "AUTH_TOKEN_SECRET is not configured in environment secrets",
    ))
}

async fn authenticate(
    req: &Request,
    env: &Env,
    db: &D1Database,
    allow_query_token: bool,
) -> std::result::Result<SessionClaims, ApiFailure> {
    let raw_token = if let Ok(Some(auth_hdr)) = req.headers().get("Authorization") {
        auth_hdr
            .strip_prefix("Bearer ")
            .map(|s| s.trim().to_string())
    } else {
        None
    }
    .or_else(|| {
        if !allow_query_token {
            return None;
        }
        req.url().ok().and_then(|u| {
            u.query_pairs()
                .find(|(k, _)| k == "token")
                .map(|(_, v)| v.into_owned())
        })
    })
    .ok_or_else(|| ApiFailure::unauthorized("Missing authentication token"))?;

    let secret = token_secret(env)?;
    let claims = verify_session_token(&raw_token, &secret, Utc::now().timestamp())
        .map_err(|e| ApiFailure::unauthorized(e.to_string()))?;

    db::verify_active_session(db, &claims).await?;
    Ok(claims)
}

/// Best-effort post-commit broadcast through SQLite-backed `OutletCoordinator` DO.
/// Because the event is already durably committed in D1 `event_outbox`, a broadcast failure
/// never causes data loss — connected clients recover automatically via `/api/v1/sync/pull`.
async fn broadcast_outlet_event(env: &Env, event: &SyncEventEnvelope) {
    let Ok(ns) = env.durable_object("OUTLET_COORDINATOR") else {
        return;
    };
    let room = outlet_coordinator_key(&event.merchant_id, &event.outlet_id);
    let Ok(id) = ns.id_from_name(&room) else {
        return;
    };
    let Ok(stub) = id.get_stub() else {
        return;
    };
    let Ok(body) = serde_json::to_string(event) else {
        return;
    };
    let mut init = RequestInit::new();
    init.with_method(Method::Post);
    init.with_body(Some(body.into()));
    if let Ok(req) = Request::new_with_init("https://outlet-coordinator/broadcast", &init) {
        let _ = stub.fetch_with_request(req).await;
    }
}

#[event(fetch)]
async fn fetch(mut req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let url = req.url()?;
    let path = url.path().to_string();
    let method = req.method();

    // Serve SPA / static assets directly for non-API paths
    if !path.starts_with("/api/") {
        if let Ok(assets) = env.assets("ASSETS") {
            return assets.fetch_request(req).await;
        }
        return Response::error("Static assets binding unavailable", 404);
    }

    if method == Method::Options {
        return json_response(200, &serde_json::json!({"ok": true}));
    }

    let request_id = new_uuid_v7();
    let start_ms = Date::now().as_millis();

    let result = handle_api_request(&mut req, &env, &path, &method).await;
    let resp = match result {
        Ok(r) => r,
        Err(api_err) => failure_response(api_err)?,
    };

    let elapsed_ms = Date::now().as_millis().saturating_sub(start_ms);
    console_log!(
        "{}",
        serde_json::json!({
            "service": "karsa-cloud-api",
            "request_id": request_id,
            "method": method.to_string(),
            "path": path,
            "status": resp.status_code(),
            "duration_ms": elapsed_ms
        })
    );
    Ok(resp)
}

async fn handle_api_request(
    req: &mut Request,
    env: &Env,
    path: &str,
    method: &Method,
) -> std::result::Result<Response, ApiFailure> {
    let db = env
        .d1("DB")
        .map_err(|e| ApiFailure::internal(format!("D1 binding error: {e}")))?;

    // Public endpoints
    if method == &Method::Get && path == "/api/v1/health" {
        let version = env
            .var("APP_VERSION")
            .map(|v| v.to_string())
            .unwrap_or_else(|_| "0.1.0".into());
        // Probe D1 reachability
        let _ = db
            .prepare("SELECT 1 AS ok")
            .first::<serde_json::Value>(None)
            .await
            .map_err(ApiFailure::from)?;
        return json_response(
            200,
            &serde_json::json!({
                "status": "ok",
                "service": "karsa-os",
                "version": version,
                "server_time": now_utc_rfc3339(),
                "d1_connected": true
            }),
        )
        .map_err(ApiFailure::from);
    }

    if method == &Method::Post && path == "/api/v1/auth/register" {
        let body: RegisterMerchantRequest = req
            .json()
            .await
            .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
        let secret = token_secret(env)?;
        let auth = db::register_merchant(&db, body, &secret).await?;
        return json_response(201, &auth).map_err(ApiFailure::from);
    }

    if method == &Method::Post && path == "/api/v1/auth/login" {
        let body: LoginRequest = req
            .json()
            .await
            .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
        let secret = token_secret(env)?;
        let auth = db::login_user(&db, body, &secret).await?;
        return json_response(200, &auth).map_err(ApiFailure::from);
    }

    // Authenticated WebSocket upgrade -> OutletCoordinator Durable Object (Hibernation)
    if method == &Method::Get && path == "/api/v1/realtime/ws" {
        let claims = authenticate(req, env, &db, true).await?;

        // Reject cross-tenant explicit outlet parameter tampering if caller supplied one
        if let Ok(url) = req.url() {
            for (k, v) in url.query_pairs() {
                if k == "merchant_id" && v != claims.merchant_id {
                    return Err(ApiFailure::forbidden("Cross-tenant WebSocket subscription denied"));
                }
                if k == "outlet_id" && v != claims.outlet_id {
                    return Err(ApiFailure::forbidden("Cross-outlet WebSocket subscription denied"));
                }
            }
        }

        let ns = env
            .durable_object("OUTLET_COORDINATOR")
            .map_err(|e| ApiFailure::internal(format!("DO binding error: {e}")))?;
        let room_key = outlet_coordinator_key(&claims.merchant_id, &claims.outlet_id);
        let id = ns
            .id_from_name(&room_key)
            .map_err(|e| ApiFailure::internal(format!("DO id error: {e}")))?;
        let stub = id
            .get_stub()
            .map_err(|e| ApiFailure::internal(format!("DO stub error: {e}")))?;

        let headers = Headers::new();
        let _ = headers.set("Upgrade", "websocket");
        let mut init = RequestInit::new();
        init.with_method(Method::Get).with_headers(headers);
        let connect_url = format!(
            "https://outlet-coordinator/connect?merchant_id={}&outlet_id={}&device_id={}",
            claims.merchant_id, claims.outlet_id, claims.device_id
        );
        let do_req = Request::new_with_init(&connect_url, &init).map_err(ApiFailure::from)?;
        return stub.fetch_with_request(do_req).await.map_err(ApiFailure::from);
    }

    // All remaining endpoints require Authorization: Bearer <token>
    let claims = authenticate(req, env, &db, false).await?;

    match (method, path) {
        (&Method::Get, "/api/v1/auth/me") => json_response(
            200,
            &serde_json::json!({
                "merchant_id": claims.merchant_id,
                "outlet_id": claims.outlet_id,
                "user_id": claims.user_id,
                "device_id": claims.device_id,
                "role": claims.role,
                "server_time": now_utc_rfc3339()
            }),
        )
        .map_err(ApiFailure::from),

        (&Method::Post, "/api/v1/auth/devices/pair") => {
            enforce_permission(&claims, Permission::DeviceManage)
                .map_err(|e| ApiFailure::forbidden(e.to_string()))?;
            let body: CreateStaffDeviceRequest = req
                .json()
                .await
                .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
            let secret = token_secret(env)?;
            let auth = db::create_staff_device(&db, &claims, body, &secret).await?;
            json_response(201, &auth).map_err(ApiFailure::from)
        }

        (&Method::Get, "/api/v1/catalog/products") => {
            enforce_permission(&claims, Permission::CatalogRead)
                .map_err(|e| ApiFailure::forbidden(e.to_string()))?;
            let catalog = db::list_catalog(&db, &claims).await?;
            json_response(200, &catalog).map_err(ApiFailure::from)
        }

        (&Method::Post, "/api/v1/catalog/products") => {
            enforce_permission(&claims, Permission::CatalogWrite)
                .map_err(|e| ApiFailure::forbidden(e.to_string()))?;
            let body: CreateProductRequest = req
                .json()
                .await
                .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
            let (product, maybe_event, deduplicated) =
                db::create_product(&db, &claims, body).await?;
            if let Some(ev) = &maybe_event {
                broadcast_outlet_event(env, ev).await;
            }
            let status = if deduplicated { 200 } else { 201 };
            json_response(
                status,
                &serde_json::json!({
                    "deduplicated": deduplicated,
                    "product": product,
                    "outlet_seq": maybe_event.as_ref().map(|e| e.outlet_seq)
                }),
            )
            .map_err(ApiFailure::from)
        }

        (&Method::Post, "/api/v1/inventory/adjust") => {
            enforce_permission(&claims, Permission::InventoryAdjust)
                .map_err(|e| ApiFailure::forbidden(e.to_string()))?;
            let body: StockAdjustmentRequest = req
                .json()
                .await
                .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
            let (snap, maybe_event, deduplicated) = db::adjust_stock(&db, &claims, body).await?;
            if let Some(ev) = &maybe_event {
                broadcast_outlet_event(env, ev).await;
            }
            json_response(
                200,
                &serde_json::json!({
                    "deduplicated": deduplicated,
                    "stock": snap,
                    "outlet_seq": maybe_event.as_ref().map(|e| e.outlet_seq)
                }),
            )
            .map_err(ApiFailure::from)
        }

        (&Method::Get, "/api/v1/inventory/ledger") => {
            enforce_permission(&claims, Permission::InventoryRead)
                .map_err(|e| ApiFailure::forbidden(e.to_string()))?;
            let movements = db::list_inventory_ledger(&db, &claims).await?;
            json_response(200, &serde_json::json!({ "movements": movements }))
                .map_err(ApiFailure::from)
        }

        (&Method::Post, "/api/v1/sync/push") => {
            enforce_permission(&claims, Permission::SalesCreate)
                .map_err(|e| ApiFailure::forbidden(e.to_string()))?;
            let body: PushCashSaleCommand = req
                .json()
                .await
                .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
            let (resp, maybe_event) = db::push_cash_sale(&db, &claims, body).await?;
            if let Some(ev) = &maybe_event {
                broadcast_outlet_event(env, ev).await;
            }
            let status = if resp.deduplicated { 200 } else { 201 };
            json_response(status, &resp).map_err(ApiFailure::from)
        }

        (&Method::Get, "/api/v1/sync/pull") => {
            enforce_permission(&claims, Permission::SalesRead)
                .map_err(|e| ApiFailure::forbidden(e.to_string()))?;
            let url = req.url().map_err(ApiFailure::from)?;
            let mut after_seq = 0_i64;
            let mut limit = 100_i64;
            for (k, v) in url.query_pairs() {
                if k == "after_seq" {
                    after_seq = v.parse().unwrap_or(0);
                } else if k == "limit" {
                    limit = v.parse().unwrap_or(100);
                }
            }
            let feed = db::pull_sync_events(&db, &claims, after_seq, limit).await?;
            json_response(200, &feed).map_err(ApiFailure::from)
        }

        (&Method::Get, "/api/v1/sales") => {
            enforce_permission(&claims, Permission::SalesRead)
                .map_err(|e| ApiFailure::forbidden(e.to_string()))?;
            let sales = db::list_sales(&db, &claims).await?;
            json_response(200, &serde_json::json!({ "sales": sales })).map_err(ApiFailure::from)
        }

        (&Method::Get, "/api/v1/reports/summary") => {
            enforce_permission(&claims, Permission::ReportsRead)
                .map_err(|e| ApiFailure::forbidden(e.to_string()))?;
            let summary = db::get_financial_report_summary(&db, &claims).await?;
            json_response(200, &summary).map_err(ApiFailure::from)
        }

        (&Method::Get, "/api/v1/finance/journals") => {
            enforce_permission(&claims, Permission::FinanceRead)
                .map_err(|e| ApiFailure::forbidden(e.to_string()))?;
            let journals = db::list_journals(&db, &claims).await?;
            json_response(200, &serde_json::json!({ "journals": journals }))
                .map_err(ApiFailure::from)
        }

        (&Method::Post, p) if p.starts_with("/api/v1/sales/") && p.ends_with("/refund") => {
            enforce_permission(&claims, Permission::SalesRefund)
                .map_err(|e| ApiFailure::forbidden(e.to_string()))?;
            let sale_id = p
                .trim_start_matches("/api/v1/sales/")
                .trim_end_matches("/refund");
            if sale_id.is_empty() || sale_id.contains('/') {
                return Err(ApiFailure::bad_request("Invalid sale ID"));
            }
            let body: RefundSaleRequest = req
                .json()
                .await
                .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
            let (resp, maybe_event) = db::refund_sale(&db, &claims, sale_id, body).await?;
            if let Some(ev) = &maybe_event {
                broadcast_outlet_event(env, ev).await;
            }
            json_response(200, &resp).map_err(ApiFailure::from)
        }

        _ => Err(ApiFailure::not_found(format!(
            "Endpoint not found: {} {}",
            method, path
        ))),
    }
}
