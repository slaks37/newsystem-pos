use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CashierShiftStatus {
    Open,
    Review,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CashierMovementKind {
    Deposit,
    Withdrawal,
}

impl CashierMovementKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Deposit => "DEPOSIT",
            Self::Withdrawal => "WITHDRAWAL",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CashierShift {
    pub id: String,
    pub outlet_id: String,
    pub cashier_user_id: String,
    pub cashier_name: String,
    pub status: CashierShiftStatus,
    pub opening_cash_idr: i64,
    pub sales_idr: i64,
    pub refunds_idr: i64,
    pub deposits_idr: i64,
    pub withdrawals_idr: i64,
    pub late_sales_idr: i64,
    pub expected_cash_idr: i64,
    pub actual_cash_idr: Option<i64>,
    pub discrepancy_idr: Option<i64>,
    pub opened_at: String,
    pub closed_at: Option<String>,
    pub approved_at: Option<String>,
    pub approved_by_user_id: Option<String>,
    pub approval_note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CashierEntryKind {
    Sale,
    Refund,
    Deposit,
    Withdrawal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CashierShiftEntry {
    pub id: String,
    pub kind: CashierEntryKind,
    pub amount_idr: i64,
    pub transaction_id: Option<String>,
    pub late: bool,
    pub note: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashierShiftList {
    pub shifts: Vec<CashierShift>,
    pub active_shift: Option<CashierShift>,
    pub next_before: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashierShiftDetail {
    pub shift: CashierShift,
    pub entries: Vec<CashierShiftEntry>,
    pub next_before: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenCashierShift {
    pub idempotency_key: String,
    pub opening_cash_idr: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordCashierMovement {
    pub idempotency_key: String,
    pub kind: CashierMovementKind,
    pub amount_idr: i64,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloseCashierShift {
    pub idempotency_key: String,
    pub actual_cash_idr: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApproveCashierShift {
    pub idempotency_key: String,
    pub note: String,
}
