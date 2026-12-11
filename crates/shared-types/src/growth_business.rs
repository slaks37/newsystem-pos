use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutcomeMetric {
    OperatingProfit,
    CustomerRetention,
}

impl OutcomeMetric {
    pub const fn code(self) -> &'static str {
        match self {
            Self::OperatingProfit => "operating_profit",
            Self::CustomerRetention => "customer_retention",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::OperatingProfit => "Laba operasional",
            Self::CustomerRetention => "Retensi pelanggan",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperatingProfitEvidence {
    pub amount_idr: Option<i64>,
    pub net_sales_idr: Option<i64>,
    pub cogs_idr: Option<i64>,
    pub expenses_idr: Option<i64>,
    pub confirmed_sales: u64,
    pub sales_with_hpp: u64,
    pub expense_records: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomerRetention {
    pub cohort_start: String,
    pub cohort_end: String,
    pub followup_start: String,
    pub followup_end: String,
    pub cohort_customers: u64,
    pub returning_customers: u64,
    pub cohort_sales: u64,
    pub cohort_linked_sales: u64,
    pub followup_sales: u64,
    pub followup_linked_sales: u64,
    pub minimum_cohort: u64,
    pub minimum_link_bps: u64,
    pub retention_bps: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "metric", content = "evidence", rename_all = "snake_case")]
pub enum OutcomeMeasurement {
    OperatingProfit(OperatingProfitEvidence),
    CustomerRetention(CustomerRetention),
}

impl OutcomeMeasurement {
    pub fn value(&self) -> Option<i64> {
        match self {
            Self::OperatingProfit(proof) => proof.amount_idr,
            Self::CustomerRetention(proof) => proof.retention_bps,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateOutcomeGoal {
    pub idempotency_key: String,
    pub label: String,
    pub metric: OutcomeMetric,
    /// Rupiah for operating profit, basis points for retention.
    pub target_value: i64,
    pub starts_on: String,
    pub due_on: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutcomeAchievement {
    pub measured_through: String,
    pub recorded_at: String,
    pub evidence: OutcomeMeasurement,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutcomeGoal {
    pub id: String,
    pub label: String,
    pub metric: OutcomeMetric,
    pub target_value: i64,
    pub starts_on: String,
    pub due_on: String,
    pub baseline_start: String,
    pub baseline_end: String,
    pub measured_through: Option<String>,
    pub baseline: Option<OutcomeMeasurement>,
    pub progress: Option<OutcomeMeasurement>,
    pub achievement: Option<OutcomeAchievement>,
    pub archived_at: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BusinessPriority {
    Revenue,
    GrossMargin,
    CashReserve,
    OperatingProfit,
    CustomerRetention,
}

impl BusinessPriority {
    pub const ALL: [Self; 5] = [
        Self::Revenue,
        Self::GrossMargin,
        Self::CashReserve,
        Self::OperatingProfit,
        Self::CustomerRetention,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Revenue => "revenue",
            Self::GrossMargin => "gross_margin",
            Self::CashReserve => "cash_reserve",
            Self::OperatingProfit => "operating_profit",
            Self::CustomerRetention => "customer_retention",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Revenue => "Omzet",
            Self::GrossMargin => "Margin kotor",
            Self::CashReserve => "Cadangan kas",
            Self::OperatingProfit => "Laba operasional",
            Self::CustomerRetention => "Retensi pelanggan",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerBaselineContext {
    pub priority: Option<BusinessPriority>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveBusinessBaseline {
    pub idempotency_key: String,
    pub period_end: String,
    pub owner_context: OwnerBaselineContext,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BusinessCondition {
    pub period_start: String,
    pub period_end: String,
    pub evaluated_at: String,
    pub latest_sale_at: Option<String>,
    pub sale_days: u64,
    pub gross_margin_bps: Option<i64>,
    pub operating_profit: OperatingProfitEvidence,
    pub cash_reserve_idr: Option<i64>,
    pub registered_outlets: u64,
    pub active_staff: u64,
    pub recorded_sales: u64,
    pub reconciled_sales: u64,
    pub stocktake_lines: u64,
    pub matching_stocktake_lines: u64,
    pub retention: CustomerRetention,
    pub active_priorities: Vec<BusinessPriority>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BusinessBaseline {
    pub rule_version: i64,
    pub recorded_at: String,
    pub verified: BusinessCondition,
    pub owner_context: OwnerBaselineContext,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrowthBusinessWorkspace {
    pub today: String,
    pub baseline_minimum_days: u64,
    pub baseline_minimum_sales: u64,
    pub current: BusinessCondition,
    pub baseline: Option<BusinessBaseline>,
    pub goals: Vec<OutcomeGoal>,
    pub archived_goals: Vec<OutcomeGoal>,
}
