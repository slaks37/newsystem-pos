//! Canonical shared types, fixed-point money/quantity arithmetic, RBAC roles,
//! sector configurations, and synchronization protocol DTOs for New System POS.

mod crm;
mod payments;
pub use payments::*;
mod expenses;
mod growth;
mod growth_business;
mod growth_operations;
mod growth_progression;
mod growth_score;
mod held_carts;
mod partnership;
mod payables;
mod purchases;
mod shifts;
mod stocktake;
mod suppliers;
pub use crm::*;
pub use expenses::*;
pub use growth::*;
pub use growth_business::*;
pub use growth_operations::*;
pub use growth_progression::*;
pub use growth_score::*;
pub use held_carts::*;
pub use partnership::*;
pub use payables::*;
pub use purchases::*;
pub use shifts::*;
pub use stocktake::*;
pub use suppliers::*;

use chrono::{DateTime, Utc};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// Generate a time-ordered UUIDv7 string (portable across Native, Browser WASM, and CF Workers WASM).
pub fn new_uuid_v7() -> String {
    Uuid::now_v7().to_string()
}

/// Authoritative UTC timestamp string (RFC 3339).
pub fn now_utc_rfc3339() -> String {
    Utc::now().to_rfc3339()
}

/// Exact fixed-point Indonesian Rupiah amount (integer minor units, zero IEEE-754 floats).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct MoneyIdr(pub i64);

#[derive(Debug, Error, PartialEq, Eq)]
pub enum MoneyError {
    #[error("monetary arithmetic overflow")]
    Overflow,
    #[error("negative monetary amount not allowed: {0}")]
    NegativeAmount(i64),
    #[error("invalid basis points rate: {0}")]
    InvalidBasisPoints(i32),
}

impl MoneyIdr {
    pub const ZERO: Self = Self(0);

    pub fn new(amount: i64) -> Self {
        Self(amount)
    }

    pub fn non_negative(amount: i64) -> Result<Self, MoneyError> {
        if amount < 0 {
            return Err(MoneyError::NegativeAmount(amount));
        }
        Ok(Self(amount))
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        self.0
            .checked_add(rhs.0)
            .map(Self)
            .ok_or(MoneyError::Overflow)
    }

    pub fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        self.0
            .checked_sub(rhs.0)
            .map(Self)
            .ok_or(MoneyError::Overflow)
    }

    /// Compute `round_half_away_from_zero(self * bps / 10_000)` using exact `Decimal`.
    pub fn apply_bps(self, bps: i32) -> Result<Self, MoneyError> {
        if !(0..=10_000).contains(&bps) {
            return Err(MoneyError::InvalidBasisPoints(bps));
        }
        let amount = Decimal::from(self.0);
        let rate = Decimal::from(bps) / Decimal::from(10_000);
        let rounded = (amount * rate)
            .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
            .to_i64()
            .ok_or(MoneyError::Overflow)?;
        Ok(Self(rounded))
    }

    /// Format as Indonesian Rupiah (e.g. `Rp12.500` or `-Rp5.000`).
    pub fn format_idr(self) -> String {
        let neg = self.0 < 0;
        let abs_val = self.0.unsigned_abs();
        let digits = abs_val.to_string();
        let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 4);
        if neg {
            out.push('-');
        }
        out.push_str("Rp");
        let len = digits.len();
        for (i, ch) in digits.chars().enumerate() {
            if i > 0 && (len - i) % 3 == 0 {
                out.push('.');
            }
            out.push(ch);
        }
        out
    }
}

/// Exact fixed-point quantity in milli-units (`1_000 == 1.000` unit, `250 == 0.250` kg).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct QuantityMilli(pub i64);

impl QuantityMilli {
    pub const ZERO: Self = Self(0);
    pub const ONE: Self = Self(1_000);

