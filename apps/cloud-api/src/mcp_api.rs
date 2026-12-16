//! Remote Personal Merchant MCP Server (Streamable HTTP JSON-RPC 2.0 + OAuth 2.1 PKCE S256).
//! Enforces strict merchant/outlet tenant isolation, SHA-256 hashed bearer tokens,
//! double-gate `Role × Scope` checks, per-connection usage limits, and mandatory freshness envelopes.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{DateTime, Duration, Utc};
use newsystem_pos_business_tools::{calculate_break_even_target, BreakEvenInput};
use newsystem_pos_mcp_tools::{
    filter_scopes_for_role, hash_mcp_token, list_authorized_mcp_tools, validate_mcp_permission,
    verify_pkce_s256, JsonRpcRequest, JsonRpcResponse, McpAnalyticalEnvelope, McpScope,
    MCP_PROTOCOL_VERSION,
};
use newsystem_pos_security::{random_bytes, SessionClaims};
use newsystem_pos_shared_types::{new_uuid_v7, now_utc_rfc3339, Role};
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsValue;
use worker::D1Database;

use crate::db::{self, ApiFailure};

fn d1_str(s: &str) -> JsValue {
    JsValue::from_str(s)
}
fn d1_i64(v: i64) -> JsValue {
    JsValue::from_f64(v as f64)
}
fn d1_opt_str(s: Option<&str>) -> JsValue {
    match s {
        Some(v) => JsValue::from_str(v),
        None => JsValue::NULL,
    }
}

pub fn oauth_protected_resource_metadata(origin: &str) -> serde_json::Value {
    let base = origin.trim_end_matches('/');
    serde_json::json!({
        "resource": format!("{base}/mcp"),
        "authorization_servers": [base],
        "scopes_supported": McpScope::all_supported(),
        "bearer_methods_supported": ["header"]
    })
}

pub fn oauth_authorization_server_metadata(origin: &str) -> serde_json::Value {
    let base = origin.trim_end_matches('/');
    serde_json::json!({
        "issuer": base,
        "authorization_endpoint": format!("{base}/api/v1/mcp/oauth/authorize"),
        "token_endpoint": format!("{base}/api/v1/mcp/oauth/token"),
        "revocation_endpoint": format!("{base}/api/v1/mcp/connections"),
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code"],
        "code_challenge_methods_supported": ["S256"],
        "scopes_supported": McpScope::all_supported()
    })
}

#[derive(Deserialize)]
pub struct AuthorizeMcpRequest {
    pub client_id: String,
    pub client_name: String,
    pub scopes: Vec<String>,
    pub code_challenge: String,
    #[serde(default = "default_s256")]
    pub code_challenge_method: String,
}

fn default_s256() -> String {
    "S256".to_string()
}

#[derive(Serialize)]
pub struct AuthorizeMcpResponse {
    pub code: String,
    pub granted_scopes: Vec<String>,
    pub expires_at: String,
    pub outlet_id: String,
}

