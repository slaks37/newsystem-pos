//! Native Rust SDK for the New System POS merchant API v1.
use std::{
    env,
    time::{Duration, SystemTime},
};

pub use newsystem_pos_shared_types::{
    ApproveCashierShift, CashierEntryKind, CashierMovementKind, CashierShift, CashierShiftDetail,
    CashierShiftList, CatalogResponse, CloseCashierShift, CreateProductRequest,
    FinancialReportSummaryDto, InventoryMovementDto, JournalEntryDto, OpenCashierShift, ProductDto,
    ProductStockSnapshot, RecordCashierMovement, SaleTransactionDto,
};
pub use newsystem_pos_shared_types::{
    BankTender, PaymentMethod, PaymentVerificationState, PushCashSaleCommand, PushSaleResponse,
    RefundSaleRequest, RefundSaleResponse, SaleLineInputDto,
};
pub use newsystem_pos_shared_types::{
    CreateExpense, ExpenseCategory, ExpenseDetails, ExpenseEntry, ExpenseFunding, ExpensePage,
    PeriodFinanceSummary, ReverseExpense,
};
pub use newsystem_pos_shared_types::{
    CreateGrowthTarget, FirstSaleAchievement, GrowthProfile, GrowthTarget, GrowthTargetArchive,
};
pub use newsystem_pos_shared_types::{
    CreatePurchase, CreateSupplier, PurchaseLine, PurchaseLineInput, PurchaseOrder, PurchasePage,
    PurchaseStatus, PurchaseSummary, ReceivePurchase, Supplier, SupplierContact, SupplierPage,
    UpdatePurchaseStatus, UpdateSupplier,
};
pub use newsystem_pos_shared_types::{
    FinalizeStocktake, SaveStocktake, StartStocktake, Stocktake, StocktakeCount, StocktakeLine,
    StocktakePage, StocktakeStatus, StocktakeSummary,
};
pub use newsystem_pos_shared_types::{
    RecordSupplierPayment, ReverseSupplierPayment, SupplierPayable, SupplierPayableDetail,
    SupplierPayablePage, SupplierPayment,
};
use reqwest::{header, redirect, Method, Url};
use serde::{de::DeserializeOwned, Deserialize};
use thiserror::Error;

pub struct ClientOptions {
    pub base_url: String,
    pub access_token: Option<String>,
    pub timeout: Duration,
    pub max_retries: u32,
    pub max_retry_delay: Duration,
}

impl Default for ClientOptions {
    fn default() -> Self {
        Self {
            base_url: "https://pos.newsystem.space".into(),
            access_token: None,
            timeout: Duration::from_secs(10),
            max_retries: 2,
            max_retry_delay: Duration::from_secs(2),
        }
    }
}

impl ClientOptions {
    pub fn from_env() -> Self {
        let base = Self::default();
        Self {
            base_url: env::var("NEWSYSTEM_POS_BASE_URL").unwrap_or(base.base_url),
            access_token: env::var("NEWSYSTEM_POS_TOKEN").ok(),
            ..base
        }
    }
}

pub struct ApiResponse<T> {
    pub data: T,
    pub request_id: Option<String>,
}

#[derive(Error, Debug)]
pub enum Error {
    #[error("invalid POS client configuration or query")]
    Configuration,
    #[error("POS API request failed or timed out")]
    Transport,
    #[error("POS API returned invalid JSON")]
    Decode { request_id: Option<String> },
    #[error("POS API returned HTTP {status} ({code}): {message}")]
    Http {
        status: u16,
        code: String,
        message: String,
        request_id: Option<String>,
        retry_after: Option<Duration>,
    },
}

#[derive(Deserialize)]
pub struct CreateProductResponse {
    pub deduplicated: bool,
    pub product: ProductDto,
    pub outlet_seq: Option<i64>,
}

#[derive(Deserialize)]
pub struct SalesPage {
    pub sales: Vec<SaleTransactionDto>,
    pub next_before_seq: Option<i64>,
}

