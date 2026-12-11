use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationMetric {
    OutletExpansion,
    StockAccuracy,
    TeamTraining,
}

impl OperationMetric {
    pub const ALL: [Self; 3] = [
        Self::OutletExpansion,
        Self::StockAccuracy,
        Self::TeamTraining,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::OutletExpansion => "outlet_expansion",
            Self::StockAccuracy => "stock_accuracy",
            Self::TeamTraining => "team_training",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::OutletExpansion => "Ekspansi outlet",
            Self::StockAccuracy => "Akurasi stok",
            Self::TeamTraining => "Pelatihan tim",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "metric", content = "evidence", rename_all = "snake_case")]
pub enum OperationEvidence {
    OutletExpansion {
        new_outlets: u64,
        operating_outlets: u64,
        registered_outlets: u64,
    },
    StockAccuracy {
        eligible_products: u64,
        checked_products: u64,
        matching_products: u64,
        minimum_products: u64,
        accuracy_bps: Option<i64>,
    },
    TeamTraining {
        eligible_staff: u64,
        trained_staff: u64,
    },
}

impl OperationEvidence {
    pub fn value(&self) -> Option<i64> {
        match *self {
            Self::OutletExpansion {
                new_outlets,
                registered_outlets,
                ..
            } => (registered_outlets > 0)
                .then(|| i64::try_from(new_outlets).ok())
                .flatten(),
            Self::StockAccuracy { accuracy_bps, .. } => accuracy_bps,
            Self::TeamTraining {
                eligible_staff,
                trained_staff,
            } => (eligible_staff > 0)
                .then(|| i64::try_from(trained_staff).ok())
                .flatten(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateOperationGoal {
    pub idempotency_key: String,
    pub label: String,
    pub metric: OperationMetric,
    /// Outlet or staff count, or basis points for stock accuracy.
    pub target_value: i64,
    pub starts_on: String,
    pub due_on: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationAchievement {
    pub measured_through: String,
    pub recorded_at: String,
    pub evidence: OperationEvidence,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationGoal {
    pub id: String,
    pub label: String,
    pub metric: OperationMetric,
    pub target_value: i64,
    pub starts_on: String,
    pub due_on: String,
    pub baseline_start: String,
    pub baseline_end: String,
    pub measured_through: Option<String>,
    pub baseline: Option<OperationEvidence>,
    pub progress: Option<OperationEvidence>,
    pub achievement: Option<OperationAchievement>,
    pub archived_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrowthOperationsWorkspace {
    pub today: String,
    pub goals: Vec<OperationGoal>,
    pub archived_goals: Vec<OperationGoal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateGrowthOutlet {
    pub idempotency_key: String,
    pub name: String,
    pub address: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrowthOutlet {
    pub id: String,
    pub name: String,
    pub address: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrainingQuestion {
    pub prompt: String,
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrainingLesson {
    pub id: String,
    pub course_title: String,
    pub title: String,
    pub summary: String,
    pub body_markdown: String,
    pub passing_score_pct: u32,
    pub first_passed_at: Option<String>,
    pub questions: Vec<TrainingQuestion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrainingQuizGrade {
    pub score_pct: u32,
    pub passed: bool,
}