/// Merchant user explicitly authorizes an AI client with PKCE S256 and least-privilege scopes.
pub async fn authorize_ai_connection(
    db: &D1Database,
    claims: &SessionClaims,
    req: AuthorizeMcpRequest,
) -> Result<AuthorizeMcpResponse, ApiFailure> {
    if req.client_id.trim().is_empty()
        || req.client_name.trim().is_empty()
        || req.code_challenge.trim().len() < 32
    {
        return Err(ApiFailure::bad_request(
            "client_id, client_name, and valid S256 code_challenge are required",
        ));
    }
    if req.code_challenge_method != "S256" {
        return Err(ApiFailure::bad_request("Only PKCE S256 is supported"));
    }

    // Strictly intersect requested scopes against the authenticated user's actual backend Role!
    let allowed = filter_scopes_for_role(claims.role, &req.scopes)
        .map_err(|e| ApiFailure::bad_request(e.to_string()))?;
    if allowed.is_empty() {
        return Err(ApiFailure::forbidden(
            "Tidak ada scope yang diizinkan untuk peran pengguna Anda",
        ));
    }

    let granted_strs: Vec<String> = allowed.iter().map(|s| s.as_str().to_string()).collect();
    let scopes_json =
        serde_json::to_string(&granted_strs).map_err(|e| ApiFailure::internal(e.to_string()))?;
    let raw_bytes = random_bytes::<24>().map_err(|e| ApiFailure::internal(e.to_string()))?;
    let code = format!("kcode_{}", URL_SAFE_NO_PAD.encode(raw_bytes));
    let now = Utc::now();
    let exp = now + Duration::minutes(5);

    db.prepare(
        "INSERT INTO mcp_oauth_codes (code, client_id, client_name, merchant_id, outlet_id, user_id, role, granted_scopes_json, code_challenge, expires_at, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
    )
    .bind(&[
        d1_str(&code),
        d1_str(req.client_id.trim()),
        d1_str(req.client_name.trim()),
        d1_str(&claims.merchant_id),
        d1_str(&claims.outlet_id),
        d1_str(&claims.user_id),
        d1_str(claims.role.as_str()),
        d1_str(&scopes_json),
        d1_str(req.code_challenge.trim()),
        d1_str(&exp.to_rfc3339()),
        d1_str(&now.to_rfc3339()),
    ])?
    .run()
    .await?;

    Ok(AuthorizeMcpResponse {
        code,
        granted_scopes: granted_strs,
        expires_at: exp.to_rfc3339(),
        outlet_id: claims.outlet_id.clone(),
    })
}

#[derive(Deserialize)]
pub struct ExchangeTokenRequest {
    pub code: String,
    pub client_id: String,
    pub code_verifier: String,
    /// Optional shorter expiry in seconds for testing/ephemeral AI sessions (max 30 days).
    pub expires_in_seconds: Option<i64>,
}

#[derive(Serialize)]
pub struct ExchangeTokenResponse {
    pub connection_id: String,
    pub access_token: String,
    pub token_type: &'static str,
    pub scope: String,
    pub expires_at: String,
    pub mcp_endpoint: String,
}

