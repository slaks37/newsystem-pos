use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExpenseCategory {
    Rent,
    Utilities,
    Supplies,
    Transport,
    Services,
    Other,
}

impl ExpenseCategory {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Rent => "RENT",
            Self::Utilities => "UTILITIES",
            Self::Supplies => "SUPPLIES",
            Self::Transport => "TRANSPORT",
            Self::Services => "SERVICES",
            Self::Other => "OTHER",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ExpenseFunding {
    Bank,
    Payable,
}

impl ExpenseFunding {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bank => "BANK",
            Self::Payable => "PAYABLE",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpenseDetails {
    pub amount_idr: i64,
    pub category: ExpenseCategory,
    pub funding: ExpenseFunding,
    pub description: String,
    pub document_reference: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateExpense {
    pub idempotency_key: String,
    #[serde(flatten)]
    pub details: ExpenseDetails,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReverseExpense {
    pub idempotency_key: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpenseEntry {
    pub id: String,
    #[serde(flatten)]
    pub details: ExpenseDetails,
    pub recorded_at: String,
    pub recorded_by: String,
    pub reversed_at: Option<String>,
    pub reversed_by: Option<String>,
    pub reversal_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpensePage {
    pub expenses: Vec<ExpenseEntry>,
    pub next_before: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeriodFinanceSummary {
    pub from: String,
    pub through: String,
    pub net_sales_idr: i64,
    pub cogs_idr: i64,
    pub gross_profit_idr: i64,
    pub operating_expenses_idr: i64,
    pub profit_after_expenses_idr: i64,
    pub cash_ledger_net_idr: i64,
    pub bank_ledger_net_idr: i64,
}
