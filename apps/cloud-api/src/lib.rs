//! New System POS Cloud Edge Worker (`workers-rs 0.9.0`).
//! Serves:
//! - Public Rust SSR SEO Website (`/`, `/features`, `/solutions/*`, `/blog/*`, `/learn/*`, `/tools/*`, `/sitemap.xml`, `/robots.txt`, `/rss.xml`)
//! - Business OS Leptos CSR WASM App (`/app`) via Workers Static Assets
//! - Content Studio (`/studio`) & Platform Control Center (`/admin`)
//! - Remote Personal Merchant MCP Server (`/mcp` + OAuth 2.1 PKCE `/.well-known/*`)
//! - Authoritative Multi-Tenant REST API (`/api/v1/*`) + Durable Object WebSocket Hibernation

mod blog_mcp;
mod content_media;
mod cashier_shifts;
mod consoles;
mod coordinator;
mod crm;
mod crypto;
mod db;
mod ecosystem_api;
mod expenses;
mod growth;
mod growth_score;
mod integrations;
mod journey_metrics;
mod mcp_api;
mod operations;
mod order_board;
mod partnership;
mod password_reset;
mod payables;
mod platform_api;
mod platform_auth;
mod purchases;
mod qa_webhooks;
mod rotating_keys;
mod sharding;
mod stocktake;
mod suppliers;
mod threads_autopost;
mod vision;
mod webhooks;

pub use coordinator::OutletCoordinator;

use chrono::Utc;
use db::ApiFailure;
use newsystem_pos_mcp_tools::JsonRpcRequest;
use newsystem_pos_security::{
    enforce_permission, outlet_coordinator_key, verify_session_token, SessionClaims,
};
use newsystem_pos_shared_types::{
    new_uuid_v7, now_utc_rfc3339, ApiErrorBody, CreateProductRequest, CreateStaffDeviceRequest,
    ForgotPasswordRequest, LoginRequest, Permission, PushCashSaleCommand, RefundSaleRequest,
    RegisterMerchantRequest, ResetPasswordRequest, StockAdjustmentRequest, SyncEventEnvelope,
};
use serde::Deserialize;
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

fn console_response(html: String) -> Result<Response> {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    let nonce = URL_SAFE_NO_PAD.encode(
        newsystem_pos_security::random_bytes::<18>()
            .map_err(|err| Error::RustError(err.to_string()))?,
    );
    let mut response = Response::from_html(
        html.replace("<style>", &format!("<style nonce=\"{nonce}\">"))
            .replace("<script>", &format!("<script nonce=\"{nonce}\">")),
    )?;
    let headers = response.headers_mut();
    headers.set("Cache-Control", "private, no-store")?;
    headers.set("X-Content-Type-Options", "nosniff")?;
    headers.set("Referrer-Policy", "no-referrer")?;
    headers.set("X-Robots-Tag", "noindex, nofollow")?;
    headers.set("Content-Security-Policy", &format!(
        "default-src 'none'; script-src 'nonce-{nonce}'; style-src 'self' 'nonce-{nonce}'; img-src 'self'; frame-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'"
    ))?;
    Ok(response)
}

pub(crate) fn token_secret(env: &Env) -> std::result::Result<Vec<u8>, ApiFailure> {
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
    let app_env = env
        .var("APP_ENV")
        .map(|v| v.to_string())
        .unwrap_or_default();
    if app_env == "development" {
        return Ok(b"newsystem-pos-local-dev-only-secret-do-not-use-prod".to_vec());
    }
    Err(ApiFailure::internal(
        "AUTH_TOKEN_SECRET is not configured in environment secrets",
    ))
}

async fn authenticate_merchant(
    req: &Request,
    env: &Env,
    allow_query_token: bool,
) -> std::result::Result<(SessionClaims, D1Database), ApiFailure> {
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

    let shard_name = claims.shard.as_deref().unwrap_or(sharding::PRIMARY_SHARD);
    let shard_db = sharding::open_shard(env, shard_name)?;
    db::verify_active_session(&shard_db, &claims).await?;
    Ok((claims, shard_db))
}

async fn broadcast_outlet_event(env: &Env, event: &SyncEventEnvelope) {
    let delivery = async {
        let ns = env.durable_object("OUTLET_COORDINATOR")?;
        let room = outlet_coordinator_key(&event.merchant_id, &event.outlet_id);
        let stub = ns.id_from_name(&room)?.get_stub()?;
        let body =
            serde_json::to_string(event).map_err(|error| Error::RustError(error.to_string()))?;
        let mut init = RequestInit::new();
        init.with_method(Method::Post).with_body(Some(body.into()));
        let request = Request::new_with_init("https://outlet-coordinator/broadcast", &init)?;
        let response = stub.fetch_with_request(request).await?;
        if response.status_code() != 200 {
            return Err(Error::RustError(
                "Realtime coordinator rejected committed event".into(),
            ));
        }
        Ok::<(), Error>(())
    }
    .await;
    if delivery.is_err() {
        console_error!(
            "{}",
            serde_json::json!({
                "event": "outlet_broadcast_failed",
                "sync_event_id": event.event_id,
                "outlet_seq": event.outlet_seq,
            })
        );
    }
}

fn origin_from_url(url: &Url) -> String {
    let scheme = url.scheme();
    let host = url.host_str().unwrap_or("localhost");
    match url.port() {
        Some(port) => format!("{scheme}://{host}:{port}"),
        None => format!("{scheme}://{host}"),
    }
}

#[event(scheduled)]
async fn scheduled(event: ScheduledEvent, env: Env, _ctx: ScheduleContext) {
    if event.cron() == "*/5 * * * *" {
        if let Ok(db) = env.d1(sharding::PRIMARY_SHARD) {
            if ecosystem_api::publish_due_blogs(&db).await.is_err() {
                console_error!("Blog publication failed");
            }
        }
        // Threads autopost dispatcher + long-lived token refresh check.
        threads_autopost::cron_tick(&env).await;
        return;
    }
    if let Ok(primary_db) = env.d1(sharding::PRIMARY_SHARD) {
        if let Err(error) = ecosystem_api::publish_due_homepage(&primary_db).await {
            console_error!("homepage publication cycle failed: {}", error.code);
        }
    }
    for (shard_name, shard_db) in sharding::all_shard_dbs(&env) {
        if let Err(error) = webhooks::tick(&shard_db, &env).await {
            console_error!(
                "webhook delivery cycle failed on shard {}: {}",
                shard_name,
                error.code
            );
        }
    }
    let summaries = sharding::prune_all_shards(&env).await;
    console_log!(
        "{}",
        serde_json::json!({
            "event": "scheduled_ttl_prune_completed",
            "shards": summaries
        })
    );
}

fn private_qa_response(response: Response) -> Result<Response> {
    let headers = response.headers().clone();
    headers.set("Cache-Control", "private, no-store")?;
    headers.set("X-Robots-Tag", "noindex, nofollow")?;
    Ok(response.with_headers(headers))
}

fn qa_origin_matches(req: &Request, env: &Env) -> Result<bool> {
    let url = req.url()?;
    let Ok(host) = env.var("QA_HOST") else {
        return Ok(false);
    };
    Ok(url.scheme() == "https" && url.host_str() == Some(host.to_string().as_str()))
}

