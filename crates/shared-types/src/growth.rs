use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CreateGrowthTarget {
    pub idempotency_key: String,
    pub label: String,
    pub target_idr: i64,
    pub starts_on: String,
    pub due_on: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GrowthTarget {
    pub id: String,
    pub label: String,
    pub target_idr: i64,
    pub starts_on: String,
    pub due_on: String,
    pub baseline_start: String,
    pub baseline_end: String,
    pub baseline_idr: Option<i64>,
    pub progress_idr: Option<i64>,
    pub created_at: String,
    pub archived_at: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FirstSaleAchievement {
    pub evidence_sale_id: String,
    pub earned_at: String,
    pub rule_version: i64,
    pub xp: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GrowthProfile {
    pub period_start: String,
    pub period_end: String,
    pub confirmed_sales: i64,
    pub confirmed_sale_days: i64,
    pub last_sale_day: Option<String>,
    pub net_sales_idr: Option<i64>,
    pub first_sale: Option<FirstSaleAchievement>,
    pub targets: Vec<GrowthTarget>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GrowthTargetArchive {
    pub archived: bool,
}