pub async fn exchange_oauth_code_for_mcp_token(
    db: &D1Database,
    origin: &str,
    req: ExchangeTokenRequest,
) -> Result<ExchangeTokenResponse, ApiFailure> {
    #[derive(Deserialize)]
    struct CodeRow {
        code: String,
        client_id: String,
        client_name: String,
        merchant_id: String,
        outlet_id: String,
        user_id: String,
        role: String,
        granted_scopes_json: String,
        code_challenge: String,
        expires_at: String,
        consumed_at: Option<String>,
    }

    let row = db
        .prepare("SELECT * FROM mcp_oauth_codes WHERE code = ?1 LIMIT 1")
        .bind(&[d1_str(req.code.trim())])?
        .first::<CodeRow>(None)
        .await?
        .ok_or_else(|| ApiFailure::unauthorized("Kode otorisasi tidak valid"))?;

    if row.consumed_at.is_some() {
        return Err(ApiFailure::unauthorized("Kode otorisasi sudah digunakan"));
    }
    if row.client_id != req.client_id.trim() {
        return Err(ApiFailure::unauthorized("client_id tidak cocok"));
    }
    let now = Utc::now();
    if let Ok(exp) = DateTime::parse_from_rfc3339(&row.expires_at) {
        if exp.with_timezone(&Utc) <= now {
            return Err(ApiFailure::unauthorized("Kode otorisasi telah kedaluwarsa"));
        }
    }
    verify_pkce_s256(req.code_verifier.trim(), &row.code_challenge)
        .map_err(|_| ApiFailure::unauthorized("Verifikasi PKCE S256 gagal"))?;

    let raw_tok_bytes = random_bytes::<32>().map_err(|e| ApiFailure::internal(e.to_string()))?;
    let raw_token = format!("kmcp_{}", URL_SAFE_NO_PAD.encode(raw_tok_bytes));
    let token_hash = hash_mcp_token(&raw_token);
    let conn_id = new_uuid_v7();
    let ttl_secs = req
        .expires_in_seconds
        .unwrap_or(86_400 * 7)
        .clamp(1, 86_400 * 30);
    let conn_exp = now + Duration::seconds(ttl_secs);

    db.batch(vec![
        db.prepare("UPDATE mcp_oauth_codes SET consumed_at = ?1 WHERE code = ?2")
            .bind(&[d1_str(&now.to_rfc3339()), d1_str(&row.code)])?,
        db.prepare(
            "INSERT INTO mcp_connections (id, client_id, client_name, merchant_id, outlet_id, user_id, role, granted_scopes_json, token_hash, expires_at, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        )
        .bind(&[
            d1_str(&conn_id),
            d1_str(&row.client_id),
            d1_str(&row.client_name),
            d1_str(&row.merchant_id),
            d1_str(&row.outlet_id),
            d1_str(&row.user_id),
            d1_str(&row.role),
            d1_str(&row.granted_scopes_json),
            d1_str(&token_hash),
            d1_str(&conn_exp.to_rfc3339()),
            d1_str(&now.to_rfc3339()),
        ])?,
    ])
    .await?;

    let scopes: Vec<String> = serde_json::from_str(&row.granted_scopes_json).unwrap_or_default();
    Ok(ExchangeTokenResponse {
        connection_id: conn_id,
        access_token: raw_token,
        token_type: "Bearer",
        scope: scopes.join(" "),
        expires_at: conn_exp.to_rfc3339(),
        mcp_endpoint: format!("{}/mcp", origin.trim_end_matches('/')),
    })
}

#[derive(Serialize, Deserialize)]
pub struct McpConnectionDto {
    pub id: String,
    pub client_id: String,
    pub client_name: String,
    pub outlet_id: String,
    pub role: String,
    pub granted_scopes: Vec<String>,
    pub expires_at: String,
    pub revoked_at: Option<String>,
    pub call_count: i64,
    pub daily_limit: i64,
    pub last_used_at: Option<String>,
    pub created_at: String,
}

pub async fn list_merchant_mcp_connections(
    db: &D1Database,
    claims: &SessionClaims,
) -> Result<Vec<McpConnectionDto>, ApiFailure> {
    #[derive(Deserialize)]
    struct Row {
        id: String,
        client_id: String,
        client_name: String,
        outlet_id: String,
        role: String,
        granted_scopes_json: String,
        expires_at: String,
        revoked_at: Option<String>,
        call_count: i64,
        daily_limit: i64,
        last_used_at: Option<String>,
        created_at: String,
    }
    let rows = db
        .prepare(
            "SELECT id, client_id, client_name, outlet_id, role, granted_scopes_json, expires_at, revoked_at, call_count, daily_limit, last_used_at, created_at \
             FROM mcp_connections WHERE merchant_id = ?1 AND outlet_id = ?2 ORDER BY created_at DESC LIMIT 50",
        )
        .bind(&[d1_str(&claims.merchant_id), d1_str(&claims.outlet_id)])?
        .all()
        .await?
        .results::<Row>()?;

    Ok(rows
        .into_iter()
        .map(|r| McpConnectionDto {
            granted_scopes: serde_json::from_str(&r.granted_scopes_json).unwrap_or_default(),
            id: r.id,
            client_id: r.client_id,
            client_name: r.client_name,
            outlet_id: r.outlet_id,
            role: r.role,
            expires_at: r.expires_at,
            revoked_at: r.revoked_at,
            call_count: r.call_count,
            daily_limit: r.daily_limit,
            last_used_at: r.last_used_at,
            created_at: r.created_at,
        })
        .collect())
}

pub async fn revoke_mcp_connection(
    db: &D1Database,
    claims: &SessionClaims,
    connection_id: &str,
) -> Result<(), ApiFailure> {
    let now = now_utc_rfc3339();
    db.prepare(
        "UPDATE mcp_connections SET revoked_at = ?1 WHERE id = ?2 AND merchant_id = ?3 AND outlet_id = ?4",
    )
    .bind(&[
        d1_str(&now),
        d1_str(connection_id),
        d1_str(&claims.merchant_id),
        d1_str(&claims.outlet_id),
    ])?
    .run()
    .await?;
    Ok(())
}

// ============================================================================
// Streamable HTTP MCP JSON-RPC 2.0 Handler (`POST /mcp`)
// ============================================================================

struct AuthenticatedMcpConn {
    id: String,
    merchant_id: String,
    outlet_id: String,
    user_id: String,
    role: Role,
    granted_scopes: Vec<McpScope>,
}

async fn authenticate_mcp_bearer(
    db: &D1Database,
    raw_token: &str,
) -> Result<AuthenticatedMcpConn, ApiFailure> {
    let token_hash = hash_mcp_token(raw_token);
    #[derive(Deserialize)]
    struct ConnRow {
        id: String,
        merchant_id: String,
        outlet_id: String,
        user_id: String,
        granted_scopes_json: String,
        expires_at: String,
        revoked_at: Option<String>,
        call_count: i64,
        daily_limit: i64,
        live_user_role: String,
        user_active: i64,
    }
    let row = db
        .prepare(
            "SELECT c.id, c.merchant_id, c.outlet_id, c.user_id, c.granted_scopes_json, c.expires_at, \
                    c.revoked_at, c.call_count, c.daily_limit, u.role AS live_user_role, u.active AS user_active \
             FROM mcp_connections c \
             JOIN users u ON u.id = c.user_id AND u.merchant_id = c.merchant_id \
             WHERE c.token_hash = ?1 LIMIT 1",
        )
        .bind(&[d1_str(&token_hash)])?
        .first::<ConnRow>(None)
        .await?
        .ok_or_else(|| ApiFailure::unauthorized("Token MCP tidak valid"))?;

    if row.revoked_at.is_some() || row.user_active != 1 {
        return Err(ApiFailure::unauthorized(
            "Koneksi MCP telah dicabut atau akun tidak aktif",
        ));
    }
    if let Ok(exp) = DateTime::parse_from_rfc3339(&row.expires_at) {
        if exp.with_timezone(&Utc) <= Utc::now() {
            return Err(ApiFailure::unauthorized("Token MCP telah kedaluwarsa"));
        }
    }
    if row.call_count >= row.daily_limit {
        return Err(ApiFailure {
            status: 429,
            code: "RATE_LIMIT_EXCEEDED",
            message: "Kuota pemanggilan tool MCP terlampaui".into(),
        });
    }

    let role = Role::parse(&row.live_user_role)
        .ok_or_else(|| ApiFailure::internal("Unknown user role"))?;
    let raw_scopes: Vec<String> =
        serde_json::from_str(&row.granted_scopes_json).unwrap_or_default();
    let granted_scopes: Vec<McpScope> = raw_scopes
        .into_iter()
        .filter_map(|s| McpScope::parse(&s))
        .collect();

    Ok(AuthenticatedMcpConn {
        id: row.id,
        merchant_id: row.merchant_id,
        outlet_id: row.outlet_id,
        user_id: row.user_id,
        role,
        granted_scopes,
    })
}

pub async fn handle_mcp_jsonrpc(
    db: &D1Database,
    raw_token: &str,
    rpc: JsonRpcRequest,
) -> Result<JsonRpcResponse, ApiFailure> {
    if rpc.jsonrpc != "2.0" {
        return Ok(JsonRpcResponse::err(
            rpc.id,
            -32600,
            "Invalid JSON-RPC version",
        ));
    }

    let conn = authenticate_mcp_bearer(db, raw_token).await?;

    match rpc.method.as_str() {
        "initialize" => Ok(JsonRpcResponse::ok(
            rpc.id,
            serde_json::json!({
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "serverInfo": {
                    "name": "new-system-pos-merchant-mcp",
                    "version": "0.2.0"
                },
                "capabilities": {
                    "tools": { "listChanged": false }
                }
            }),
        )),
        "notifications/initialized" | "ping" => {
            Ok(JsonRpcResponse::ok(rpc.id, serde_json::json!({})))
        }
        "tools/list" => {
            let tools = list_authorized_mcp_tools(conn.role, &conn.granted_scopes);
            let wire: Vec<serde_json::Value> = tools
                .into_iter()
                .map(|t| {
                    serde_json::json!({
                        "name": t.name,
                        "title": t.title,
                        "description": t.description,
                        "inputSchema": t.input_schema,
                        "annotations": {
                            "readOnlyHint": t.read_only,
                            "requiredScope": t.required_scope.as_str(),
                            "riskLevel": t.risk_level
                        }
                    })
                })
                .collect();
            Ok(JsonRpcResponse::ok(
                rpc.id,
                serde_json::json!({ "tools": wire }),
            ))
        }
        "tools/call" => {
            let tool_name = rpc
                .params
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let args = rpc
                .params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| serde_json::json!({}));

            // Double-gate permission enforcement (Scope x live backend Role)
            if let Err(err) = validate_mcp_permission(conn.role, &conn.granted_scopes, tool_name) {
                log_mcp_call(db, &conn, tool_name, "DENIED").await;
                return Ok(JsonRpcResponse::err(rpc.id, -32003, err.to_string()));
            }

            let scoped_claims = SessionClaims {
                jti: conn.id.clone(),
                merchant_id: conn.merchant_id.clone(),
                outlet_id: conn.outlet_id.clone(),
                user_id: conn.user_id.clone(),
                device_id: format!("mcp:{}", conn.id),
                role: conn.role,
                iat: 0,
                exp: i64::MAX,
                offline_valid_until: 0,
                shard: None,
            };

            let exec_res = execute_merchant_tool(db, &scoped_claims, tool_name, &args).await;
            let now = now_utc_rfc3339();
            let _ = db
                .prepare(
                    "UPDATE mcp_connections SET call_count = call_count + 1, last_used_at = ?1 WHERE id = ?2",
                )
                .bind(&[d1_str(&now), d1_str(&conn.id)])
                .and_then(|s| Ok(s))
                .unwrap()
                .run()
                .await;

            match exec_res {
                Ok(envelope) => {
                    log_mcp_call(db, &conn, tool_name, "OK").await;
                    let text = serde_json::to_string_pretty(&envelope).unwrap_or_default();
                    Ok(JsonRpcResponse::ok(
                        rpc.id,
                        serde_json::json!({
                            "content": [{ "type": "text", "text": text }],
                            "structuredContent": envelope,
                            "isError": false
                        }),
                    ))
                }
                Err(err) => {
                    log_mcp_call(db, &conn, tool_name, "ERROR").await;
                    Ok(JsonRpcResponse::err(rpc.id, -32000, err.message))
                }
            }
        }
        other => Ok(JsonRpcResponse::err(
            rpc.id,
            -32601,
            format!("Method not found: {other}"),
        )),
    }
}