#[derive(Deserialize)]
pub struct InventorySummary {
    pub merchant_id: String,
    pub outlet_id: String,
    pub generated_at: String,
    pub counts: InventoryCounts,
}

#[derive(Deserialize)]
pub struct InventoryCounts {
    pub active_products: u64,
    pub low_stock_products: u64,
    pub negative_stock_products: u64,
}

#[derive(Deserialize)]
pub struct StockMovements {
    pub movements: Vec<InventoryMovementDto>,
}

#[derive(Deserialize)]
pub struct FinancialJournals {
    pub journals: Vec<JournalEntryDto>,
}

#[derive(Deserialize)]
pub struct IntegrationToken {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: String,
    pub expires_in: u64,
    pub scope: String,
}

pub struct PosClient {
    base: Url,
    http: reqwest::Client,
    access_token: Option<String>,
    max_retries: u32,
    max_retry_delay: Duration,
}

impl PosClient {
    pub fn new(options: ClientOptions) -> Result<Self, Error> {
        Self::with_http_builder(options, reqwest::Client::builder())
    }

    /// Allows TLS or HTTP client customization while preserving SDK timeouts and redirect policy.
    pub fn with_http_builder(
        options: ClientOptions,
        builder: reqwest::ClientBuilder,
    ) -> Result<Self, Error> {
        let base = Url::parse(&options.base_url).map_err(|_| Error::Configuration)?;
        let local = matches!(base.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
        if base.host_str().is_none()
            || !base.username().is_empty()
            || base.password().is_some()
            || base.query().is_some()
            || base.fragment().is_some()
            || !(base.scheme() == "https" || local && base.scheme() == "http")
            || options.timeout.is_zero()
            || options.max_retries > 5
            || options.max_retry_delay > Duration::from_secs(60)
        {
            return Err(Error::Configuration);
        }
        let http = builder
            .timeout(options.timeout)
            .redirect(redirect::Policy::none())
            .build()
            .map_err(|_| Error::Configuration)?;

        Ok(Self {
            base,
            http,
            access_token: options.access_token,
            max_retries: options.max_retries,
            max_retry_delay: options.max_retry_delay,
        })
    }

    pub fn set_access_token(&mut self, token: Option<String>) {
        self.access_token = token;
    }

    pub async fn list_products(&self) -> Result<ApiResponse<CatalogResponse>, Error> {
        self.get("/api/v1/catalog/products").await
    }

    pub async fn create_product(
        &self,
        input: &CreateProductRequest,
    ) -> Result<ApiResponse<CreateProductResponse>, Error> {
        if input.idempotency_key.trim().is_empty() {
            return Err(Error::Configuration);
        }
        let request = self
            .builder(Method::POST, self.url("/api/v1/catalog/products")?, true)
            .json(input);
        self.send(request, true).await
    }

    pub async fn list_transactions(
        &self,
        before_seq: Option<i64>,
        limit: Option<u8>,
    ) -> Result<ApiResponse<SalesPage>, Error> {
        let mut url = self.url("/api/v1/sales")?;
        if let Some(seq) = before_seq {
            if seq < 1 {
                return Err(Error::Configuration);
            }
            url.query_pairs_mut()
                .append_pair("before_seq", &seq.to_string());
        }
        if let Some(limit) = limit {
            if !(1..=100).contains(&limit) {
                return Err(Error::Configuration);
            }
            url.query_pairs_mut()
                .append_pair("limit", &limit.to_string());
        }
        self.send(self.builder(Method::GET, url, true), true).await
    }

    pub async fn get_transaction_details(
        &self,
        sale_id: &str,
    ) -> Result<ApiResponse<SaleTransactionDto>, Error> {
        self.get_by_id("/api/v1/sales/", sale_id).await
    }

    /// Lists shifts visible to the signed-in cashier or outlet supervisor.
    pub async fn list_cashier_shifts(
        &self,
        before: Option<&str>,
    ) -> Result<ApiResponse<CashierShiftList>, Error> {
        let url = self.shift_url(None, None, before)?;
        self.send(self.builder(Method::GET, url, true), true).await
    }

    pub async fn get_cashier_shift(
        &self,
        id: &str,
        before: Option<&str>,
    ) -> Result<ApiResponse<CashierShiftDetail>, Error> {
        let url = self.shift_url(Some(id), None, before)?;
        self.send(self.builder(Method::GET, url, true), true).await
    }

    pub async fn open_cashier_shift(
        &self,
        input: &OpenCashierShift,
    ) -> Result<ApiResponse<CashierShift>, Error> {
        let url = self.shift_url(None, None, None)?;
        self.shift_command(url, &input.idempotency_key, input).await
    }

    pub async fn record_cashier_movement(
        &self,
        id: &str,
        input: &RecordCashierMovement,
    ) -> Result<ApiResponse<CashierShift>, Error> {
        let url = self.shift_url(Some(id), Some("movements"), None)?;
        self.shift_command(url, &input.idempotency_key, input).await
    }

    pub async fn close_cashier_shift(
        &self,
        id: &str,
        input: &CloseCashierShift,
    ) -> Result<ApiResponse<CashierShift>, Error> {
        let url = self.shift_url(Some(id), Some("close"), None)?;
        self.shift_command(url, &input.idempotency_key, input).await
    }

    pub async fn approve_cashier_shift(
        &self,
        id: &str,
        input: &ApproveCashierShift,
    ) -> Result<ApiResponse<CashierShift>, Error> {
        let url = self.shift_url(Some(id), Some("approve"), None)?;
        self.shift_command(url, &input.idempotency_key, input).await
    }

    fn shift_url(
        &self,
        id: Option<&str>,
        action: Option<&str>,
        before: Option<&str>,
    ) -> Result<Url, Error> {
        let mut url = self.url("/api/v1/cashier/shifts")?;
        if let Some(id) = id {
            let mut segments = url.path_segments_mut().map_err(|_| Error::Configuration)?;
            segments.push(id);
            if let Some(action) = action {
                segments.push(action);
            }
        }
        if let Some(before) = before {
            url.query_pairs_mut().append_pair("before", before);
        }
        Ok(url)
    }

    async fn shift_command(
        &self,
        url: Url,
        idempotency_key: &str,
        input: &impl serde::Serialize,
    ) -> Result<ApiResponse<CashierShift>, Error> {
        if idempotency_key.trim().is_empty() {
            return Err(Error::Configuration);
        }
        self.send(self.builder(Method::POST, url, true).json(input), true)
            .await
    }

    pub async fn list_stocktakes(
        &self,
        before: Option<&str>,
    ) -> Result<ApiResponse<StocktakePage>, Error> {
        let mut url = self.url("/api/v1/inventory/stocktakes")?;
        if let Some(cursor) = before {
            url.query_pairs_mut().append_pair("before", cursor);
        }
        self.send(self.builder(Method::GET, url, true), true).await
    }

    pub async fn get_stocktake(&self, id: &str) -> Result<ApiResponse<Stocktake>, Error> {
        self.get_by_id("/api/v1/inventory/stocktakes/", id).await
    }

    pub async fn start_stocktake(
        &self,
        input: &StartStocktake,
    ) -> Result<ApiResponse<Stocktake>, Error> {
        self.idempotent_post(
            "/api/v1/inventory/stocktakes",
            None,
            &input.idempotency_key,
            input,
        )
        .await
    }

    pub async fn save_stocktake(
        &self,
        id: &str,
        input: &SaveStocktake,
    ) -> Result<ApiResponse<Stocktake>, Error> {
        self.idempotent_post(
            "/api/v1/inventory/stocktakes",
            Some((id, "counts")),
            &input.idempotency_key,
            input,
        )
        .await
    }

    pub async fn apply_stocktake(
        &self,
        id: &str,
        input: &FinalizeStocktake,
    ) -> Result<ApiResponse<Stocktake>, Error> {
        self.idempotent_post(
            "/api/v1/inventory/stocktakes",
            Some((id, "apply")),
            &input.idempotency_key,
            input,
        )
        .await
    }

    pub async fn cancel_stocktake(
        &self,
        id: &str,
        input: &FinalizeStocktake,
    ) -> Result<ApiResponse<Stocktake>, Error> {
        self.idempotent_post(
            "/api/v1/inventory/stocktakes",
            Some((id, "cancel")),
            &input.idempotency_key,
            input,
        )
        .await
    }

    async fn idempotent_post<T: DeserializeOwned>(
        &self,
        path: &str,
        location: Option<(&str, &str)>,
        key: &str,
        input: &impl serde::Serialize,
    ) -> Result<ApiResponse<T>, Error> {
        if key.trim().is_empty() {
            return Err(Error::Configuration);
        }
        let mut url = self.url(path)?;
        if let Some((id, action)) = location {
            url.path_segments_mut()
                .map_err(|_| Error::Configuration)?
                .push(id)
                .push(action);
        }
        self.send(self.builder(Method::POST, url, true).json(input), true)
            .await
    }

    pub async fn commit_cash_sale(
        &self,
        input: &PushCashSaleCommand,
    ) -> Result<ApiResponse<PushSaleResponse>, Error> {
        self.idempotent_post("/api/v1/sync/push", None, &input.idempotency_key, input)
            .await
    }

    pub async fn refund_sale(
        &self,
        id: &str,
        input: &RefundSaleRequest,
    ) -> Result<ApiResponse<RefundSaleResponse>, Error> {
        self.idempotent_post(
            "/api/v1/sales",
            Some((id, "refund")),
            &input.idempotency_key,
            input,
        )
        .await
    }

    pub async fn list_supplier_payables(
        &self,
        before: Option<&str>,
    ) -> Result<ApiResponse<SupplierPayablePage>, Error> {
        let mut url = self.url("/api/v1/finance/supplier-payables")?;
        if let Some(cursor) = before {
            url.query_pairs_mut().append_pair("before", cursor);
        }
        self.send(self.builder(Method::GET, url, true), true).await
    }

    pub async fn get_supplier_payable(
        &self,
        id: &str,
        before: Option<&str>,
    ) -> Result<ApiResponse<SupplierPayableDetail>, Error> {
        let mut url = self.url("/api/v1/finance/supplier-payables")?;
        url.path_segments_mut()
            .map_err(|_| Error::Configuration)?
            .push(id);
        if let Some(cursor) = before {
            url.query_pairs_mut().append_pair("before", cursor);
        }
        self.send(self.builder(Method::GET, url, true), true).await
    }

    pub async fn record_supplier_payment(
        &self,
        id: &str,
        input: &RecordSupplierPayment,
    ) -> Result<ApiResponse<SupplierPayableDetail>, Error> {
        self.idempotent_post(
            "/api/v1/finance/supplier-payables",
            Some((id, "payments")),
            &input.idempotency_key,
            input,
        )
        .await
    }

    pub async fn reverse_supplier_payment(
        &self,
        id: &str,
        payment_id: &str,
        input: &ReverseSupplierPayment,
    ) -> Result<ApiResponse<SupplierPayableDetail>, Error> {
        if input.idempotency_key.trim().is_empty() {
            return Err(Error::Configuration);
        }
        let mut url = self.url("/api/v1/finance/supplier-payables")?;
        url.path_segments_mut()
            .map_err(|_| Error::Configuration)?
            .extend([id, "payments", payment_id, "reverse"]);
        self.send(self.builder(Method::POST, url, true).json(input), true)
            .await
    }

    pub async fn list_expenses(
        &self,
        before: Option<&str>,
    ) -> Result<ApiResponse<ExpensePage>, Error> {
        let mut url = self.url("/api/v1/finance/expenses")?;
        if let Some(cursor) = before {
            url.query_pairs_mut().append_pair("before", cursor);
        }
        self.send(self.builder(Method::GET, url, true), true).await
    }

    pub async fn get_expense(&self, id: &str) -> Result<ApiResponse<ExpenseEntry>, Error> {
        self.get_by_id("/api/v1/finance/expenses/", id).await
    }

    pub async fn create_expense(
        &self,
        input: &CreateExpense,
    ) -> Result<ApiResponse<ExpenseEntry>, Error> {
        self.idempotent_post(
            "/api/v1/finance/expenses",
            None,
            &input.idempotency_key,
            input,
        )
        .await
    }

    pub async fn reverse_expense(
        &self,
        id: &str,
        input: &ReverseExpense,
    ) -> Result<ApiResponse<ExpenseEntry>, Error> {
        self.idempotent_post(
            "/api/v1/finance/expenses",
            Some((id, "reverse")),
            &input.idempotency_key,
            input,
        )
        .await
    }

    pub async fn get_period_finance(
        &self,
        from: &str,
        through: &str,
    ) -> Result<ApiResponse<PeriodFinanceSummary>, Error> {
        let mut url = self.url("/api/v1/finance/period-summary")?;
        url.query_pairs_mut()
            .append_pair("from", from)
            .append_pair("through", through);
        self.send(self.builder(Method::GET, url, true), true).await
    }

    pub async fn get_growth_profile(&self) -> Result<ApiResponse<GrowthProfile>, Error> {
        let url = self.url("/api/v1/growth/profile")?;
        self.send(self.builder(Method::GET, url, true), true).await
    }

    pub async fn create_growth_target(
        &self,
        input: &CreateGrowthTarget,
    ) -> Result<ApiResponse<GrowthTarget>, Error> {
        self.idempotent_post(
            "/api/v1/growth/targets",
            None,
            &input.idempotency_key,
            input,
        )
        .await
    }

    pub async fn archive_growth_target(
        &self,
        id: &str,
    ) -> Result<ApiResponse<GrowthTargetArchive>, Error> {
        self.idempotent_post("/api/v1/growth/targets", Some((id, "archive")), id, &())
            .await
    }

    pub async fn list_purchases(
        &self,
        before: Option<&str>,
    ) -> Result<ApiResponse<PurchasePage>, Error> {
        let mut url = self.url("/api/v1/inventory/purchases")?;
        if let Some(cursor) = before {
            url.query_pairs_mut().append_pair("before", cursor);
        }
        self.send(self.builder(Method::GET, url, true), true).await
    }

    pub async fn get_purchase(&self, id: &str) -> Result<ApiResponse<PurchaseOrder>, Error> {
        self.get_by_id("/api/v1/inventory/purchases/", id).await
    }

    pub async fn create_purchase(
        &self,
        input: &CreatePurchase,
    ) -> Result<ApiResponse<PurchaseOrder>, Error> {
        self.idempotent_post(
            "/api/v1/inventory/purchases",
            None,
            &input.idempotency_key,
            input,
        )
        .await
    }

    pub async fn approve_purchase(
        &self,
        id: &str,
        input: &UpdatePurchaseStatus,
    ) -> Result<ApiResponse<PurchaseOrder>, Error> {
        self.idempotent_post(
            "/api/v1/inventory/purchases",
            Some((id, "approve")),
            &input.idempotency_key,
            input,
        )
        .await
    }

    pub async fn cancel_purchase(
        &self,
        id: &str,
        input: &UpdatePurchaseStatus,
    ) -> Result<ApiResponse<PurchaseOrder>, Error> {
        self.idempotent_post(
            "/api/v1/inventory/purchases",
            Some((id, "cancel")),
            &input.idempotency_key,
            input,
        )
        .await
    }

    pub async fn receive_purchase(
        &self,
        id: &str,
        input: &ReceivePurchase,
    ) -> Result<ApiResponse<PurchaseOrder>, Error> {
        self.idempotent_post(
            "/api/v1/inventory/purchases",
            Some((id, "receive")),
            &input.expected.idempotency_key,
            input,
        )
        .await
    }

    pub async fn list_suppliers(
        &self,
        after_code: Option<&str>,
        query: Option<&str>,
        status: Option<&str>,
    ) -> Result<ApiResponse<SupplierPage>, Error> {
        let mut url = self.url("/api/v1/inventory/suppliers")?;
        for (key, value) in [("after_code", after_code), ("q", query), ("status", status)] {
            if let Some(value) = value {
                url.query_pairs_mut().append_pair(key, value);
            }
        }
        self.send(self.builder(Method::GET, url, true), true).await
    }

    pub async fn get_supplier(&self, id: &str) -> Result<ApiResponse<Supplier>, Error> {
        self.get_by_id("/api/v1/inventory/suppliers/", id).await
    }

    pub async fn create_supplier(
        &self,
        input: &CreateSupplier,
    ) -> Result<ApiResponse<Supplier>, Error> {
        if input.idempotency_key.trim().is_empty() {
            return Err(Error::Configuration);
        }
        let url = self.url("/api/v1/inventory/suppliers")?;
        self.send(self.builder(Method::POST, url, true).json(input), true)
            .await
    }

    pub async fn update_supplier(
        &self,
        id: &str,
        input: &UpdateSupplier,
    ) -> Result<ApiResponse<Supplier>, Error> {
        if input.idempotency_key.trim().is_empty() {
            return Err(Error::Configuration);
        }
        let mut url = self.url("/api/v1/inventory/suppliers")?;
        url.path_segments_mut()
            .map_err(|_| Error::Configuration)?
            .push(id);
        self.send(self.builder(Method::PUT, url, true).json(input), true)
            .await
    }

    pub async fn get_inventory_summary(&self) -> Result<ApiResponse<InventorySummary>, Error> {
        self.get("/api/v1/inventory/summary").await
    }

    pub async fn get_product_stock(
        &self,
        product_id: &str,
    ) -> Result<ApiResponse<ProductStockSnapshot>, Error> {
        self.get_by_id("/api/v1/inventory/products/", product_id)
            .await
    }

    pub async fn get_stock_movements(&self) -> Result<ApiResponse<StockMovements>, Error> {
        self.get("/api/v1/inventory/ledger").await
    }

    pub async fn get_sales_summary(&self) -> Result<ApiResponse<FinancialReportSummaryDto>, Error> {
        self.get("/api/v1/reports/summary").await
    }

    pub async fn get_profit_summary(
        &self,
    ) -> Result<ApiResponse<FinancialReportSummaryDto>, Error> {
        self.get_sales_summary().await
    }

    pub async fn list_financial_journals(&self) -> Result<ApiResponse<FinancialJournals>, Error> {
        self.get("/api/v1/finance/journals").await
    }

    pub async fn exchange_code(
        &self,
        client_id: &str,
        code: &str,
        redirect_uri: &str,
        code_verifier: &str,
    ) -> Result<ApiResponse<IntegrationToken>, Error> {
        self.exchange(&[
            ("grant_type", "authorization_code"),
            ("client_id", client_id),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("code_verifier", code_verifier),
        ])
        .await
    }

    pub async fn refresh_token(
        &self,
        client_id: &str,
        refresh_token: &str,
    ) -> Result<ApiResponse<IntegrationToken>, Error> {
        self.exchange(&[
            ("grant_type", "refresh_token"),
            ("client_id", client_id),
            ("refresh_token", refresh_token),
        ])
        .await
    }

    fn url(&self, path: &str) -> Result<Url, Error> {
        self.base.join(path).map_err(|_| Error::Configuration)
    }

    fn builder(&self, method: Method, url: Url, authenticated: bool) -> reqwest::RequestBuilder {
        let request = self
            .http
            .request(method, url)
            .header(header::ACCEPT, "application/json");
        match (&self.access_token, authenticated) {
            (Some(token), true) => request.bearer_auth(token),
            _ => request,
        }
    }

    async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<ApiResponse<T>, Error> {
        self.send(self.builder(Method::GET, self.url(path)?, true), true)
            .await
    }

    async fn get_by_id<T: DeserializeOwned>(
        &self,
        prefix: &str,
        id: &str,
    ) -> Result<ApiResponse<T>, Error> {
        if id.is_empty() || id == "." || id == ".." || id.contains('/') {
            return Err(Error::Configuration);
        }
        let mut url = self.url(prefix)?;
        url.path_segments_mut()
            .map_err(|_| Error::Configuration)?
            .pop_if_empty()
            .push(id);
        self.send(self.builder(Method::GET, url, true), true).await
    }

    async fn exchange(
        &self,
        form: &[(&str, &str)],
    ) -> Result<ApiResponse<IntegrationToken>, Error> {
        let request = self
            .builder(
                Method::POST,
                self.url("/api/v1/integrations/oauth/token")?,
                false,
            )
            .form(form);
        self.send(request, false).await
    }

    async fn send<T: DeserializeOwned>(
        &self,
        request: reqwest::RequestBuilder,
        replay_safe: bool,
    ) -> Result<ApiResponse<T>, Error> {
        let request = request.build().map_err(|_| Error::Configuration)?;
        for attempt in 0..=self.max_retries {
            let retry = replay_safe && attempt < self.max_retries;
            let response = match self
                .http
                .execute(request.try_clone().ok_or(Error::Configuration)?)
                .await
            {
                Ok(response) => response,
                Err(_) if retry => {
                    tokio::time::sleep(self.retry_delay(attempt)).await;
                    continue;
                }
                Err(_) => return Err(Error::Transport),
            };
            let status = response.status().as_u16();
            let request_id = response
                .headers()
                .get("x-request-id")
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned);
            if response.status().is_success() {
                let data = response.json().await.map_err(|_| Error::Decode {
                    request_id: request_id.clone(),
                })?;
                return Ok(ApiResponse { data, request_id });
            }
            let retry_after = response
                .headers()
                .get(header::RETRY_AFTER)
                .and_then(|value| value.to_str().ok())
                .and_then(parse_retry_after);
            if retry && matches!(status, 429 | 500 | 502 | 503 | 504) {
                let delay = retry_after.unwrap_or_else(|| self.retry_delay(attempt));
                if delay <= self.max_retry_delay {
                    drop(response);
                    tokio::time::sleep(delay).await;
                    continue;
                }
            }
            #[derive(Default, Deserialize)]
            struct Problem {
                code: Option<String>,
                message: Option<String>,
                error: Option<String>,
                error_description: Option<String>,
            }
            let problem: Problem = response.json().await.unwrap_or_default();
            return Err(Error::Http {
                status,
                code: problem
                    .code
                    .or(problem.error)
                    .unwrap_or_else(|| "HTTP_ERROR".into()),
                message: problem
                    .message
                    .or(problem.error_description)
                    .unwrap_or_else(|| "POS API returned an error".into()),
                request_id,
                retry_after,
            });
        }
        Err(Error::Transport)
    }

    fn retry_delay(&self, attempt: u32) -> Duration {
        let ceiling = (250_u64 << attempt).min(self.max_retry_delay.as_millis() as u64);
        let mut random = [0_u8; 8];
        if getrandom::fill(&mut random).is_err() {
            return Duration::from_millis(ceiling);
        }
        Duration::from_millis(u64::from_le_bytes(random) % (ceiling + 1))
    }
}

fn parse_retry_after(value: &str) -> Option<Duration> {
    if let Ok(seconds) = value.parse() {
        return Some(Duration::from_secs(seconds));
    }
    httpdate::parse_http_date(value)
        .ok()
        .map(|when| when.duration_since(SystemTime::now()).unwrap_or_default())
}