fn qa_request_authorized(req: &Request, env: &Env) -> Result<bool> {
    use sha2::{Digest, Sha256};

    if !qa_origin_matches(req, env)? {
        return Ok(false);
    }
    let Ok(secret) = env.secret("QA_ACCESS_SECRET") else {
        return Ok(false);
    };
    let secret = secret.to_string();
    if secret.len() < 32 {
        return Ok(false);
    }
    let expected = Sha256::digest(secret.as_bytes());
    let matches =
        |value: &str| newsystem_pos_security::constant_time_eq(&Sha256::digest(value), &expected);
    if let Some(token) = req.headers().get("X-NewSystem-QA-Token")? {
        return Ok(matches(&token));
    }
    if req.path().starts_with("/__qa/") {
        return Ok(false);
    }
    Ok(req.headers().get("Cookie")?.is_some_and(|cookies| {
        cookies.split(';').any(|cookie| {
            cookie
                .trim()
                .strip_prefix("__Host-pos-qa=")
                .is_some_and(matches)
        })
    }))
}

#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let app_env = env.var("APP_ENV").map(|value| value.to_string());
    if !matches!(app_env.as_deref(), Ok("staging" | "sandbox")) {
        return dispatch(req, env).await;
    }
    let sandbox_receiver = matches!(app_env.as_deref(), Ok("sandbox"))
        && req.path().starts_with(qa_webhooks::RECEIVER_PREFIX)
        && qa_origin_matches(&req, &env)?;
    if sandbox_receiver && req.method() == Method::Post {
        return private_qa_response(qa_webhooks::receiver(req, &env).await?);
    }
    if !qa_request_authorized(&req, &env)? {
        return private_qa_response(Response::error("Not found", 404)?);
    }
    if sandbox_receiver {
        return private_qa_response(qa_webhooks::receiver(req, &env).await?);
    }
    if matches!(app_env.as_deref(), Ok("staging"))
        && req.method() == Method::Post
        && req.path() == "/__qa/webhooks/tick"
    {
        return private_qa_response(qa_webhooks::tick(&env).await?);
    }
    if req.method() == Method::Get && req.path() == "/robots.txt" {
        let mut response = Response::ok("User-agent: *\nDisallow: /\n")?;
        response
            .headers_mut()
            .set("Content-Type", "text/plain; charset=utf-8")?;
        return private_qa_response(response);
    }
    let response = dispatch(req, env).await?;
    if response.status_code() == 101 {
        return Ok(response);
    }
    private_qa_response(response)
}

