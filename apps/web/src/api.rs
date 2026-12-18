//! Typed browser HTTP API client for New System POS Cloud Edge Worker.
//! Clearly separates network/offline errors from authoritative server validation errors.

use gloo_net::http::Request;
use newsystem_pos_shared_types::{
    ApiErrorBody, ApproveCashierShift, AuthContextDto, CashierShift, CashierShiftDetail,
    CashierShiftList, CatalogResponse, CloseCashierShift, CreateGrowthTarget, CreateProductRequest,
    CreateStaffDeviceRequest, FinancialReportSummaryDto, ForgotPasswordRequest,
    ForgotPasswordResponse, GrowthProfile, GrowthTarget, InventoryMovementDto, JournalEntryDto,
    LoginRequest, OpenCashierShift, ProductDto, ProductStockSnapshot, PushCashSaleCommand,
    PushSaleResponse, RecordCashierMovement, RefundSaleRequest, RefundSaleResponse,
    RegisterMerchantRequest, ResetPasswordRequest, ResetPasswordResponse, SaleTransactionDto,
    StockAdjustmentRequest, SyncPullResponse,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum ApiError {
    NetworkOffline(String),
    Server {
        status: u16,
        code: String,
        message: String,
    },
    Decode(String),
}

impl ApiError {
    pub fn is_network(&self) -> bool {
        matches!(self, Self::NetworkOffline(_))
    }

    pub fn display_message(&self) -> String {
        match self {
            Self::NetworkOffline(_) => "Tidak dapat terhubung ke cloud (Mode Offline)".to_string(),
            Self::Server { message, .. } => message.clone(),
            Self::Decode(m) => format!("Kesalahan format respons: {m}"),
        }
    }
}

fn api_base() -> String {
    web_sys::window()
        .and_then(|w| w.location().origin().ok())
        .unwrap_or_default()
}

pub fn ws_url_for_token(token: &str) -> String {
    let origin = api_base();
    let ws_origin = if origin.starts_with("https://") {
        origin.replacen("https://", "wss://", 1)
    } else if origin.starts_with("http://") {
        origin.replacen("http://", "ws://", 1)
    } else {
        origin
    };
    format!("{ws_origin}/api/v1/realtime/ws?token={token}")
}

pub(crate) async fn send_json<Req: Serialize, Resp: DeserializeOwned>(
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<&Req>,
) -> Result<Resp, ApiError> {
    let url = format!("{}{}", api_base(), path);
    let mut builder = match method {
        "POST" => Request::post(&url),
        "PUT" => Request::put(&url),
        _ => Request::get(&url),
    };
    if let Some(tok) = token {
        builder = builder.header("Authorization", &format!("Bearer {tok}"));
    }
    let req = if let Some(b) = body {
        builder
            .json(b)
            .map_err(|e| ApiError::Decode(e.to_string()))?
    } else {
        builder
            .build()
            .map_err(|e| ApiError::Decode(e.to_string()))?
    };

    let resp = req
        .send()
        .await
        .map_err(|e| ApiError::NetworkOffline(e.to_string()))?;

    let status = resp.status();
    let text = resp
        .text()
        .await
        .map_err(|e| ApiError::NetworkOffline(e.to_string()))?;

    if status >= 200 && status < 300 {
        serde_json::from_str::<Resp>(&text).map_err(|e| ApiError::Decode(e.to_string()))
    } else if let Ok(err_body) = serde_json::from_str::<ApiErrorBody>(&text) {
        Err(ApiError::Server {
            status,
            code: err_body.code,
            message: err_body.message,
        })
    } else {
        Err(ApiError::Server {
            status,
            code: format!("HTTP_{status}"),
            message: text,
        })
    }
}

pub async fn register_merchant(req: &RegisterMerchantRequest) -> Result<AuthContextDto, ApiError> {
    send_json("POST", "/api/v1/auth/register", None, Some(req)).await
}

pub async fn login_user(req: &LoginRequest) -> Result<AuthContextDto, ApiError> {
    send_json("POST", "/api/v1/auth/login", None, Some(req)).await
}

pub async fn forgot_password(
    req: &ForgotPasswordRequest,
) -> Result<ForgotPasswordResponse, ApiError> {
    send_json("POST", "/api/v1/auth/forgot-password", None, Some(req)).await
}

pub async fn reset_password(req: &ResetPasswordRequest) -> Result<ResetPasswordResponse, ApiError> {
    send_json("POST", "/api/v1/auth/reset-password", None, Some(req)).await
}

pub async fn pair_staff_device(
    token: &str,
    req: &CreateStaffDeviceRequest,
) -> Result<AuthContextDto, ApiError> {
    send_json("POST", "/api/v1/auth/devices/pair", Some(token), Some(req)).await
}

pub async fn fetch_catalog(token: &str) -> Result<CatalogResponse, ApiError> {
    send_json::<(), CatalogResponse>("GET", "/api/v1/catalog/products", Some(token), None).await
}

#[derive(Deserialize)]
#[allow(dead_code)]
pub struct CreateProductResp {
    pub deduplicated: bool,
    pub product: ProductDto,
    pub outlet_seq: Option<i64>,
}

pub async fn create_product(
    token: &str,
    req: &CreateProductRequest,
) -> Result<CreateProductResp, ApiError> {
    send_json("POST", "/api/v1/catalog/products", Some(token), Some(req)).await
}

#[derive(Deserialize)]
#[allow(dead_code)]
pub struct AdjustStockResp {
    pub deduplicated: bool,
    pub stock: ProductStockSnapshot,
    pub outlet_seq: Option<i64>,
}

pub async fn adjust_stock(
    token: &str,
    req: &StockAdjustmentRequest,
) -> Result<AdjustStockResp, ApiError> {
    send_json("POST", "/api/v1/inventory/adjust", Some(token), Some(req)).await
}

pub async fn push_cash_sale(
    token: &str,
    cmd: &PushCashSaleCommand,
) -> Result<PushSaleResponse, ApiError> {
    send_json("POST", "/api/v1/sync/push", Some(token), Some(cmd)).await
}

pub async fn pull_sync_events(token: &str, after_seq: i64) -> Result<SyncPullResponse, ApiError> {
    let path = format!("/api/v1/sync/pull?after_seq={after_seq}&limit=100");
    send_json::<(), SyncPullResponse>("GET", &path, Some(token), None).await
}

pub async fn refund_sale(
    token: &str,
    sale_id: &str,
    req: &RefundSaleRequest,
) -> Result<RefundSaleResponse, ApiError> {
    let path = format!("/api/v1/sales/{sale_id}/refund");
    send_json("POST", &path, Some(token), Some(req)).await
}

#[derive(Deserialize)]
struct SalesListWrap {
    sales: Vec<SaleTransactionDto>,
}

pub async fn fetch_sales(token: &str) -> Result<Vec<SaleTransactionDto>, ApiError> {
    let wrap: SalesListWrap =
        send_json::<(), SalesListWrap>("GET", "/api/v1/sales", Some(token), None).await?;
    Ok(wrap.sales)
}

pub async fn fetch_report_summary(token: &str) -> Result<FinancialReportSummaryDto, ApiError> {
    send_json::<(), FinancialReportSummaryDto>("GET", "/api/v1/reports/summary", Some(token), None)
        .await
}

#[derive(Deserialize)]
struct LedgerWrap {
    movements: Vec<InventoryMovementDto>,
}

pub async fn fetch_inventory_ledger(token: &str) -> Result<Vec<InventoryMovementDto>, ApiError> {
    let wrap: LedgerWrap =
        send_json::<(), LedgerWrap>("GET", "/api/v1/inventory/ledger", Some(token), None).await?;
    Ok(wrap.movements)
}

#[derive(Deserialize)]
struct JournalsWrap {
    journals: Vec<JournalEntryDto>,
}

pub async fn fetch_journals(token: &str) -> Result<Vec<JournalEntryDto>, ApiError> {
    let wrap: JournalsWrap =
        send_json::<(), JournalsWrap>("GET", "/api/v1/finance/journals", Some(token), None).await?;
    Ok(wrap.journals)
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct McpConnectionItem {
    pub id: String,
    pub client_id: String,
    pub client_name: String,
    pub role: String,
    pub granted_scopes: Vec<String>,
    pub expires_at: String,
    pub revoked_at: Option<String>,
    pub call_count: i64,
    pub daily_limit: i64,
    pub last_used_at: Option<String>,
}

#[derive(Deserialize)]
struct McpConnsWrap {
    connections: Vec<McpConnectionItem>,
}

pub async fn fetch_mcp_connections(token: &str) -> Result<Vec<McpConnectionItem>, ApiError> {
    let wrap: McpConnsWrap =
        send_json::<(), McpConnsWrap>("GET", "/api/v1/mcp/connections", Some(token), None).await?;
    Ok(wrap.connections)
}

pub async fn revoke_mcp_connection(token: &str, connection_id: &str) -> Result<(), ApiError> {
    let path = format!("/api/v1/mcp/connections/{connection_id}/revoke");
    let _: serde_json::Value =
        send_json::<(), serde_json::Value>("POST", &path, Some(token), None).await?;
    Ok(())
}

#[derive(Serialize)]
struct DataPrefReq {
    analytics_opt_in: bool,
    ai_assistant_opt_in: bool,
}

pub async fn update_data_preferences(
    token: &str,
    analytics_opt_in: bool,
    ai_assistant_opt_in: bool,
) -> Result<serde_json::Value, ApiError> {
    let url = format!("{}/api/v1/merchants/data-preferences", api_base());
    let req = Request::put(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .json(&DataPrefReq {
            analytics_opt_in,
            ai_assistant_opt_in,
        })
        .map_err(|e| ApiError::Decode(e.to_string()))?;
    let resp = req
        .send()
        .await
        .map_err(|e| ApiError::NetworkOffline(e.to_string()))?;
    let text = resp
        .text()
        .await
        .map_err(|e| ApiError::NetworkOffline(e.to_string()))?;
    serde_json::from_str(&text).map_err(|e| ApiError::Decode(e.to_string()))
}

fn cursor_path(path: &str, before: Option<&str>) -> String {
    match before {
        Some(value) => format!("{path}?before={}", js_sys::encode_uri_component(value)),
        None => path.to_owned(),
    }
}

pub async fn fetch_cashier_shifts(
    token: &str,
    before: Option<&str>,
) -> Result<CashierShiftList, ApiError> {
    let path = cursor_path("/api/v1/cashier/shifts", before);
    send_json::<(), _>("GET", &path, Some(token), None).await
}

pub async fn fetch_cashier_shift(
    token: &str,
    id: &str,
    before: Option<&str>,
) -> Result<CashierShiftDetail, ApiError> {
    let path = cursor_path(&format!("/api/v1/cashier/shifts/{id}"), before);
    send_json::<(), _>("GET", &path, Some(token), None).await
}

pub async fn open_cashier_shift(
    token: &str,
    input: &OpenCashierShift,
) -> Result<CashierShift, ApiError> {
    send_json("POST", "/api/v1/cashier/shifts", Some(token), Some(input)).await
}

pub async fn record_cashier_movement(
    token: &str,
    id: &str,
    input: &RecordCashierMovement,
) -> Result<CashierShift, ApiError> {
    send_json(
        "POST",
        &format!("/api/v1/cashier/shifts/{id}/movements"),
        Some(token),
        Some(input),
    )
    .await
}

pub async fn close_cashier_shift(
    token: &str,
    id: &str,
    input: &CloseCashierShift,
) -> Result<CashierShift, ApiError> {
    send_json(
        "POST",
        &format!("/api/v1/cashier/shifts/{id}/close"),
        Some(token),
        Some(input),
    )
    .await
}

pub async fn approve_cashier_shift(
    token: &str,
    id: &str,
    input: &ApproveCashierShift,
) -> Result<CashierShift, ApiError> {
    send_json(
        "POST",
        &format!("/api/v1/cashier/shifts/{id}/approve"),
        Some(token),
        Some(input),
    )
    .await
}

pub async fn stocktake_list(
    token: &str,
    before: Option<&str>,
) -> Result<newsystem_pos_shared_types::StocktakePage, ApiError> {
    let path = cursor_path("/api/v1/inventory/stocktakes", before);
    send_json::<(), _>("GET", &path, Some(token), None).await
}

pub async fn stocktake_detail(
    token: &str,
    id: &str,
) -> Result<newsystem_pos_shared_types::Stocktake, ApiError> {
    send_json::<(), _>(
        "GET",
        &format!("/api/v1/inventory/stocktakes/{id}"),
        Some(token),
        None,
    )
    .await
}

pub async fn start_stocktake(
    token: &str,
    input: &newsystem_pos_shared_types::StartStocktake,
) -> Result<newsystem_pos_shared_types::Stocktake, ApiError> {
    send_json(
        "POST",
        "/api/v1/inventory/stocktakes",
        Some(token),
        Some(input),
    )
    .await
}

pub async fn stocktake_command<Payload: Serialize>(
    token: &str,
    id: &str,
    action: &str,
    input: &Payload,
) -> Result<newsystem_pos_shared_types::Stocktake, ApiError> {
    send_json(
        "POST",
        &format!("/api/v1/inventory/stocktakes/{id}/{action}"),
        Some(token),
        Some(input),
    )
    .await
}

const SUPPLIER_PAYABLES: &str = "/api/v1/finance/supplier-payables";

pub async fn list_supplier_payables(
    token: &str,
    before: Option<&str>,
) -> Result<newsystem_pos_shared_types::SupplierPayablePage, ApiError> {
    send_json::<(), _>(
        "GET",
        &cursor_path(SUPPLIER_PAYABLES, before),
        Some(token),
        None,
    )
    .await
}

pub async fn supplier_payable(
    token: &str,
    id: &str,
    before: Option<&str>,
) -> Result<newsystem_pos_shared_types::SupplierPayableDetail, ApiError> {
    send_json::<(), _>(
        "GET",
        &cursor_path(&format!("{SUPPLIER_PAYABLES}/{id}"), before),
        Some(token),
        None,
    )
    .await
}

pub async fn record_supplier_payment(
    token: &str,
    id: &str,
    input: &newsystem_pos_shared_types::RecordSupplierPayment,
) -> Result<newsystem_pos_shared_types::SupplierPayableDetail, ApiError> {
    send_json(
        "POST",
        &format!("{SUPPLIER_PAYABLES}/{id}/payments"),
        Some(token),
        Some(input),
    )
    .await
}

pub async fn reverse_supplier_payment(
    token: &str,
    id: &str,
    payment: &str,
    input: &newsystem_pos_shared_types::ReverseSupplierPayment,
) -> Result<newsystem_pos_shared_types::SupplierPayableDetail, ApiError> {
    send_json(
        "POST",
        &format!("{SUPPLIER_PAYABLES}/{id}/payments/{payment}/reverse"),
        Some(token),
        Some(input),
    )
    .await
}

const EXPENSES: &str = "/api/v1/finance/expenses";

pub async fn list_expenses(
    token: &str,
    before: Option<&str>,
) -> Result<newsystem_pos_shared_types::ExpensePage, ApiError> {
    send_json::<(), _>("GET", &cursor_path(EXPENSES, before), Some(token), None).await
}

pub async fn create_expense(
    token: &str,
    input: &newsystem_pos_shared_types::CreateExpense,
) -> Result<newsystem_pos_shared_types::ExpenseEntry, ApiError> {
    send_json("POST", EXPENSES, Some(token), Some(input)).await
}

pub async fn reverse_expense(
    token: &str,
    id: &str,
    input: &newsystem_pos_shared_types::ReverseExpense,
) -> Result<newsystem_pos_shared_types::ExpenseEntry, ApiError> {
    send_json(
        "POST",
        &format!("{EXPENSES}/{id}/reverse"),
        Some(token),
        Some(input),
    )
    .await
}

pub async fn period_finance(
    token: &str,
    from: &str,
    through: &str,
) -> Result<newsystem_pos_shared_types::PeriodFinanceSummary, ApiError> {
    let path = format!(
        "/api/v1/finance/period-summary?from={}&through={}",
        js_sys::encode_uri_component(from),
        js_sys::encode_uri_component(through)
    );
    send_json::<(), _>("GET", &path, Some(token), None).await
}

const PURCHASES: &str = "/api/v1/inventory/purchases";

pub async fn purchase_orders(
    token: &str,
    before: Option<&str>,
    by_due_date: bool,
) -> Result<newsystem_pos_shared_types::PurchasePage, ApiError> {
    let mut path = cursor_path(PURCHASES, before);
    if by_due_date {
        path.push_str(if before.is_some() {
            "&sort=due_on"
        } else {
            "?sort=due_on"
        });
    }
    send_json::<(), _>("GET", &path, Some(token), None).await
}

pub async fn get_purchase(
    token: &str,
    id: &str,
) -> Result<newsystem_pos_shared_types::PurchaseOrder, ApiError> {
    send_json::<(), _>("GET", &format!("{PURCHASES}/{id}"), Some(token), None).await
}

pub async fn create_purchase(
    token: &str,
    input: &newsystem_pos_shared_types::CreatePurchase,
) -> Result<newsystem_pos_shared_types::PurchaseOrder, ApiError> {
    send_json("POST", PURCHASES, Some(token), Some(input)).await
}

pub async fn purchase_command<T: Serialize>(
    token: &str,
    id: &str,
    action: &str,
    input: &T,
) -> Result<newsystem_pos_shared_types::PurchaseOrder, ApiError> {
    send_json(
        "POST",
        &format!("{PURCHASES}/{id}/{action}"),
        Some(token),
        Some(input),
    )
    .await
}

pub async fn list_suppliers(
    token: &str,
    query: &str,
    status: &str,
    after: Option<&str>,
) -> Result<newsystem_pos_shared_types::SupplierPage, ApiError> {
    let mut path = format!(
        "/api/v1/inventory/suppliers?status={}&q={}",
        js_sys::encode_uri_component(status),
        js_sys::encode_uri_component(query)
    );
    if let Some(code) = after {
        path.push_str(&format!(
            "&after_code={}",
            js_sys::encode_uri_component(code)
        ));
    }
    send_json::<(), _>("GET", &path, Some(token), None).await
}

pub async fn get_supplier(
    token: &str,
    id: &str,
) -> Result<newsystem_pos_shared_types::Supplier, ApiError> {
    send_json::<(), _>(
        "GET",
        &format!("/api/v1/inventory/suppliers/{id}"),
        Some(token),
        None,
    )
    .await
}

pub async fn create_supplier(
    token: &str,
    input: &newsystem_pos_shared_types::CreateSupplier,
) -> Result<newsystem_pos_shared_types::Supplier, ApiError> {
    send_json(
        "POST",
        "/api/v1/inventory/suppliers",
        Some(token),
        Some(input),
    )
    .await
}

pub async fn update_supplier(
    token: &str,
    id: &str,
    input: &newsystem_pos_shared_types::UpdateSupplier,
) -> Result<newsystem_pos_shared_types::Supplier, ApiError> {
    send_json(
        "PUT",
        &format!("/api/v1/inventory/suppliers/{id}"),
        Some(token),
        Some(input),
    )
    .await
}

pub async fn growth_profile(token: &str) -> Result<GrowthProfile, ApiError> {
    send_json::<(), _>("GET", "/api/v1/growth/profile", Some(token), None).await
}

pub async fn create_growth_target(
    token: &str,
    request: &CreateGrowthTarget,
) -> Result<GrowthTarget, ApiError> {
    send_json("POST", "/api/v1/growth/targets", Some(token), Some(request)).await
}

pub async fn archive_growth_target(token: &str, id: &str) -> Result<(), ApiError> {
    let path = format!("/api/v1/growth/targets/{id}/archive");
    send_json::<(), serde_json::Value>("POST", &path, Some(token), None).await?;
    Ok(())
}

pub(crate) async fn record_signup_start() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let navigator = window.navigator();
    let privacy =
        |name| js_sys::Reflect::get(&navigator, &wasm_bindgen::JsValue::from_str(name)).ok();
    if privacy("globalPrivacyControl").and_then(|value| value.as_bool()) == Some(true)
        || privacy("doNotTrack")
            .and_then(|value| value.as_string())
            .as_deref()
            == Some("1")
    {
        return;
    }
    if let Ok(request) = gloo_net::http::Request::post("/api/v1/public/journey-events")
        .header("Content-Type", "application/json")
        .body(r#"{"event":"signup_started"}"#)
    {
        let _ = request.send().await;
    }
}

pub async fn inactive_products(token: &str) -> Result<CatalogResponse, ApiError> {
    send_json::<(), CatalogResponse>("GET", "/api/v1/catalog/inactive", Some(token), None).await
}
pub async fn change_product(
    token: &str,
    req: &newsystem_pos_shared_types::ProductChange,
) -> Result<bool, ApiError> {
    send_json("POST", "/api/v1/catalog/change", Some(token), Some(req)).await
}
