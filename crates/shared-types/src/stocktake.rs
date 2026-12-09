use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StocktakeStatus {
    Draft,
    Applied,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StocktakeSummary {
    pub id: String,
    pub status: StocktakeStatus,
    pub revision: i64,
    pub note: String,
    pub created_by: String,
    pub created_at: String,
    pub finalized_at: Option<String>,
    pub finalized_by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StocktakeLine {
    pub product_id: String,
    pub sku: String,
    pub name: String,
    pub unit: String,
    pub book_milli: i64,
    pub counted_milli: Option<i64>,
    pub difference_milli: Option<i64>,
    pub unit_cost_idr: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Stocktake {
    pub summary: StocktakeSummary,
    pub lines: Vec<StocktakeLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StocktakePage {
    pub stocktakes: Vec<StocktakeSummary>,
    pub next_before: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartStocktake {
    pub idempotency_key: String,
    pub note: String,
    pub product_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StocktakeCount {
    pub product_id: String,
    pub counted_milli: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveStocktake {
    pub idempotency_key: String,
    pub revision: i64,
    pub counts: Vec<StocktakeCount>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinalizeStocktake {
    pub idempotency_key: String,
    pub revision: i64,
}
