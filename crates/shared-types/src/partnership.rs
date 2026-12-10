use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartnershipAim {
    Mentoring,
    CommercialCollaboration,
    GrowthReview,
}

impl PartnershipAim {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Mentoring => "mentoring",
            Self::CommercialCollaboration => "commercial_collaboration",
            Self::GrowthReview => "growth_review",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Mentoring => "Pendampingan usaha",
            Self::CommercialCollaboration => "Kolaborasi bisnis",
            Self::GrowthReview => "Diskusi kesiapan pengembangan",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartnershipStatus {
    Draft,
    Submitted,
    Screening,
    NeedsInfo,
    Interview,
    DueDiligence,
    Recommended,
    Declined,
    Withdrawn,
    Closed,
}

impl PartnershipStatus {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Submitted => "submitted",
            Self::Screening => "screening",
            Self::NeedsInfo => "needs_info",
            Self::Interview => "interview",
            Self::DueDiligence => "due_diligence",
            Self::Recommended => "recommended",
            Self::Declined => "declined",
            Self::Withdrawn => "withdrawn",
            Self::Closed => "closed",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Draft => "Draf",
            Self::Submitted => "Diajukan",
            Self::Screening => "Penelaahan awal",
            Self::NeedsInfo => "Perlu informasi tambahan",
            Self::Interview => "Wawancara",
            Self::DueDiligence => "Penelaahan lanjutan",
            Self::Recommended => "Rekomendasi peninjau",
            Self::Declined => "Belum dilanjutkan",
            Self::Withdrawn => "Ditarik",
            Self::Closed => "Selesai ditelaah",
        }
    }

    pub const fn open(self) -> bool {
        !matches!(self, Self::Declined | Self::Withdrawn | Self::Closed)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartnershipApplication {
    pub id: String,
    pub merchant_name: String,
    pub title: String,
    pub goals: String,
    pub aim: PartnershipAim,
    pub status: PartnershipStatus,
    pub revision: i64,
    pub reviewer_id: Option<String>,
    pub reviewer_name: Option<String>,
    pub public_message: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavePartnershipApplication {
    pub idempotency_key: String,
    #[serde(default)]
    pub revision: Option<i64>,
    pub title: String,
    pub goals: String,
    pub aim: PartnershipAim,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartnershipScope {
    GrowthSummary,
    FinancialSummary,
}

impl PartnershipScope {
    pub const fn code(self) -> &'static str {
        match self {
            Self::GrowthSummary => "growth_summary",
            Self::FinancialSummary => "financial_summary",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartnershipConsent {
    pub id: String,
    pub recipient_id: String,
    pub recipient_name: String,
    pub scopes: Vec<PartnershipScope>,
    pub policy_version: String,
    pub granted_at: String,
    pub expires_at: String,
    pub revoked_at: Option<String>,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrantPartnershipConsent {
    pub idempotency_key: String,
    pub recipient_id: String,
    pub scopes: Vec<PartnershipScope>,
    pub days: u32,
    pub policy_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartnershipTimelineItem {
    pub status: PartnershipStatus,
    pub at: String,
    pub public_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartnershipDetail {
    pub application: PartnershipApplication,
    pub timeline: Vec<PartnershipTimelineItem>,
    pub consents: Vec<PartnershipConsent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartnershipWorkspace {
    pub intake_enabled: bool,
    pub consent_policy_version: String,
    pub applications: Vec<PartnershipApplication>,
    pub next_before: Option<String>,
}
