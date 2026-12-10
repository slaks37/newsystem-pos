use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PurchaseStatus {
    Draft,
    Approved,
    Received,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PurchaseLineInput {
    pub product_id: String,
    pub quantity_milli: i64,
    pub unit_cost_idr: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PurchaseLine {
    #[serde(flatten)]
    pub ordered: PurchaseLineInput,
    pub sku: String,
    pub name: String,
    pub unit: String,
    pub line_total_idr: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PurchaseSummary {
    pub id: String,
    pub supplier_id: String,
    pub supplier_code: String,
    pub supplier_name: String,
    pub status: PurchaseStatus,
    pub revision: i64,
    pub note: String,
    pub total_idr: i64,
    pub created_at: String,
    pub approved_at: Option<String>,
    pub received_at: Option<String>,
    pub document_reference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_on: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PurchaseOrder {
    pub summary: PurchaseSummary,
    pub lines: Vec<PurchaseLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PurchasePage {
    pub orders: Vec<PurchaseSummary>,
    pub next_before: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatePurchase {
    pub idempotency_key: String,
    pub supplier_id: String,
    pub note: String,
    pub lines: Vec<PurchaseLineInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdatePurchaseStatus {
    pub idempotency_key: String,
    pub revision: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceivePurchase {
    #[serde(flatten)]
    pub expected: UpdatePurchaseStatus,
    pub document_reference: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_on: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub prevent_duplicate_reference: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupplierProductCode {
    pub supplier_id: String,
    pub supplier_sku: String,
    pub product_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchPurchaseCodes {
    pub supplier_id: String,
    pub codes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PurchaseCodeMatch {
    pub code: String,
    pub product_id: String,
}
