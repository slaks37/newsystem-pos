use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FinancialGoalMetric {
    GrossMargin,
    CashReserve,
}

impl FinancialGoalMetric {
    pub const fn code(self) -> &'static str {
        match self {
            Self::GrossMargin => "gross_margin",
            Self::CashReserve => "cash_reserve",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::GrossMargin => "Margin kotor",
            Self::CashReserve => "Cadangan kas tercatat",
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CreateFinancialGoal {
    pub idempotency_key: String,
    pub label: String,
    pub metric: FinancialGoalMetric,
    /// Basis points for gross margin, whole Rupiah for the cash reserve.
    pub target_value: i64,
    pub starts_on: String,
    pub due_on: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinancialMeasurement {
    pub value: Option<i64>,
    pub verified_records: u64,
    pub total_records: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinancialGoalCompletion {
    pub measured_value: i64,
    pub measured_through: String,
    pub recorded_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinancialGoal {
    pub id: String,
    pub label: String,
    pub metric: FinancialGoalMetric,
    pub target_value: i64,
    pub starts_on: String,
    pub due_on: String,
    pub baseline_start: String,
    pub baseline_end: String,
    pub archived_at: Option<String>,
    pub baseline: FinancialMeasurement,
    pub progress: FinancialMeasurement,
    pub measured_through: Option<String>,
    pub completion: Option<FinancialGoalCompletion>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BusinessLevel {
    Starter,
    Builder,
    Grower,
    Scaler,
    Expander,
    InvestmentReady,
}

impl BusinessLevel {
    pub const ALL: [Self; 6] = [
        Self::Starter,
        Self::Builder,
        Self::Grower,
        Self::Scaler,
        Self::Expander,
        Self::InvestmentReady,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Starter => "Starter",
            Self::Builder => "Builder",
            Self::Grower => "Grower",
            Self::Scaler => "Scaler",
            Self::Expander => "Expander",
            Self::InvestmentReady => "Investment Ready",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrowthMeasureUnit {
    Records,
    Days,
    BasisPoints,
    Rupiah,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LevelCriterion {
    pub label: String,
    pub observed: Option<i64>,
    pub minimum: i64,
    pub unit: GrowthMeasureUnit,
}

impl LevelCriterion {
    pub fn met(&self) -> bool {
        self.observed.is_some_and(|value| value >= self.minimum)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LevelRequirements {
    pub level: BusinessLevel,
    pub criteria: Vec<LevelCriterion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LevelAchievement {
    pub level: BusinessLevel,
    pub rule_version: i64,
    pub earned_at: String,
    pub measured_through: String,
    pub criteria: Vec<LevelCriterion>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MissionVerification {
    System,
    Academy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrowthMissionAward {
    pub mission_code: String,
    pub title: String,
    pub verification: MissionVerification,
    pub rule_version: i64,
    pub xp: i64,
    pub actual: u64,
    pub required: u64,
    pub measured_from: String,
    pub measured_through: String,
    pub earned_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrowthMission {
    pub code: String,
    pub title: String,
    pub benefit: String,
    pub requirement: String,
    pub evidence: String,
    pub learn_path: String,
    pub verification: MissionVerification,
    pub minimum_level: Option<BusinessLevel>,
    pub rule_version: i64,
    pub xp: i64,
    pub actual: u64,
    pub required: u64,
    pub recommended: bool,
    pub measured_from: String,
    pub measured_through: String,
    pub award: Option<GrowthMissionAward>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrowthProgression {
    pub today: String,
    pub period_start: String,
    pub period_end: String,
    pub level_rule_version: i64,
    pub current_level: Option<BusinessLevel>,
    pub highest_level: Option<BusinessLevel>,
    pub next_level: Option<LevelRequirements>,
    pub level_history: Vec<LevelAchievement>,
    pub missions: Vec<GrowthMission>,
    pub mission_history: Vec<GrowthMissionAward>,
    pub total_xp: i64,
    pub financial_goals: Vec<FinancialGoal>,
    pub archived_financial_goals: Vec<FinancialGoal>,
}