async fn log_mcp_call(db: &D1Database, conn: &AuthenticatedMcpConn, tool_name: &str, status: &str) {
    let log_id = new_uuid_v7();
    let now = now_utc_rfc3339();
    if let Ok(stmt) = db
        .prepare(
            "INSERT INTO mcp_tool_audit_logs (id, connection_id, merchant_id, outlet_id, user_id, tool_name, status, duration_ms, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8)",
        )
        .bind(&[
            d1_str(&log_id),
            d1_str(&conn.id),
            d1_str(&conn.merchant_id),
            d1_str(&conn.outlet_id),
            d1_str(&conn.user_id),
            d1_str(tool_name),
            d1_str(status),
            d1_str(&now),
        ])
    {
        let _ = stmt.run().await;
    }
}

async fn execute_merchant_tool(
    db: &D1Database,
    claims: &SessionClaims,
    tool_name: &str,
    args: &serde_json::Value,
) -> Result<McpAnalyticalEnvelope, ApiFailure> {
    let now = now_utc_rfc3339();

    match tool_name {
        "get_sales_summary" | "get_today_sales" | "get_profit_summary" => {
            let rep = db::get_financial_report_summary(db, claims).await?;
            let avg_basket = if rep.sales_count > 0 {
                rep.net_revenue_idr / rep.sales_count
            } else {
                0
            };
            let data = if tool_name == "get_profit_summary" {
                serde_json::json!({
                    "net_revenue_idr": rep.net_revenue_idr,
                    "total_cogs_idr": rep.total_cogs_idr,
                    "gross_profit_idr": rep.gross_profit_idr,
                    "cash_balance_idr": rep.cash_balance_idr,
                    "inventory_value_idr": rep.inventory_value_idr,
                    "trial_balance_balanced": rep.trial_balance_balanced
                })
            } else {
                serde_json::json!({
                    "sales_count": rep.sales_count,
                    "refunded_count": rep.refunded_count,
                    "gross_sales_idr": rep.gross_sales_idr,
                    "returns_idr": rep.returns_idr,
                    "net_revenue_idr": rep.net_revenue_idr,
                    "average_transaction_idr": avg_basket,
                    "tax_collected_idr": rep.tax_collected_idr
                })
            };
            Ok(McpAnalyticalEnvelope::new(
                &claims.merchant_id,
                &claims.outlet_id,
                if tool_name == "get_today_sales" {
                    "today_wib"
                } else {
                    "all_confirmed"
                },
                now,
                rep.latest_outlet_seq,
                data,
                vec![],
            ))
        }
        "list_transactions" => {
            let limit = args
                .get("limit")
                .and_then(|v| v.as_u64())
                .unwrap_or(20)
                .min(50) as usize;
            let sales = db::list_sales(db, claims, None, limit as i64, None).await?;
            let latest_seq = sales.first().map(|s| s.outlet_seq).unwrap_or(0);
            Ok(McpAnalyticalEnvelope::new(
                &claims.merchant_id,
                &claims.outlet_id,
                "recent",
                now,
                latest_seq,
                serde_json::json!({ "transactions": sales }),
                vec![],
            ))
        }
        "get_transaction_details" => {
            let tx_id = args
                .get("transaction_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| ApiFailure::bad_request("transaction_id is required"))?;
            let found = db::list_sales(db, claims, None, 1, Some(tx_id))
                .await?
                .pop()
                .ok_or_else(|| {
                    ApiFailure::not_found("Transaction not found in authorized outlet")
                })?;
            let seq = found.outlet_seq;
            Ok(McpAnalyticalEnvelope::new(
                &claims.merchant_id,
                &claims.outlet_id,
                "single_transaction",
                now,
                seq,
                serde_json::to_value(found).unwrap_or_default(),
                vec![],
            ))
        }
        "get_top_selling_products" | "get_product_profitability" => {
            #[derive(Deserialize, Serialize)]
            struct TopRow {
                product_id: String,
                sku: String,
                product_name: String,
                total_qty_milli: i64,
                total_revenue_idr: i64,
                total_cogs_idr: i64,
                gross_profit_idr: i64,
            }
            let limit = args
                .get("limit")
                .and_then(|v| v.as_i64())
                .unwrap_or(10)
                .clamp(1, 25);
            let rows = db
                .prepare(
                    "SELECT i.product_id, i.sku, i.product_name, \
                            SUM(i.quantity_milli) AS total_qty_milli, \
                            SUM(i.line_total_idr) AS total_revenue_idr, \
                            SUM(i.line_cogs_idr) AS total_cogs_idr, \
                            SUM(i.line_total_idr - i.line_cogs_idr) AS gross_profit_idr \
                     FROM sales_transaction_items i \
                     JOIN sales_transactions t ON t.id = i.transaction_id \
                     WHERE t.merchant_id = ?1 AND t.outlet_id = ?2 AND t.status = 'COMPLETED' \
                     GROUP BY i.product_id, i.sku, i.product_name \
                     ORDER BY gross_profit_idr DESC LIMIT ?3",
                )
                .bind(&[
                    d1_str(&claims.merchant_id),
                    d1_str(&claims.outlet_id),
                    d1_i64(limit),
                ])?
                .all()
                .await?
                .results::<TopRow>()?;
            Ok(McpAnalyticalEnvelope::new(
                &claims.merchant_id,
                &claims.outlet_id,
                "all_confirmed",
                now,
                0,
                serde_json::json!({ "products": rows }),
                vec![],
            ))
        }
        "get_inventory_summary" | "list_low_stock_products" | "get_product_stock" => {
            let cat = db::list_catalog(db, claims).await?;
            let data = match tool_name {
                "list_low_stock_products" => {
                    let low: Vec<_> = cat
                        .products
                        .into_iter()
                        .filter(|p| p.stock_milli <= p.min_stock_milli)
                        .collect();
                    serde_json::json!({ "low_stock_products": low })
                }
                "get_product_stock" => {
                    let sku = args.get("sku").and_then(|v| v.as_str());
                    let pid = args.get("product_id").and_then(|v| v.as_str());
                    let found = cat
                        .products
                        .into_iter()
                        .find(|p| {
                            sku.map(|s| p.sku == s).unwrap_or(false)
                                || pid.map(|id| p.id == id).unwrap_or(false)
                        })
                        .ok_or_else(|| ApiFailure::not_found("Product not found"))?;
                    serde_json::to_value(found).unwrap_or_default()
                }
                _ => {
                    let total_skus = cat.products.len();
                    let low_stock_count = cat
                        .products
                        .iter()
                        .filter(|p| p.stock_milli <= p.min_stock_milli)
                        .count();
                    let out_of_stock_count =
                        cat.products.iter().filter(|p| p.stock_milli <= 0).count();
                    serde_json::json!({
                        "total_skus": total_skus,
                        "low_stock_count": low_stock_count,
                        "out_of_stock_count": out_of_stock_count,
                        "products": cat.products
                    })
                }
            };
            Ok(McpAnalyticalEnvelope::new(
                &claims.merchant_id,
                &claims.outlet_id,
                "current_snapshot",
                now,
                cat.latest_outlet_seq,
                data,
                vec![],
            ))
        }
        "get_stock_movements" => {
            let limit = args
                .get("limit")
                .and_then(|v| v.as_u64())
                .unwrap_or(20)
                .min(50) as usize;
            let mut movs = db::list_inventory_ledger(db, claims).await?;
            movs.truncate(limit);
            Ok(McpAnalyticalEnvelope::new(
                &claims.merchant_id,
                &claims.outlet_id,
                "recent_movements",
                now,
                0,
                serde_json::json!({ "movements": movs }),
                vec![],
            ))
        }
        "get_break_even_target" => {
            let input: BreakEvenInput = serde_json::from_value(args.clone())
                .map_err(|e| ApiFailure::bad_request(format!("Invalid BEP args: {e}")))?;
            let calc = calculate_break_even_target(&input)
                .map_err(|e| ApiFailure::bad_request(e.to_string()))?;
            Ok(McpAnalyticalEnvelope::new(
                &claims.merchant_id,
                &claims.outlet_id,
                "deterministic_calculator",
                now,
                0,
                serde_json::to_value(calc).unwrap_or_default(),
                vec![],
            ))
        }
        "list_outlets" => {
            #[derive(Deserialize, Serialize)]
            struct OutletRow {
                id: String,
                name: String,
                created_at: String,
            }
            let rows = db
                .prepare("SELECT id, name, created_at FROM outlets WHERE merchant_id = ?1")
                .bind(&[d1_str(&claims.merchant_id)])?
                .all()
                .await?
                .results::<OutletRow>()?;
            Ok(McpAnalyticalEnvelope::new(
                &claims.merchant_id,
                &claims.outlet_id,
                "current",
                now,
                0,
                serde_json::json!({ "outlets": rows }),
                vec![],
            ))
        }
        "list_risk_alerts" => {
            #[derive(Deserialize, Serialize)]
            struct RiskRow {
                id: String,
                severity: String,
                category: String,
                summary: String,
                reference_id: String,
                status: String,
                created_at: String,
            }
            let rows = db
                .prepare(
                    "SELECT id, severity, category, summary, reference_id, status, created_at \
                     FROM risk_incidents WHERE merchant_id = ?1 AND outlet_id = ?2 ORDER BY created_at DESC LIMIT 30",
                )
                .bind(&[d1_str(&claims.merchant_id), d1_str(&claims.outlet_id)])?
                .all()
                .await?
                .results::<RiskRow>()?;
            Ok(McpAnalyticalEnvelope::new(
                &claims.merchant_id,
                &claims.outlet_id,
                "current_alerts",
                now,
                0,
                serde_json::json!({
                    "alerts": rows,
                    "policy_note": "Indikator anomali bersifat objektif untuk tinjauan supervisor, bukan bukti pelanggaran."
                }),
                vec![],
            ))
        }
        "get_business_health_score" => {
            let rep = db::get_financial_report_summary(db, claims).await?;
            if rep.sales_count == 0 {
                return Ok(McpAnalyticalEnvelope::new(
                    &claims.merchant_id,
                    &claims.outlet_id,
                    "insufficient_data",
                    now,
                    rep.latest_outlet_seq,
                    serde_json::json!({
                        "status": "INSUFFICIENT_DATA",
                        "message": "Belum cukup transaksi terkonfirmasi untuk menghitung skor kesehatan bisnis."
                    }),
                    vec![],
                ));
            }
            let margin_pct = if rep.net_revenue_idr > 0 {
                (rep.gross_profit_idr * 100) / rep.net_revenue_idr
            } else {
                0
            };
            let financial_score = if rep.trial_balance_balanced { 100 } else { 0 };
            let inventory_score = if rep.inventory_ledger_reconciled {
                100
            } else {
                40
            };
            let margin_score = margin_pct.clamp(0, 100);
            let overall = (financial_score * 35 + inventory_score * 35 + margin_score * 30) / 100;
            Ok(McpAnalyticalEnvelope::new(
                &claims.merchant_id,
                &claims.outlet_id,
                "deterministic_v1",
                now,
                rep.latest_outlet_seq,
                serde_json::json!({
                    "status": "SCORED",
                    "overall_score": overall,
                    "formula": "35% Financial Reconciliation + 35% Inventory Integrity + 30% Gross Margin (%)",
                    "breakdown": {
                        "financial_integrity": financial_score,
                        "inventory_integrity": inventory_score,
                        "gross_margin_pct": margin_pct
                    }
                }),
                vec![],
            ))
        }
        "draft_purchase_order" => {
            let supplier = args
                .get("supplier_name")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| ApiFailure::bad_request("supplier_name is required"))?;
            let product_id = args
                .get("product_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| ApiFailure::bad_request("product_id is required"))?;
            let qty = args
                .get("quantity_units")
                .and_then(|v| v.as_i64())
                .filter(|q| *q > 0)
                .ok_or_else(|| ApiFailure::bad_request("quantity_units must be > 0"))?;
            let note = args.get("note").and_then(|v| v.as_str());

            // Verify product belongs strictly to this merchant outlet
            let cat = db::list_catalog(db, claims).await?;
            let prod = cat
                .products
                .into_iter()
                .find(|p| p.id == product_id)
                .ok_or_else(|| ApiFailure::not_found("Product not found in authorized outlet"))?;

            let draft_id = new_uuid_v7();
            db.prepare(
                "INSERT INTO purchase_order_drafts (id, merchant_id, outlet_id, product_id, supplier_name, quantity_units, status, created_by, source, note, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'DRAFT', ?7, 'MCP_DRAFT', ?8, ?9)",
            )
            .bind(&[
                d1_str(&draft_id),
                d1_str(&claims.merchant_id),
                d1_str(&claims.outlet_id),
                d1_str(&prod.id),
                d1_str(supplier),
                d1_i64(qty),
                d1_str(&claims.user_id),
                d1_opt_str(note),
                d1_str(&now),
            ])?
            .run()
            .await?;

            Ok(McpAnalyticalEnvelope::new(
                &claims.merchant_id,
                &claims.outlet_id,
                "draft_created",
                now,
                cat.latest_outlet_seq,
                serde_json::json!({
                    "draft_id": draft_id,
                    "status": "DRAFT",
                    "requires_human_approval": true,
                    "supplier_name": supplier,
                    "product_sku": prod.sku,
                    "quantity_units": qty
                }),
                vec!["Draf PO belum memengaruhi stok atau jurnal keuangan sampai disetujui oleh pemilik di Business OS.".into()],
            ))
        }
        other => Err(ApiFailure::bad_request(format!(
            "Unsupported tool: {other}"
        ))),
    }
}