async fn dispatch(mut req: Request, env: Env) -> Result<Response> {
    let url = req.url()?;
    let path = url.path().to_string();
    let origin = origin_from_url(&url);
    let method = req.method();
    let admin_host = url.host_str() == Some(consoles::ADMIN_HOST);
    // Route admin probes through the same HTML handlers. The runtime strips HEAD bodies.
    let method = if method == Method::Head
        && (matches!(path.as_str(), "/admin" | "/admin/cinematic-preview")
            || (admin_host && path == "/"))
    {
        Method::Get
    } else {
        method
    };
    if admin_host {
        if method == Method::Get && path == "/robots.txt" {
            return Response::ok("User-agent: *\nDisallow: /\n");
        }
        if method == Method::Options || !consoles::is_admin_host_path(&path, &method) {
            return Response::error("Rute tidak ditemukan", 404);
        }
    }

    if blog_mcp::handles(&path) {
        return match blog_mcp::handle(&mut req, &env, &path, &origin).await {
            Ok(response) => Ok(response),
            Err(error) => json_response(
                error.status,
                &serde_json::json!({
                    "code": error.code,
                    "message": if error.status >= 500 { "Layanan editorial belum siap".to_owned() } else { error.message }
                }),
            ),
        };
    }

    if content_media::handles(&path) {
        return match content_media::handle(&mut req, &env, &path, &origin).await {
            Ok(response) => Ok(response),
            Err(error) => json_response(
                error.status,
                &serde_json::json!({
                    "code": error.code,
                    "message": if error.status >= 500 { "Layanan media belum siap".to_owned() } else { error.message }
                }),
            ),
        };
    }

    if threads_autopost::handles(&path) {
        return match threads_autopost::handle(&mut req, &env, &path, &origin).await {
            Ok(response) => Ok(response),
            Err(error) => json_response(
                error.status,
                &serde_json::json!({
                    "code": error.code,
                    "message": if error.status >= 500 { "Layanan Threads belum siap".to_owned() } else { error.message }
                }),
            ),
        };
    }

    // 1. Static asset bypass for WASM/CSS/SW/Manifest
    if path.starts_with("/pkg/")
        || path.starts_with("/site/")
        || path == "/styles.css"
        || path == "/sw.js"
        || path == "/manifest.webmanifest"
        || path == "/index.html"
    {
        if let Ok(assets) = env.assets("ASSETS") {
            return assets.fetch_request(req).await;
        }
    }

    // 2. Authenticated Business OS Leptos CSR WASM App mounted at /app (and /app/*)
    if path == "/app" || path.starts_with("/app/") {
        if let Ok(assets) = env.assets("ASSETS") {
            let spa_url = format!("{origin}/index.html");
            let spa_req = Request::new(&spa_url, Method::Get)?;
            return assets.fetch_request(spa_req).await;
        }
        return Response::error("Business OS static assets unavailable", 500);
    }

    // 3. One staff portal with the same platform session across modules.
    let separate_admin = env
        .var("APP_ENV")
        .is_ok_and(|value| value.to_string() == "production")
        && env
            .var("PLATFORM_ADMIN_DOMAIN_ENABLED")
            .is_ok_and(|value| value.to_string() == "true");
    if method == Method::Get
        && matches!(
            path.as_str(),
            "/admin/cinematic-preview" | "/studio/cinematic-preview"
        )
    {
        if separate_admin && !admin_host {
            return consoles::redirect_to_portal(true, "/admin/cinematic-preview");
        }
        let mut response = Response::from_html(include_str!("console/cinematic-preview.html"))?;
        response
            .headers_mut()
            .set("Cache-Control", "private, no-store")?;
        response
            .headers_mut()
            .set("X-Content-Type-Options", "nosniff")?;
        response
            .headers_mut()
            .set("X-Robots-Tag", "noindex, nofollow")?;
        response.headers_mut().set("Content-Security-Policy",
            "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; frame-ancestors 'self'; form-action 'none'; base-uri 'none'")?;
        return Ok(response);
    }
    if method == Method::Get {
        if let Some(section) = consoles::legacy_portal_section(&path) {
            return consoles::redirect_to_portal(separate_admin && !admin_host, section);
        }
        if path == "/admin" || (admin_host && path == "/") {
            if separate_admin && !admin_host {
                return consoles::redirect_to_portal(true, "/admin");
            }
            return console_response(consoles::render_platform_console());
        }
    }

    if method == Method::Get && path == "/integrations/authorize" {
        return console_response(include_str!("console/integration-consent.html").replace(
            "/* INTEGRATION_CONSENT */",
            include_str!("console/integration-consent.js"),
        ));
    }

    // 4. OAuth 2.1 Discovery for Remote Personal Merchant MCP Server
    if method == Method::Get && path == "/.well-known/oauth-protected-resource" {
        return json_response(200, &mcp_api::oauth_protected_resource_metadata(&origin));
    }
    if method == Method::Get && path == "/.well-known/oauth-authorization-server" {
        return json_response(200, &mcp_api::oauth_authorization_server_metadata(&origin));
    }

    // 5. Remote Personal Merchant MCP Endpoint (`POST /mcp`, Streamable HTTP JSON-RPC 2.0)
    if path == "/mcp" {
        if method == Method::Options {
            return json_response(200, &serde_json::json!({"ok": true}));
        }
        if method != Method::Post {
            return failure_response(ApiFailure::bad_request(
                "MCP Streamable HTTP endpoint accepts POST JSON-RPC 2.0",
            ));
        }
        let auth_hdr = req.headers().get("Authorization").ok().flatten();
        let Some(raw_token) = auth_hdr
            .as_deref()
            .and_then(|h| h.strip_prefix("Bearer "))
            .map(str::trim)
        else {
            let mut resp = failure_response(ApiFailure::unauthorized("Missing MCP Bearer token"))?;
            let _ = resp.headers_mut().set(
                "WWW-Authenticate",
                &format!(
                    r#"Bearer resource_metadata="{origin}/.well-known/oauth-protected-resource""#
                ),
            );
            return Ok(resp);
        };

        let body_text = match req.text().await {
            Ok(text) => text,
            Err(e) => {
                return json_response(
                    400,
                    &newsystem_pos_mcp_tools::JsonRpcResponse::err(
                        serde_json::Value::Null,
                        -32700,
                        format!("Parse error: {e}"),
                    ),
                );
            }
        };
        if let Err(e) = serde_json::from_str::<JsonRpcRequest>(&body_text) {
            return json_response(
                400,
                &newsystem_pos_mcp_tools::JsonRpcResponse::err(
                    serde_json::Value::Null,
                    -32700,
                    format!("Parse error: {e}"),
                ),
            );
        }
        let mut last_err = ApiFailure::unauthorized("Invalid MCP Bearer token");
        for (_shard_name, shard_db) in sharding::all_shard_dbs(&env) {
            let rpc: JsonRpcRequest = serde_json::from_str(&body_text).unwrap();
            match mcp_api::handle_mcp_jsonrpc(&shard_db, raw_token, rpc).await {
                Ok(rpc_resp) => return json_response(200, &rpc_resp),
                Err(err) if err.status == 401 => {
                    last_err = err;
                }
                Err(err) => return failure_response(err),
            }
        }
        return failure_response(last_err);
    }

    // 6. Pure-Rust SSR Public Marketing Website, Blog, News, Academy, Calculators, Sitemap, Robots, RSS
    if !path.starts_with("/api/") {
        let db = env.d1("DB")?;
        return ecosystem_api::serve_public_website(&db, &origin, &path, &req, &env).await;
    }

    if method == Method::Options {
        return json_response(200, &serde_json::json!({"ok": true}));
    }

    let request_id = new_uuid_v7();
    let start_ms = Date::now().as_millis();

    let result = handle_api_request(&mut req, &env, &origin, &path, &method, &request_id).await;
    let mut resp = match result {
        Ok(r) => r,
        Err(api_err) => {
            let retry_after = if api_err.status == 429 {
                let period = if api_err.code == "DAILY_QUOTA" {
                    86_400
                } else if api_err.code == "EDGE_RATE_LIMITED" {
                    60
                } else if path.starts_with("/api/v1/platform/") {
                    300
                } else {
                    60
                };
                Some(period - Utc::now().timestamp().rem_euclid(period))
            } else if api_err.code == "OUTLET_SYNC_BUSY" {
                Some(1)
            } else {
                None
            };
            let mut response = failure_response(api_err)?;
            if let Some(seconds) = retry_after {
                response
                    .headers_mut()
                    .set("Retry-After", &seconds.to_string())?;
            }
            response
        }
    };

    if admin_host {
        for name in [
            "Access-Control-Allow-Origin",
            "Access-Control-Allow-Headers",
            "Access-Control-Allow-Methods",
        ] {
            resp.headers_mut().delete(name)?;
        }
    }
    if resp.status_code() != 101 {
        resp.headers_mut().set("X-Request-ID", &request_id)?;
        resp.headers_mut()
            .set("Access-Control-Expose-Headers", "X-Request-ID, Retry-After")?;
    }
    let elapsed_ms = Date::now().as_millis().saturating_sub(start_ms);
    console_log!(
        "{}",
        serde_json::json!({
            "service": "new-system-pos-api",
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
    origin: &str,
    path: &str,
    method: &Method,
    request_id: &str,
) -> std::result::Result<Response, ApiFailure> {
    let db = env
        .d1("DB")
        .map_err(|e| ApiFailure::internal(format!("D1 binding error: {e}")))?;

    if path == "/api/v1/public/booking" {
        platform_auth::limit_auth_source(env, req).await?;
        return operations::public(req, &db, method).await;
    }
    // ---- Public Unauthenticated APIs ----
    if method == &Method::Get && path == "/api/v1/health" {
        let version = env
            .var("APP_VERSION")
            .map(|v| v.to_string())
            .unwrap_or_else(|_| "0.12.0".into());
        let environment = env
            .var("APP_ENV")
            .map(|v| v.to_string())
            .unwrap_or_else(|_| "unconfigured".into());
        let worker_version = env
            .get_binding::<WorkerVersionMetadata>("CF_VERSION_METADATA")
            .ok()
            .map(|metadata| metadata.id());
        let _ = db
            .prepare("SELECT 1 AS ok")
            .first::<serde_json::Value>(None)
            .await
            .map_err(ApiFailure::from)?;
        let has_migration_history = db
            .prepare(
                "SELECT 1 AS ok FROM sqlite_master WHERE type = 'table' AND name = 'd1_migrations'",
            )
            .first::<i64>(Some("ok"))
            .await
            .map_err(ApiFailure::from)?
            .is_some();
        let schema_migration = if has_migration_history {
            db.prepare("SELECT name FROM d1_migrations ORDER BY id DESC LIMIT 1")
                .first::<String>(Some("name"))
                .await
                .map_err(ApiFailure::from)?
        } else {
            None
        };
        return json_response(
            200,
            &serde_json::json!({
                "status": "ok",
                "service": "new-system-pos",
                "version": version,
                "environment": environment,
                "git_commit": option_env!("NEWSYSTEM_POS_BUILD_COMMIT"),
                "worker_version": worker_version,
                "schema_migration": schema_migration,
                "active_shards": sharding::configured_shards(env),
                "shard_max_tenants": sharding::max_tenants_per_shard(env),
                "server_time": now_utc_rfc3339(),
                "d1_connected": true
            }),
        )
        .map_err(ApiFailure::from);
    }

    if method == &Method::Post && path == "/api/v1/public/journey-events" {
        return journey_metrics::record(&db, env, req, origin).await;
    }

    if method == &Method::Get && path == "/api/v1/public/growth/score-method" {
        return Ok(json_response(
            200,
            &growth_score::rules::public_method(&db).await?,
        )?);
    }

    if method == &Method::Get && path == "/api/v1/openapi.json" {
        return json_response(200, &ecosystem_api::openapi_spec()?).map_err(ApiFailure::from);
    }

    if method == &Method::Get && path == "/api/v1/public/catalog-drive/config" {
        let config_value = |name| {
            env.var(name)
                .ok()
                .map(|value| value.to_string())
                .filter(|value| !value.trim().is_empty())
        };
        let (Some(client_id), Some(api_key), Some(project_number)) = (
            config_value("DRIVE_PICKER_CLIENT_ID"),
            config_value("DRIVE_PICKER_BROWSER_KEY"),
            config_value("DRIVE_PICKER_PROJECT_NUMBER"),
        ) else {
            return Err(ApiFailure::not_found(
                "Impor langsung Google Drive belum disiapkan",
            ));
        };
        return json_response(
            200,
            &serde_json::json!({
                "client_id": client_id,
                "api_key": api_key,
                "project_number": project_number,
            }),
        )
        .map_err(ApiFailure::from);
    }

    if method == &Method::Post && path.starts_with("/api/v1/public/tools/") {
        let tool = path.trim_start_matches("/api/v1/public/tools/");
        let body: serde_json::Value = req
            .json()
            .await
            .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
        let out = ecosystem_api::run_public_calculator(tool, body)?;
        return json_response(200, &out).map_err(ApiFailure::from);
    }

    if method == &Method::Get && path.starts_with("/api/v1/public/templates/") {
        let slug = path.trim_start_matches("/api/v1/public/templates/");
        let (filename, csv) = ecosystem_api::get_public_csv_template(slug)
            .ok_or_else(|| ApiFailure::not_found("Template tidak ditemukan"))?;
        let headers = Headers::new();
        let _ = headers.set("Content-Type", "text/csv; charset=utf-8");
        let _ = headers.set(
            "Content-Disposition",
            &format!("attachment; filename=\"{filename}\""),
        );
        return Response::ok(csv)
            .map(|r| r.with_headers(headers))
            .map_err(ApiFailure::from);
    }

    // ---- OAuth 2.1 PKCE Token Exchange (Public endpoint secured by PKCE code_verifier) ----
    if method == &Method::Post && path == "/api/v1/mcp/oauth/token" {
        let body_text = req
            .text()
            .await
            .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
        let _: mcp_api::ExchangeTokenRequest = serde_json::from_str(&body_text)
            .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
        let mut last_err = ApiFailure::bad_request("Invalid authorization code");
        for (_shard_name, shard_db) in sharding::all_shard_dbs(env) {
            let body: mcp_api::ExchangeTokenRequest = serde_json::from_str(&body_text)
                .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
            match mcp_api::exchange_oauth_code_for_mcp_token(&shard_db, origin, body).await {
                Ok(resp) => return json_response(200, &resp).map_err(ApiFailure::from),
                Err(err) if err.status == 400 || err.status == 401 || err.status == 404 => {
                    last_err = err;
                }
                Err(err) => return Err(err),
            }
        }
        return Err(last_err);
    }

    if method == &Method::Post && path == "/api/v1/integrations/oauth/token" {
        let content_type = req
            .headers()
            .get("Content-Type")
            .map_err(ApiFailure::from)?
            .unwrap_or_default();
        if content_type.split(';').next() != Some("application/x-www-form-urlencoded") {
            return json_response(
                400,
                &serde_json::json!({"error": "invalid_request",
                "error_description": "Kirim formulir application/x-www-form-urlencoded"}),
            )
            .map_err(ApiFailure::from);
        }
        let form = req.text().await.map_err(ApiFailure::from)?;
        if form.len() > 4096 {
            return json_response(400, &serde_json::json!({"error": "invalid_request"}))
                .map_err(ApiFailure::from);
        }
        let mut fields = serde_json::Map::new();
        for (key, value) in url::form_urlencoded::parse(form.as_bytes()) {
            if fields
                .insert(
                    key.into_owned(),
                    serde_json::Value::String(value.into_owned()),
                )
                .is_some()
            {
                return json_response(400, &serde_json::json!({"error": "invalid_request"}))
                    .map_err(ApiFailure::from);
            }
        }
        let mut last_err: Option<ApiFailure> = None;
        for (_shard_name, shard_db) in sharding::all_shard_dbs(env) {
            let Ok(body) = serde_json::from_value(serde_json::Value::Object(fields.clone())) else {
                return json_response(400, &serde_json::json!({"error": "invalid_request"}))
                    .map_err(ApiFailure::from);
            };
            match integrations::exchange(&shard_db, body).await {
                Ok(token) => return json_response(200, &token).map_err(ApiFailure::from),
                Err(error) if error.status == 400 => {
                    last_err = Some(error);
                }
                Err(error) => return Err(error),
            }
        }
        let error = last_err.unwrap_or_else(|| ApiFailure::bad_request("invalid_grant"));
        return json_response(
            400,
            &serde_json::json!({"error": "invalid_grant",
            "error_description": error.message}),
        )
        .map_err(ApiFailure::from);
    }

    // ---- Merchant Authentication ----
    if method == &Method::Post && path == "/api/v1/auth/register" {
        platform_auth::limit_merchant_register(env, req).await?;
        let body: RegisterMerchantRequest = req
            .json()
            .await
            .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
        if sharding::email_exists_globally(&db, &body.email).await? {
            return Err(ApiFailure::conflict("Email sudah terdaftar"));
        }
        let shard_binding = sharding::pick_shard_for_new_tenant(&db, env).await?;
        let shard_db = sharding::open_shard(env, &shard_binding)?;
        let owner_email = body.email.clone();
        let secret = token_secret(env)?;
        let auth = db::register_merchant(&shard_db, body, &secret, &shard_binding).await?;
        sharding::record_tenant_shard(&db, &auth.merchant_id, &owner_email, &shard_binding).await?;
        return json_response(201, &auth).map_err(ApiFailure::from);
    }

    if method == &Method::Post && path == "/api/v1/auth/login" {
        platform_auth::limit_merchant_login_ip(env, req).await?;
        let body: LoginRequest = req
            .json()
            .await
            .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
        platform_auth::limit_merchant_login_account(env, &body.email).await?;
        let shard_binding = sharding::resolve_user_shard(&db, &body.email).await?;
        let shard_db = sharding::open_shard(env, &shard_binding)?;
        let secret = token_secret(env)?;
        let auth = db::login_user(&shard_db, body, &secret, &shard_binding).await?;
        return json_response(200, &auth).map_err(ApiFailure::from);
    }

    if method == &Method::Post && path == "/api/v1/auth/forgot-password" {
        let body: ForgotPasswordRequest = req
            .json()
            .await
            .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
        let shard_binding = sharding::resolve_user_shard(&db, &body.email).await?;
        let shard_db = sharding::open_shard(env, &shard_binding)?;
        let result = password_reset::handle_forgot_password(&shard_db, env, req, body).await?;
        return json_response(200, &result).map_err(ApiFailure::from);
    }

    if method == &Method::Post && path == "/api/v1/auth/reset-password" {
        let body: ResetPasswordRequest = req
            .json()
            .await
            .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
        let shard_binding = sharding::resolve_user_shard(&db, &body.email).await?;
        let shard_db = sharding::open_shard(env, &shard_binding)?;
        let result = password_reset::handle_reset_password(&shard_db, env, req, body).await?;
        return json_response(200, &result).map_err(ApiFailure::from);
    }

    // Isolated platform login and second-factor enrollment.
    if method == &Method::Post && path == "/api/v1/platform/auth/bootstrap" {
        platform_auth::limit_auth_source(env, req).await?;
        let body = req
            .json()
            .await
            .map_err(|_| ApiFailure::bad_request("Data penyiapan tidak valid"))?;
        let header = req
            .headers()
            .get("Authorization")
            .map_err(ApiFailure::from)?;
        let invitation = platform_auth::bootstrap_platform_owner(&db, env, header, body).await?;
        return json_response(201, &invitation).map_err(ApiFailure::from);
    }
    if method == &Method::Post && path == "/api/v1/platform/auth/login" {
        platform_auth::limit_auth_source(env, req).await?;
        let body = req
            .json()
            .await
            .map_err(|_| ApiFailure::bad_request("Data masuk tidak valid"))?;
        let secret = token_secret(env)?;
        let session = platform_auth::login_platform_user(&db, env, body, &secret).await?;
        return json_response(200, &session).map_err(ApiFailure::from);
    }
    if method == &Method::Post && path == "/api/v1/platform/auth/mfa/enroll" {
        platform_auth::limit_auth_source(env, req).await?;
        let body = req
            .json()
            .await
            .map_err(|_| ApiFailure::bad_request("Data penyiapan tidak valid"))?;
        let result = platform_auth::enroll(&db, env, body).await?;
        return json_response(200, &result).map_err(ApiFailure::from);
    }

    if path.starts_with("/api/v1/platform/")
        || path.starts_with("/api/v1/content")
        || path.starts_with("/api/v1/seo/")
        || path.starts_with("/api/v1/marketing/")
        || (path.starts_with("/api/v1/learning/") && !path.ends_with("/quiz"))
    {
        let secret = token_secret(env)?;
        let actor = platform_auth::authenticate_platform(&db, req, &secret).await?;
        match (method, path) {
            (&Method::Post, "/api/v1/platform/auth/logout") => {
                platform_auth::revoke_session(&db, &actor).await?;
                return json_response(200, &serde_json::json!({"revoked": true}))
                    .map_err(ApiFailure::from);
            }
            (&Method::Post, "/api/v1/platform/auth/mfa/step-up") => {
                let body = req
                    .json()
                    .await
                    .map_err(|_| ApiFailure::bad_request("Kode autentikator wajib diisi"))?;
                platform_auth::step_up(&db, env, &actor, body).await?;
                return json_response(200, &serde_json::json!({"verified": true}))
                    .map_err(ApiFailure::from);
            }
            (&Method::Post, "/api/v1/platform/auth/mfa/recover") => {
                let result = platform_auth::recover(&db, &actor).await?;
                return json_response(200, &result).map_err(ApiFailure::from);
            }
            _ => {}
        }

        // Wildcard proxies may append a slash to the collection. Keep RBAC and dispatch aligned.
        let path = match path {
            "/api/v1/content/" if matches!(method, &Method::Get | &Method::Post) => {
                "/api/v1/content"
            }
            _ => path,
        };
        actor.authorize_route(path, method.clone())?;
        if method == &Method::Get && path == "/api/v1/platform/console/access" {
            return json_response(200, &consoles::portal_access(actor.claims.role))
                .map_err(ApiFailure::from);
        }
        if method == &Method::Get && path == "/api/v1/platform/overview" {
            let res = platform_api::get_platform_overview(env, &actor.claims).await?;
            return json_response(200, &res).map_err(ApiFailure::from);
        }
        if method == &Method::Get && path == "/api/v1/platform/clients" {
            let res = platform_api::clients(env, &actor.claims).await?;
            return json_response(200, &res).map_err(ApiFailure::from);
        }
        if partnership::review::is_route(path) {
            return partnership::review::handle(req, &db, env, &actor.claims, path, method).await;
        }
        if growth_score::rules::is_route(path) {
            return growth_score::rules::handle(req, &db, &actor.claims, path, method).await;
        }
        let audit_keys = platform_api::AuditKeys::from_env(env, &secret)?;
        return handle_platform_and_studio_api(
            req,
            env,
            &db,
            &actor.claims,
            &audit_keys,
            path,
            method,
        )
        .await;
    }

    // ---- Authenticated WebSocket Upgrade (OutletCoordinator Durable Object) ----
    if method == &Method::Get && path == "/api/v1/realtime/ws" {
        let is_ws_upgrade = req
            .headers()
            .get("Upgrade")
            .ok()
            .flatten()
            .is_some_and(|v| v.eq_ignore_ascii_case("websocket"));
        if !is_ws_upgrade {
            return Err(ApiFailure {
                status: 426,
                code: "WEBSOCKET_UPGRADE_REQUIRED",
                message: "Koneksi WebSocket memerlukan header Upgrade: websocket".into(),
            });
        }
        let (claims, _shard_db) = authenticate_merchant(req, env, true).await?;
        if let Ok(url) = req.url() {
            for (k, v) in url.query_pairs() {
                if k == "merchant_id" && v != claims.merchant_id {
                    return Err(ApiFailure::forbidden(
                        "Cross-tenant WebSocket subscription denied",
                    ));
                }
                if k == "outlet_id" && v != claims.outlet_id {
                    return Err(ApiFailure::forbidden(
                        "Cross-outlet WebSocket subscription denied",
                    ));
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
        return stub
            .fetch_with_request(do_req)
            .await
            .map_err(ApiFailure::from);
    }

    // ---- Authenticated Merchant Business OS APIs ----
    let primary_db = db;
    let auth = req
        .headers()
        .get("Authorization")
        .map_err(ApiFailure::from)?;
    let integration_token = auth
        .as_deref()
        .and_then(|header| header.strip_prefix("Bearer "))
        .filter(|token| token.starts_with(integrations::ACCESS_PREFIX));
    let (claims, db) = if let Some(token) = integration_token {
        let mut matched = None;
        let mut last_err = ApiFailure::unauthorized("Token integrasi tidak valid");
        for (_shard_name, shard_db) in sharding::all_shard_dbs(env) {
            match integrations::authenticate(&shard_db, token, method, path, request_id).await {
                Ok(claims) => {
                    matched = Some((claims, shard_db));
                    break;
                }
                Err(err) if err.status == 401 => {
                    last_err = err;
                }
                Err(err) => return Err(err),
            }
        }
        match matched {
            Some(pair) => pair,
            None => return Err(last_err),
        }
    } else {
        authenticate_merchant(req, env, false).await?
    };

    if partnership::is_route(path) {
        if integration_token.is_some() {
            return Err(ApiFailure::forbidden(
                "Gunakan sesi pemilik usaha untuk pengajuan kemitraan",
            ));
        }
        return partnership::handle(req, &db, env, &claims, path, method).await;
    }

    if growth::is_route(path) {
        if integration_token.is_some() {
            return Err(ApiFailure::forbidden(
                "Gunakan sesi pemilik untuk membuka ruang Naik Kelas",
            ));
        }
        return growth::handle(req, &db, &claims, path, method).await;
    }

    if path == "/api/v1/vision" && method == &Method::Post {
        if integration_token.is_some() {
            return Err(ApiFailure::forbidden("Gunakan sesi staf untuk AI Vision"));
        }
        return vision::scan(req, env, &claims).await;
    }
    if path == "/api/v1/operations" {
        if integration_token.is_some() {
            return Err(ApiFailure::forbidden("Gunakan sesi pemilik"));
        }
        return operations::handle(req, env, &db, &claims, method).await;
    }
    if path == "/api/v1/order-board" {
        if integration_token.is_some() {
            return Err(ApiFailure::forbidden("Gunakan sesi staf untuk antrean tim"));
        }
        return order_board::handle(req, &db, &claims, method).await;
    }

    if crm::is_route(path) {
        if integration_token.is_some() {
            return Err(ApiFailure::forbidden(
                "Gunakan sesi staf untuk membuka data pelanggan",
            ));
        }
        return crm::handle(req, &db, &claims, path, method).await;
    }

    if payables::is_route(path) {
        return payables::handle(req, &db, &claims, path, method).await;
    }

    if expenses::is_route(path) {
        return expenses::handle(req, &db, &claims, path, method).await;
    }

    if purchases::is_route(path) {
        return purchases::handle(req, &db, env, &claims, path, method).await;
    }

    if matches!(path, suppliers::PRODUCT_CODES | suppliers::MATCH_CODES) {
        if integration_token.is_some() {
            return Err(ApiFailure::forbidden(
                "Gunakan sesi staf untuk mengelola kode barang pemasok",
            ));
        }
        return suppliers::handle_product_codes(req, &db, &claims, path, method).await;
    }

    if suppliers::is_route(path) {
        return suppliers::handle(req, &db, &claims, path, method).await;
    }

    if stocktake::is_route(path) {
        return stocktake::handle(req, &db, env, &claims, path, method).await;
    }

    if cashier_shifts::is_route(path) {
        return cashier_shifts::handle(req, &db, &claims, path, method).await;
    }

    match (method, path) {
        (&Method::Get, "/api/v1/auth/me") => json_response(
            200,
            &serde_json::json!({
                "merchant_id": claims.merchant_id,
                "outlet_id": claims.outlet_id,
                "user_id": claims.user_id,
                "device_id": claims.device_id,
                "role": claims.role,
                "shard": claims.shard.as_deref().unwrap_or(sharding::PRIMARY_SHARD),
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
            if sharding::email_exists_globally(&primary_db, &body.email).await? {
                return Err(ApiFailure::conflict("Email staf sudah terdaftar"));
            }
            let staff_email = body.email.clone();
            let shard_binding = claims.shard.as_deref().unwrap_or(sharding::PRIMARY_SHARD);
            let secret = token_secret(env)?;
            let auth = db::create_staff_device(&db, &claims, body, &secret).await?;
            sharding::record_user_shard(
                &primary_db,
                &staff_email,
                &claims.merchant_id,
                shard_binding,
            )
            .await?;
            json_response(201, &auth).map_err(ApiFailure::from)
        }

        // Merchant Data Governance Opt-In Preferences (UU PDP)
        (&Method::Put, "/api/v1/merchants/data-preferences") => {
            enforce_permission(&claims, Permission::DeviceManage)
                .map_err(|e| ApiFailure::forbidden(e.to_string()))?;
            #[derive(Deserialize)]
            struct PrefReq {
                analytics_opt_in: bool,
                #[serde(default)]
                ai_assistant_opt_in: bool,
            }
            let body: PrefReq = req
                .json()
                .await
                .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
            let res = platform_api::update_merchant_data_preferences(
                &db,
                &claims.merchant_id,
                body.analytics_opt_in,
                body.ai_assistant_opt_in,
            )
            .await?;
            json_response(200, &res).map_err(ApiFailure::from)
        }

        // Merchant Sector Benchmark (Small-Cell Suppressed)
        (&Method::Get, "/api/v1/reports/benchmark") => {
            enforce_permission(&claims, Permission::ReportsRead)
                .map_err(|e| ApiFailure::forbidden(e.to_string()))?;
            let res =
                platform_api::get_sector_benchmark_for_merchant(&db, &claims.merchant_id).await?;
            json_response(200, &res).map_err(ApiFailure::from)
        }

        // Business Academy Quiz Submission by Authenticated Merchant Learner
        (&Method::Get, "/api/v1/team-training/lessons") => {
            if integration_token.is_some() {
                return Err(ApiFailure::forbidden(
                    "Gunakan sesi POS untuk membuka pelatihan",
                ));
            }
            let lessons = ecosystem_api::team_training_lessons(&db, &claims).await?;
            json_response(200, &lessons).map_err(ApiFailure::from)
        }
        (&Method::Post, p)
            if p.starts_with("/api/v1/learning/lessons/") && p.ends_with("/quiz") =>
        {
            let lesson_id = p
                .trim_start_matches("/api/v1/learning/lessons/")
                .trim_end_matches("/quiz");
            let body: ecosystem_api::SubmitQuizRequest = req
                .json()
                .await
                .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
            let res = ecosystem_api::submit_lesson_quiz(&db, &claims, lesson_id, body).await?;
            json_response(200, &res).map_err(ApiFailure::from)
        }

        // Connect Your AI — Personal Merchant MCP OAuth Consent & Connection Management
        (&Method::Post, "/api/v1/mcp/oauth/authorize") => {
            let body: mcp_api::AuthorizeMcpRequest = req
                .json()
                .await
                .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
            let res = mcp_api::authorize_ai_connection(&db, &claims, body).await?;
            json_response(201, &res).map_err(ApiFailure::from)
        }
        (&Method::Get, "/api/v1/mcp/connections") => {
            let conns = mcp_api::list_merchant_mcp_connections(&db, &claims).await?;
            json_response(200, &serde_json::json!({ "connections": conns }))
                .map_err(ApiFailure::from)
        }
        (&Method::Post, p)
            if p.starts_with("/api/v1/mcp/connections/") && p.ends_with("/revoke") =>
        {
            let cid = p
                .trim_start_matches("/api/v1/mcp/connections/")
                .trim_end_matches("/revoke");
            mcp_api::revoke_mcp_connection(&db, &claims, cid).await?;
            json_response(
                200,
                &serde_json::json!({ "revoked": true, "connection_id": cid }),
            )
            .map_err(ApiFailure::from)
        }

        (&Method::Get, "/api/v1/integrations/apps") => {
            let apps = integrations::list_apps(&db, &claims).await?;
            json_response(200, &serde_json::json!({"apps": apps})).map_err(ApiFailure::from)
        }
        (&Method::Post, "/api/v1/integrations/apps") => {
            let body = req
                .json()
                .await
                .map_err(|_| ApiFailure::bad_request("Data aplikasi tidak valid"))?;
            let app = integrations::register_app(&db, &claims, body).await?;
            json_response(201, &app).map_err(ApiFailure::from)
        }
        (&Method::Get, p) if p.starts_with("/api/v1/integrations/apps/") => {
            let id = p.trim_start_matches("/api/v1/integrations/apps/");
            let app = integrations::get_app(&db, &claims, id).await?;
            json_response(200, &app).map_err(ApiFailure::from)
        }
        (&Method::Post, p)
            if p.starts_with("/api/v1/integrations/apps/") && p.ends_with("/revoke") =>
        {
            let id = p
                .trim_start_matches("/api/v1/integrations/apps/")
                .trim_end_matches("/revoke");
            integrations::revoke_app(&db, &claims, id).await?;
            json_response(200, &serde_json::json!({"revoked": true})).map_err(ApiFailure::from)
        }
        (&Method::Post, "/api/v1/integrations/oauth/authorize") => {
            let body = req
                .json()
                .await
                .map_err(|_| ApiFailure::bad_request("Data persetujuan tidak valid"))?;
            let result = integrations::authorize(&db, &claims, body).await?;
            json_response(201, &result).map_err(ApiFailure::from)
        }
        (&Method::Get, "/api/v1/integrations/connections") => {
            let connections = integrations::list_connections(&db, &claims).await?;
            json_response(200, &serde_json::json!({"connections": connections}))
                .map_err(ApiFailure::from)
        }
        (&Method::Post, p)
            if p.starts_with("/api/v1/integrations/connections/") && p.ends_with("/revoke") =>
        {
            let id = p
                .trim_start_matches("/api/v1/integrations/connections/")
                .trim_end_matches("/revoke");
            integrations::revoke_connection(&db, &claims, id).await?;
            json_response(200, &serde_json::json!({"revoked": true})).map_err(ApiFailure::from)
        }

        (&Method::Post, "/api/v1/webhooks") => {
            let body = req
                .json()
                .await
                .map_err(|_| ApiFailure::bad_request("Data webhook tidak valid"))?;
            let registration = webhooks::register(&db, env, &claims, body).await?;
            json_response(201, &registration).map_err(ApiFailure::from)
        }
        (method, path) if path.starts_with("/api/v1/webhooks/") => {
            let suffix = path
                .trim_start_matches("/api/v1/webhooks/")
                .split('/')
                .collect::<Vec<_>>();
            let value = match (method, suffix.as_slice()) {
                (&Method::Get, [id, "history"]) => {
                    webhooks::controls(&db, env, &claims, id, "history").await?
                }
                (&Method::Post, [id, action @ ("verify" | "rotate" | "disable")]) => {
                    webhooks::controls(&db, env, &claims, id, action).await?
                }
                (&Method::Post, [id, "deliveries", delivery_id, "retry"]) => {
                    webhooks::redeliver(&db, &claims, id, delivery_id).await?
                }
                _ => return Err(ApiFailure::not_found("Operasi webhook tidak tersedia")),
            };
            json_response(200, &value).map_err(ApiFailure::from)
        }

        // Core POS, Catalog, Inventory, Finance & Sync APIs (Phase 1 — 100% preserved!)
        (&Method::Post, "/api/v1/catalog/photo") => {
            enforce_permission(&claims, Permission::CatalogRead)
                .map_err(|e| ApiFailure::forbidden(e.to_string()))?;
            let id: String = req
                .json()
                .await
                .map_err(|_| ApiFailure::bad_request("ID produk tidak valid"))?;
            let data=db.prepare("SELECT photo_jpeg FROM products WHERE merchant_id=?1 AND outlet_id=?2 AND id=?3 AND deleted_at IS NULL AND photo_jpeg IS NOT NULL")
                .bind(&[db::d1_str(&claims.merchant_id),db::d1_str(&claims.outlet_id),db::d1_str(&id)])?
                .first::<String>(Some("photo_jpeg")).await?;
            json_response(200, &data).map_err(ApiFailure::from)
        }
        (&Method::Get, "/api/v1/catalog/inactive") => {
            enforce_permission(&claims, Permission::CatalogWrite)
                .map_err(|e| ApiFailure::forbidden(e.to_string()))?;
            json_response(200, &db::catalog_by_status(&db, &claims, false).await?)
                .map_err(ApiFailure::from)
        }
        (&Method::Post, "/api/v1/catalog/change") => {
            enforce_permission(&claims, Permission::CatalogWrite)
                .map_err(|e| ApiFailure::forbidden(e.to_string()))?;
            let change = req
                .json()
                .await
                .map_err(|_| ApiFailure::bad_request("Periksa perubahan produk"))?;
            db::change_product(&db, &claims, change).await?;
            json_response(200, &true).map_err(ApiFailure::from)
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
            let url = req.url().map_err(ApiFailure::from)?;
            let mut before_seq = None;
            let mut limit: i64 = 100;
            for (key, value) in url.query_pairs() {
                match key.as_ref() {
                    "before_seq" => {
                        before_seq = Some(
                            value
                                .parse::<i64>()
                                .ok()
                                .filter(|seq| *seq > 0)
                                .ok_or_else(|| {
                                    ApiFailure::bad_request("Kursor transaksi tidak valid")
                                })?,
                        );
                    }
                    "limit" => {
                        limit = value
                            .parse::<i64>()
                            .ok()
                            .filter(|limit| (1..=100).contains(limit))
                            .ok_or_else(|| {
                                ApiFailure::bad_request("Batas hasil harus antara 1 dan 100")
                            })?;
                    }
                    _ => {}
                }
            }
            let mut sales = db::list_sales(&db, &claims, before_seq, limit + 1, None).await?;
            let more = sales.len() > limit as usize;
            sales.truncate(limit as usize);
            let next = sales.last().filter(|_| more).map(|sale| sale.outlet_seq);
            json_response(
                200,
                &serde_json::json!({ "sales": sales, "next_before_seq": next }),
            )
            .map_err(ApiFailure::from)
        }
        (&Method::Get, p) if p.starts_with("/api/v1/sales/") => {
            enforce_permission(&claims, Permission::SalesRead)
                .map_err(|e| ApiFailure::forbidden(e.to_string()))?;
            let sale_id = p.trim_start_matches("/api/v1/sales/");
            let mut sales = db::list_sales(&db, &claims, None, 1, Some(sale_id)).await?;
            let sale = sales
                .pop()
                .ok_or_else(|| ApiFailure::not_found("Transaksi tidak ditemukan di cabang ini"))?;
            json_response(200, &sale).map_err(ApiFailure::from)
        }
        (&Method::Get, "/api/v1/inventory/summary") => {
            enforce_permission(&claims, Permission::InventoryRead)
                .map_err(|e| ApiFailure::forbidden(e.to_string()))?;
            let summary = db::get_inventory_summary(&db, &claims).await?;
            json_response(200, &summary).map_err(ApiFailure::from)
        }
        (&Method::Get, p) if p.starts_with("/api/v1/inventory/products/") => {
            enforce_permission(&claims, Permission::InventoryRead)
                .map_err(|e| ApiFailure::forbidden(e.to_string()))?;
            let product_id = p.trim_start_matches("/api/v1/inventory/products/");
            let result = db::get_product_stock(&db, &claims, product_id).await?;
            json_response(200, &result).map_err(ApiFailure::from)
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

async fn handle_platform_and_studio_api(
    req: &mut Request,
    env: &Env,
    db: &D1Database,
    actor: &newsystem_pos_platform_intelligence::PlatformSessionClaims,
    audit_key: &platform_api::AuditKeys<'_>,
    path: &str,
    method: &Method,
) -> std::result::Result<Response, ApiFailure> {
    match (method, path) {
        // Platform Administration & Staff Provisioning
        (&Method::Post, "/api/v1/platform/auth/users") => {
            let body: platform_auth::CreatePlatformUserRequest = req
                .json()
                .await
                .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
            let res = platform_auth::create_platform_user(db, actor, body).await?;
            json_response(201, &res).map_err(ApiFailure::from)
        }
        (&Method::Post, "/api/v1/platform/support/grants") => {
            let body: platform_api::CreateSupportGrantRequest = req
                .json()
                .await
                .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
            let res = platform_api::create_support_access_grant(db, actor, audit_key, body).await?;
            json_response(201, &res).map_err(ApiFailure::from)
        }
        (&Method::Post, p)
            if p.starts_with("/api/v1/platform/support/grants/") && p.ends_with("/revoke") =>
        {
            let gid = p
                .trim_start_matches("/api/v1/platform/support/grants/")
                .trim_end_matches("/revoke");
            platform_api::revoke_support_access_grant(db, actor, audit_key, gid).await?;
            json_response(
                200,
                &serde_json::json!({ "revoked": true, "grant_id": gid }),
            )
            .map_err(ApiFailure::from)
        }
        (&Method::Get, p)
            if p == "/api/v1/platform/transactions"
                || p.starts_with("/api/v1/platform/transactions/") =>
        {
            let url = req.url().map_err(ApiFailure::from)?;
            let mut filters = platform_api::TransactionFilters::default();
            for (key, value) in url.query_pairs() {
                let value = value.into_owned();
                match key.as_ref() {
                    "merchant_id" => filters.merchant_id = value,
                    "purpose" => filters.purpose = value,
                    "outlet_id" => filters.outlet_id = Some(value),
                    "after" => filters.after = Some(value),
                    "from" => filters.from = Some(value),
                    "to" => filters.to = Some(value),
                    "reference" => filters.reference = Some(value),
                    "product_id" => filters.product_id = Some(value),
                    "category" => filters.category = Some(value),
                    "payment_status" => filters.payment_status = Some(value),
                    "sync_status" => filters.sync_status = Some(value),
                    "limit" => {
                        filters.limit = Some(
                            value
                                .parse()
                                .map_err(|_| ApiFailure::bad_request("Batas hasil tidak valid"))?,
                        )
                    }
                    _ => {}
                }
            }
            let sale_id = p.strip_prefix("/api/v1/platform/transactions/");
            let res = platform_api::explore_merchant_transactions(
                env, db, actor, audit_key, filters, sale_id,
            )
            .await?;
            json_response(200, &res).map_err(ApiFailure::from)
        }
        (&Method::Get, "/api/v1/platform/staff") => {
            if actor.role != newsystem_pos_platform_intelligence::PlatformRole::PlatformOwner {
                return Err(ApiFailure::forbidden(
                    "Daftar staf hanya untuk pemilik platform",
                ));
            }
            let staff = db.prepare("SELECT name, email, role, active, mfa_enrolled FROM platform_users ORDER BY name")
                .all().await?.results::<serde_json::Value>()?;
            json_response(200, &serde_json::json!({"staff":staff})).map_err(ApiFailure::from)
        }
        (&Method::Get, "/api/v1/platform/audit-logs") => {
            let res = platform_api::list_privileged_audit_logs(db, actor, audit_key).await?;
            json_response(200, &res).map_err(ApiFailure::from)
        }
        (&Method::Post, "/api/v1/platform/intelligence/classify") => {
            let res = platform_api::run_product_taxonomy_classification(db, actor).await?;
            json_response(200, &res).map_err(ApiFailure::from)
        }
        (&Method::Get, "/api/v1/platform/intelligence/trends") => {
            let res = platform_api::get_market_trends(env, actor).await?;
            json_response(200, &res).map_err(ApiFailure::from)
        }

        // CMS & SEO Center
        (&Method::Get, "/api/v1/content/growth-score-guide") => {
            let item = ecosystem_api::load_growth_guide_editor(db, actor).await?;
            Ok(json_response(200, &serde_json::json!({"item":item}))?)
        }
        (&Method::Get, "/api/v1/content/homepage/metrics") => {
            let data = journey_metrics::summary(db, actor).await?;
            json_response(200, &data).map_err(ApiFailure::from)
        }
        (&Method::Get, "/api/v1/content/homepage") => {
            let data = ecosystem_api::load_homepage_editor(db, actor).await?;
            json_response(200, &data).map_err(ApiFailure::from)
        }
        (&Method::Post, "/api/v1/content/homepage/preview") => {
            let body = req
                .json()
                .await
                .map_err(|_| ApiFailure::bad_request("Draf beranda tidak valid"))?;
            let origin = origin_from_url(&req.url()?);
            let html = ecosystem_api::preview_homepage(&origin, actor, body)?;
            let mut response = json_response(200, &serde_json::json!({"html": html}))?;
            response
                .headers_mut()
                .set("X-Robots-Tag", "noindex, nofollow")?;
            Ok(response)
        }
        (&Method::Get, "/api/v1/content") => {
            let items = ecosystem_api::list_all_content(db, actor).await?;
            json_response(200, &serde_json::json!({ "items": items })).map_err(ApiFailure::from)
        }
        (&Method::Post, "/api/v1/content") => {
            let body: ecosystem_api::CreateContentRequest = req
                .json()
                .await
                .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
            let item = ecosystem_api::create_article_draft(db, actor, body).await?;
            json_response(201, &item).map_err(ApiFailure::from)
        }
        (&Method::Put, p) if p.starts_with("/api/v1/content/") && !p[16..].contains('/') => {
            let cid = p.trim_start_matches("/api/v1/content/");
            let body: ecosystem_api::UpdateContentRequest = req
                .json()
                .await
                .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
            let item = ecosystem_api::update_article_content(db, actor, cid, body).await?;
            json_response(200, &item).map_err(ApiFailure::from)
        }
        (&Method::Post, p) if p.starts_with("/api/v1/content/") && p.ends_with("/transition") => {
            let cid = p
                .trim_start_matches("/api/v1/content/")
                .trim_end_matches("/transition");
            let body: ecosystem_api::TransitionContentRequest = req
                .json()
                .await
                .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
            let item = ecosystem_api::transition_article_status(db, actor, cid, body).await?;
            json_response(200, &item).map_err(ApiFailure::from)
        }
        (&Method::Post, p) if p.starts_with("/api/v1/content/") && p.ends_with("/restore") => {
            let cid = p
                .trim_start_matches("/api/v1/content/")
                .trim_end_matches("/restore");
            let body: ecosystem_api::RestoreRevisionRequest = req
                .json()
                .await
                .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
            let item = ecosystem_api::restore_article_revision(db, actor, cid, body).await?;
            json_response(200, &item).map_err(ApiFailure::from)
        }
        (&Method::Post, "/api/v1/seo/redirects") => {
            let body: ecosystem_api::CreateRedirectRequest = req
                .json()
                .await
                .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
            let res = ecosystem_api::create_seo_redirect(db, actor, body).await?;
            json_response(201, &res).map_err(ApiFailure::from)
        }
        (&Method::Post, "/api/v1/seo/keywords") => {
            let body: ecosystem_api::CreateSeoKeywordRequest = req
                .json()
                .await
                .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
            let res = ecosystem_api::create_seo_keyword(db, actor, body).await?;
            json_response(201, &res).map_err(ApiFailure::from)
        }

        (&Method::Put, "/api/v1/platform/academy/entitlements") => {
            let body = req
                .json()
                .await
                .map_err(|_| ApiFailure::bad_request("Data akses kursus tidak valid"))?;
            let result = ecosystem_api::set_course_entitlement(db, actor, body).await?;
            json_response(200, &result).map_err(ApiFailure::from)
        }

        // Business Academy Editor
        (&Method::Post, "/api/v1/learning/courses") => {
            let body: ecosystem_api::CreateCourseRequest = req
                .json()
                .await
                .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
            let res = ecosystem_api::create_learning_course(db, actor, body).await?;
            json_response(201, &res).map_err(ApiFailure::from)
        }
        (&Method::Post, p)
            if p.starts_with("/api/v1/learning/courses/") && p.ends_with("/lessons") =>
        {
            let cid = p
                .trim_start_matches("/api/v1/learning/courses/")
                .trim_end_matches("/lessons");
            let body: ecosystem_api::CreateLessonRequest = req
                .json()
                .await
                .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
            let res = ecosystem_api::create_learning_lesson(db, actor, cid, body).await?;
            json_response(201, &res).map_err(ApiFailure::from)
        }

        // Marketing Automation Builder
        (&Method::Post, "/api/v1/marketing/workflows") => {
            let body: newsystem_pos_ecosystem::WorkflowDefinitionSpec = req
                .json()
                .await
                .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
            let res = ecosystem_api::create_marketing_workflow(db, actor, body).await?;
            json_response(201, &res).map_err(ApiFailure::from)
        }
        (&Method::Post, p)
            if p.starts_with("/api/v1/marketing/workflows/") && p.ends_with("/execute") =>
        {
            let wid = p
                .trim_start_matches("/api/v1/marketing/workflows/")
                .trim_end_matches("/execute");
            let body: ecosystem_api::ExecuteWorkflowRequest = req
                .json()
                .await
                .map_err(|e| ApiFailure::bad_request(format!("Invalid JSON: {e}")))?;
            let res = ecosystem_api::execute_marketing_workflow(db, actor, wid, body).await?;
            json_response(200, &res).map_err(ApiFailure::from)
        }
        (&Method::Post, p)
            if p.starts_with("/api/v1/marketing/executions/") && p.ends_with("/approve") =>
        {
            let eid = p
                .trim_start_matches("/api/v1/marketing/executions/")
                .trim_end_matches("/approve");
            let res = ecosystem_api::approve_workflow_execution(db, actor, eid).await?;
            json_response(200, &res).map_err(ApiFailure::from)
        }

        _ => Err(ApiFailure::not_found(format!(
            "Platform/Studio endpoint not found: {} {}",
            method, path
        ))),
    }
}
