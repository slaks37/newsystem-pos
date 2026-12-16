use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupplierPayable {
    pub order_id: String,
    pub supplier_code: String,
    pub supplier_name: String,
    pub document_reference: String,
    pub received_at: String,
    pub total_idr: i64,
    pub paid_idr: i64,
    pub outstanding_idr: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupplierPayablePage {
    pub payables: Vec<SupplierPayable>,
    pub next_before: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupplierPayment {
    pub id: String,
    pub amount_idr: i64,
    pub bank_reference: String,
    pub recorded_at: String,
    pub recorded_by: String,
    pub reverses_id: Option<String>,
    pub reversal_reason: Option<String>,
    pub reversed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupplierPayableDetail {
    pub payable: SupplierPayable,
    pub entries: Vec<SupplierPayment>,
    pub next_before: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordSupplierPayment {
    pub idempotency_key: String,
    pub amount_idr: i64,
    pub bank_reference: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReverseSupplierPayment {
    pub idempotency_key: String,
    pub reason: String,
}