    pub fn from_whole(units: i64) -> Result<Self, MoneyError> {
        units
            .checked_mul(1_000)
            .map(Self)
            .ok_or(MoneyError::Overflow)
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        self.0
            .checked_add(rhs.0)
            .map(Self)
            .ok_or(MoneyError::Overflow)
    }

    pub fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        self.0
            .checked_sub(rhs.0)
            .map(Self)
            .ok_or(MoneyError::Overflow)
    }

    /// Multiply quantity (milli-units) by unit price (IDR) using exact `Decimal`.
    pub fn line_total(self, unit_price: MoneyIdr) -> Result<MoneyIdr, MoneyError> {
        let qty = Decimal::new(self.0, 3);
        let price = Decimal::from(unit_price.0);
        let rounded = qty
            .checked_mul(price)
            .ok_or(MoneyError::Overflow)?
            .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
            .to_i64()
            .ok_or(MoneyError::Overflow)?;
        Ok(MoneyIdr(rounded))
    }

    pub fn format_display(self) -> String {
        if self.0 % 1_000 == 0 {
            format!("{}", self.0 / 1_000)
        } else {
            let neg = self.0 < 0;
            let abs = self.0.unsigned_abs();
            let whole = abs / 1_000;
            let frac = format!("{:03}", abs % 1_000);
            let trimmed = frac.trim_end_matches('0');
            if neg {
                format!("-{whole},{trimmed}")
            } else {
                format!("{whole},{trimmed}")
            }
        }
    }
}

/// Business profiles for Indonesian UMKM.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SectorCode {
    FoodBeverage,
    Retail,
    Minimarket,
    Laundry,
    Carwash,
    Salon,
}

impl SectorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FoodBeverage => "food_beverage",
            Self::Retail => "retail",
            Self::Minimarket => "minimarket",
            Self::Laundry => "laundry",
            Self::Carwash => "carwash",
            Self::Salon => "salon",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "food_beverage" | "fnb" => Some(Self::FoodBeverage),
            "retail" => Some(Self::Retail),
            "minimarket" => Some(Self::Minimarket),
            "laundry" => Some(Self::Laundry),
            "carwash" => Some(Self::Carwash),
            "salon" | "barbershop" => Some(Self::Salon),
            _ => None,
        }
    }

    pub fn profile(self) -> SectorProfile {
        match self {
            Self::FoodBeverage => SectorProfile {
                code: self,
                label_id: "Kuliner & F&B (Kafe / Restoran / Warung)",
                label_en: "Food & Beverage",
                item_term_id: "Menu",
                item_term_en: "Menu Item",
                default_unit: "porsi",
                enabled_modules: vec![
                    "pos",
                    "inventory",
                    "finance",
                    "tables_kds_roadmap",
                    "recipes_hpp",
                ],
            },
            Self::Retail | Self::Minimarket => SectorProfile {
                code: self,
                label_id: if self == Self::Minimarket {
                    "Minimarket"
                } else {
                    "Retail Umum"
                },
                label_en: if self == Self::Minimarket {
                    "Minimarket"
                } else {
                    "General Retail"
                },
                item_term_id: "Produk",
                item_term_en: "Product",
                default_unit: "pcs",
                enabled_modules: vec![
                    "pos",
                    "barcode_fast_checkout",
                    "inventory",
                    "finance",
                    "procurement",
                ],
            },
            Self::Laundry => SectorProfile {
                code: self,
                label_id: "Laundry & Cuci Kiloan",
                label_en: "Laundry Services",
                item_term_id: "Layanan",
                item_term_en: "Service",
                default_unit: "kg",
                enabled_modules: vec![
                    "pos",
                    "laundry_tags_roadmap",
                    "inventory",
                    "finance",
                    "deposit_tracking",
                ],
            },
            Self::Carwash => SectorProfile {
                code: self,
                label_id: "Carwash & Auto Detailing",
                label_en: "Carwash & Detailing",
                item_term_id: "Paket Cuci",
                item_term_en: "Wash Package",
                default_unit: "unit",
                enabled_modules: vec![
                    "pos",
                    "service_bay_roadmap",
                    "inventory",
                    "finance",
                    "commissions",
                ],
            },
            Self::Salon => SectorProfile {
                code: self,
                label_id: "Barbershop & Salon",
                label_en: "Barbershop & Salon",
                item_term_id: "Layanan",
                item_term_en: "Treatment",
                default_unit: "sesi",
                enabled_modules: vec![
                    "pos",
                    "appointments_roadmap",
                    "inventory",
                    "finance",
                    "commissions",
                ],
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SectorProfile {
    pub code: SectorCode,
    pub label_id: &'static str,
    pub label_en: &'static str,
    pub item_term_id: &'static str,
    pub item_term_en: &'static str,
    pub default_unit: &'static str,
    pub enabled_modules: Vec<&'static str>,
}

/// RBAC roles enforced server-side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Owner,
    Admin,
    Finance,
    OutletManager,
    Supervisor,
    Cashier,
    Warehouse,
    Kitchen,
    ServiceStaff,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Admin => "admin",
            Self::Finance => "finance",
            Self::OutletManager => "outlet_manager",
            Self::Supervisor => "supervisor",
            Self::Cashier => "cashier",
            Self::Warehouse => "warehouse",
            Self::Kitchen => "kitchen",
            Self::ServiceStaff => "service_staff",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "owner" => Some(Self::Owner),
            "admin" => Some(Self::Admin),
            "finance" => Some(Self::Finance),
            "outlet_manager" => Some(Self::OutletManager),
            "supervisor" => Some(Self::Supervisor),
            "cashier" => Some(Self::Cashier),
            "warehouse" => Some(Self::Warehouse),
            "kitchen" => Some(Self::Kitchen),
            "service_staff" => Some(Self::ServiceStaff),
            _ => None,
        }
    }

    pub fn has_permission(self, permission: Permission) -> bool {
        match self {
            Self::Owner | Self::Admin => true,
            Self::Finance => matches!(
                permission,
                Permission::CatalogRead
                    | Permission::SalesRead
                    | Permission::InventoryRead
                    | Permission::ReportsRead
                    | Permission::FinanceRead
                    | Permission::FinanceWrite
                    | Permission::AuditRead
            ),
            Self::OutletManager => matches!(
                permission,
                Permission::CatalogRead
                    | Permission::CatalogWrite
                    | Permission::SalesCreate
                    | Permission::SalesRead
                    | Permission::SalesRefund
                    | Permission::ManualBankPayment
                    | Permission::DiscountOverride
                    | Permission::PriceOverride
                    | Permission::InventoryRead
                    | Permission::InventoryAdjust
                    | Permission::ReportsRead
                    | Permission::DeviceManage
            ),
            Self::Supervisor => matches!(
                permission,
                Permission::CatalogRead
                    | Permission::SalesCreate
                    | Permission::SalesRead
                    | Permission::SalesRefund
                    | Permission::ManualBankPayment
                    | Permission::DiscountOverride
                    | Permission::InventoryRead
                    | Permission::ReportsRead
            ),
            Self::Cashier => matches!(
                permission,
                Permission::CatalogRead | Permission::SalesCreate | Permission::SalesRead
            ),
            Self::Warehouse => matches!(
                permission,
                Permission::CatalogRead | Permission::InventoryRead | Permission::InventoryAdjust
            ),
            Self::Kitchen | Self::ServiceStaff => matches!(permission, Permission::SalesRead),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Permission {
    CatalogRead,
    CatalogWrite,
    SalesCreate,
    SalesRead,
    SalesRefund,
    ManualBankPayment,
    DiscountOverride,
    PriceOverride,
    InventoryRead,
    InventoryAdjust,
    ReportsRead,
    FinanceRead,
    FinanceWrite,
    AuditRead,
    DeviceManage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OfflineTxState {
    Draft,
    LocallyCommitted,
    HubConfirmed,
    PendingCloudSync,
    Syncing,
    CloudConfirmed,
    ReconciliationRequired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PaymentMethod {
    Cash,
    Split,
    QrisDynamic,
    QrisStaticManual,
    BankTransfer,
    Card,
    EWallet,
    Credit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PaymentVerificationState {
    Pending,
    PaidVerified,
    ManuallyConfirmed,
    Failed,
    Expired,
    Refunded,
    Reconciled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum NegativeStockPolicy {
    AllowWithReconciliation,
    BlockWhenOnlineAllowOffline,
    StrictBlock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SyncOperatingMode {
    CloudConnected,
    LocalHub,
    Offline,
    Syncing,
    CapacityLimited,
}

// ============================================================================
// Wire DTOs shared across Frontend WASM, Worker API, and Integration Tests
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterMerchantRequest {
    pub merchant_name: String,
    pub outlet_name: String,
    pub sector: SectorCode,
    pub owner_name: String,
    pub email: String,
    pub password: String,
    pub device_name: String,
    #[serde(default = "default_timezone")]
    pub timezone: String,
}

fn default_timezone() -> String {
    "Asia/Jakarta".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
    pub device_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForgotPasswordRequest {
    pub email: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForgotPasswordResponse {
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dev_preview_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResetPasswordRequest {
    pub email: String,
    pub code: String,
    pub new_password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResetPasswordResponse {
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateStaffDeviceRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outlet_id: Option<String>,
    pub name: String,
    pub email: String,
    pub password: String,
    pub role: Role,
    pub device_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthContextDto {
    pub token: String,
    pub expires_at: String,
    pub offline_valid_until: String,
    pub merchant_id: String,
    pub merchant_name: String,
    pub outlet_id: String,
    pub outlet_name: String,
    pub sector: SectorCode,
    pub currency: String,
    pub timezone: String,
    pub user_id: String,
    pub user_name: String,
    pub role: Role,
    pub device_id: String,
    pub device_name: String,
    pub latest_outlet_seq: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductDto {
    #[serde(default)]
    pub has_photo: bool,
    #[serde(default)]
    pub is_service: bool,
    pub id: String,
    pub merchant_id: String,
    pub outlet_id: String,
    pub sku: String,
    pub barcode: Option<String>,
    pub name: String,
    pub category: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brand: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_code: Option<String>,
    pub unit: String,
    pub price_idr: i64,
    pub cost_idr: i64,
    pub stock_milli: i64,
    pub min_stock_milli: i64,
    pub active: bool,
    pub version: i64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateProductRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo_jpeg: Option<String>,
    #[serde(default)]
    pub is_service: bool,
    pub idempotency_key: String,
    pub sku: String,
    pub barcode: Option<String>,
    pub name: String,
    pub category: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brand: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_code: Option<String>,
    pub unit: String,
    pub price_idr: i64,
    pub cost_idr: i64,
    pub opening_stock_milli: i64,
    pub min_stock_milli: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StockAdjustmentRequest {
    pub idempotency_key: String,
    pub product_id: String,
    pub delta_milli: i64,
    pub reason: String,
    pub unit_cost_idr: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogResponse {
    pub merchant_id: String,
    pub outlet_id: String,
    pub latest_outlet_seq: i64,
    pub server_time: String,
    pub products: Vec<ProductDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaleLineInputDto {
    pub product_id: String,
    pub quantity_milli: i64,
    /// Optional line discount in IDR (requires permission if > 0).
    #[serde(default)]
    pub discount_idr: i64,
    /// Optional custom unit price override (requires PriceOverride permission).
    pub custom_unit_price_idr: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PushCashSaleCommand {
    pub transaction_id: String,
    pub idempotency_key: String,
    pub client_created_at: String,
    /// Optional reference saved with new offline receipts. Legacy queued receipts remain valid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cashier_shift_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub customer_id: Option<String>,
    /// The local held cart becomes this transaction when checkout is durably committed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_cart_id: Option<String>,
    pub was_offline: bool,
    pub items: Vec<SaleLineInputDto>,
    pub order_discount_idr: i64,
    /// Tax rate in basis points (e.g. 0 or 1100 = 11% PPN).
    pub tax_bps: i32,
    pub cash_tendered_idr: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bank_tender: Option<BankTender>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaleItemReceiptDto {
    pub product_id: String,
    pub sku: String,
    pub name: String,
    pub unit: String,
    pub quantity_milli: i64,
    pub unit_price_idr: i64,
    pub unit_cost_idr: i64,
    pub discount_idr: i64,
    pub line_total_idr: i64,
    pub line_cogs_idr: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaleTransactionDto {
    pub id: String,
    pub receipt_number: String,
    pub merchant_id: String,
    pub outlet_id: String,
    pub device_id: String,
    pub cashier_user_id: String,
    pub idempotency_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_cart_id: Option<String>,
    pub status: String,
    pub sync_state: OfflineTxState,
    pub payment_method: PaymentMethod,
    pub payment_verification: PaymentVerificationState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bank_tender: Option<BankTender>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bank_refund_reference: Option<String>,
    pub subtotal_idr: i64,
    pub discount_idr: i64,
    pub tax_idr: i64,
    pub grand_total_idr: i64,
    pub total_cogs_idr: i64,
    pub gross_profit_idr: i64,
    pub cash_tendered_idr: i64,
    pub change_idr: i64,
    pub was_offline: bool,
    pub reconciliation_required: bool,
    pub note: Option<String>,
    pub client_created_at: String,
    pub accepted_at: String,
    pub outlet_seq: i64,
    pub items: Vec<SaleItemReceiptDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PushSaleResponse {
    pub deduplicated: bool,
    pub transaction: SaleTransactionDto,
    pub updated_stock: Vec<ProductStockSnapshot>,
    pub journal_entry_id: String,
    pub outlet_seq: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductStockSnapshot {
    pub product_id: String,
    pub stock_milli: i64,
    pub reconciliation_required: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefundSaleRequest {
    pub idempotency_key: String,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bank_refund_reference: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefundSaleResponse {
    pub deduplicated: bool,
    pub original_transaction_id: String,
    pub refund_journal_entry_id: String,
    pub refunded_amount_idr: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bank_refund_reference: Option<String>,
    pub restored_stock: Vec<ProductStockSnapshot>,
    pub outlet_seq: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncEventEnvelope {
    pub event_id: String,
    pub outlet_seq: i64,
    pub merchant_id: String,
    pub outlet_id: String,
    pub device_id: String,
    pub actor_id: String,
    pub event_type: String,
    pub schema_version: i32,
    pub entity_id: String,
    pub entity_version: i64,
    pub client_timestamp: String,
    pub accepted_at: String,
    pub idempotency_key: String,
    pub payload: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncPullResponse {
    pub merchant_id: String,
    pub outlet_id: String,
    pub after_seq: i64,
    pub latest_outlet_seq: i64,
    pub events: Vec<SyncEventEnvelope>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum RealtimeServerMessage {
    Connected {
        merchant_id: String,
        outlet_id: String,
        device_id: String,
        connected_peers: usize,
        server_time: String,
    },
    Event {
        event: SyncEventEnvelope,
    },
    SyncRequired {
        latest_seq: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountBalanceDto {
    pub code: String,
    pub name: String,
    pub category: String,
    pub debit_total_idr: i64,
    pub credit_total_idr: i64,
    pub net_balance_idr: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinancialReportSummaryDto {
    pub merchant_id: String,
    pub outlet_id: String,
    pub generated_at: String,
    pub latest_outlet_seq: i64,
    pub sales_count: i64,
    pub refunded_count: i64,
    pub gross_sales_idr: i64,
    pub returns_idr: i64,
    pub net_revenue_idr: i64,
    pub total_cogs_idr: i64,
    pub gross_profit_idr: i64,
    pub tax_collected_idr: i64,
    pub cash_balance_idr: i64,
    pub inventory_value_idr: i64,
    pub trial_balance_debit_idr: i64,
    pub trial_balance_credit_idr: i64,
    pub trial_balance_balanced: bool,
    pub inventory_ledger_reconciled: bool,
    pub inventory_discrepancy_count: i64,
    pub pending_reconciliation_sales: i64,
    pub accounts: Vec<AccountBalanceDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InventoryMovementDto {
    pub id: String,
    pub product_id: String,
    pub sku: String,
    pub product_name: String,
    pub movement_type: String,
    pub quantity_delta_milli: i64,
    pub unit_cost_idr: i64,
    pub reference_id: String,
    pub note: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalLineDto {
    pub account_code: String,
    pub account_name: String,
    pub debit_idr: i64,
    pub credit_idr: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntryDto {
    pub id: String,
    pub entry_type: String,
    pub reference_id: String,
    pub description: String,
    pub total_debit_idr: i64,
    pub total_credit_idr: i64,
    pub created_at: String,
    pub lines: Vec<JournalLineDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiErrorBody {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

/// Format an RFC3339 UTC timestamp into `Asia/Jakarta` (WIB, UTC+7) display string.
pub fn format_wib_timestamp(rfc3339: &str) -> String {
    match DateTime::parse_from_rfc3339(rfc3339) {
        Ok(dt) => {
            let wib = dt.with_timezone(&chrono::FixedOffset::east_opt(7 * 3600).unwrap());
            wib.format("%d/%m/%Y %H:%M:%S WIB").to_string()
        }
        Err(_) => rfc3339.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_idr_formatting_and_bps_rounding() {
        assert_eq!(MoneyIdr(0).format_idr(), "Rp0");
        assert_eq!(MoneyIdr(12_500).format_idr(), "Rp12.500");
        assert_eq!(MoneyIdr(4_850_000).format_idr(), "Rp4.850.000");
        assert_eq!(MoneyIdr(-5_250).format_idr(), "-Rp5.250");

        // 11% PPN on Rp12.505 -> 1375.55 -> rounds half-away-from-zero to 1376
        let tax = MoneyIdr(12_505).apply_bps(1_100).unwrap();
        assert_eq!(tax, MoneyIdr(1_376));
    }

    #[test]
    fn fractional_quantity_line_total_no_float_drift() {
        // 1.250 kg @ Rp8.500/kg = Rp10.625 exact
        let qty = QuantityMilli(1_250);
        let total = qty.line_total(MoneyIdr(8_500)).unwrap();
        assert_eq!(total, MoneyIdr(10_625));
        assert_eq!(qty.format_display(), "1,25");
        assert_eq!(QuantityMilli(3_000).format_display(), "3");
    }

    #[test]
    fn rbac_enforces_cashier_boundaries() {
        assert!(Role::Cashier.has_permission(Permission::SalesCreate));
        assert!(Role::Cashier.has_permission(Permission::CatalogRead));
        assert!(!Role::Cashier.has_permission(Permission::CatalogWrite));
        assert!(!Role::Cashier.has_permission(Permission::SalesRefund));
        assert!(!Role::Cashier.has_permission(Permission::PriceOverride));
        assert!(Role::Owner.has_permission(Permission::SalesRefund));
        assert!(Role::Supervisor.has_permission(Permission::SalesRefund));
    }

    #[test]
    fn uuidv7_and_wib_formatting_work() {
        let a = new_uuid_v7();
        let b = new_uuid_v7();
        assert_ne!(a, b);
        assert_eq!(a.len(), 36);
        assert_eq!(
            format_wib_timestamp("2026-12-08T17:30:00Z"),
            "09/12/2026 00:30:00 WIB"
        );
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct ProductChange {
    pub id: String,
    pub version: i64,
    pub action: ProductAction,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub enum ProductAction {
    Photo(Option<String>),
    Rename(String),
    Activate,
    Deactivate,
    Delete,
}

mod vision;
pub use vision::*;
