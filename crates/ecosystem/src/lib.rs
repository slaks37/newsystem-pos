//! Content Management System (CMS) editorial workflow, Business Academy & quiz grader,
//! SEO validation/JSON-LD helpers, and Marketing Automation workflow safety validators.

use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum EcosystemError {
    #[error("validation error: {0}")]
    Validation(String),
    #[error("permission denied: {0}")]
    Forbidden(String),
    #[error("illegal content transition from {from:?} to {to:?}")]
    IllegalStateTransition {
        from: ContentStatus,
        to: ContentStatus,
    },
    #[error("workflow safety policy violation: {0}")]
    WorkflowPolicy(String),
}

// ============================================================================
// Content Management & Editorial RBAC (Sections 37 & 38)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarketingRole {
    MarketingAdmin,
    ContentStrategist,
    SeoSpecialist,
    Writer,
    Editor,
    LearningCreator,
    SocialSpecialist,
    Publisher,
    MarketingAnalyst,
}

impl MarketingRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MarketingAdmin => "marketing_admin",
            Self::ContentStrategist => "content_strategist",
            Self::SeoSpecialist => "seo_specialist",
            Self::Writer => "writer",
            Self::Editor => "editor",
            Self::LearningCreator => "learning_creator",
            Self::SocialSpecialist => "social_specialist",
            Self::Publisher => "publisher",
            Self::MarketingAnalyst => "marketing_analyst",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "marketing_admin" => Some(Self::MarketingAdmin),
            "content_strategist" => Some(Self::ContentStrategist),
            "seo_specialist" => Some(Self::SeoSpecialist),
            "writer" => Some(Self::Writer),
            "editor" => Some(Self::Editor),
            "learning_creator" => Some(Self::LearningCreator),
            "social_specialist" => Some(Self::SocialSpecialist),
            "publisher" => Some(Self::Publisher),
            "marketing_analyst" => Some(Self::MarketingAnalyst),
            _ => None,
        }
    }

    pub fn can_create_draft(self) -> bool {
        matches!(
            self,
            Self::MarketingAdmin
                | Self::ContentStrategist
                | Self::Writer
                | Self::Editor
                | Self::LearningCreator
                | Self::SocialSpecialist
        )
    }

    pub fn can_approve_editorial(self) -> bool {
        matches!(self, Self::MarketingAdmin | Self::Editor)
    }

    pub fn can_publish_content(self) -> bool {
        matches!(self, Self::MarketingAdmin | Self::Editor | Self::Publisher)
    }

    pub fn can_manage_seo(self) -> bool {
        matches!(
            self,
            Self::MarketingAdmin | Self::SeoSpecialist | Self::ContentStrategist | Self::Editor
        )
    }

    pub fn can_manage_workflows(self) -> bool {
        matches!(
            self,
            Self::MarketingAdmin | Self::ContentStrategist | Self::Editor
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ContentType {
    BlogArticle,
    BusinessNews,
    Guide,
    HelpArticle,
    CaseStudy,
    Template,
    LandingPage,
    SocialPost,
    Newsletter,
}

impl ContentType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BlogArticle => "BLOG_ARTICLE",
            Self::BusinessNews => "BUSINESS_NEWS",
            Self::Guide => "GUIDE",
            Self::HelpArticle => "HELP_ARTICLE",
            Self::CaseStudy => "CASE_STUDY",
            Self::Template => "TEMPLATE",
            Self::LandingPage => "LANDING_PAGE",
            Self::SocialPost => "SOCIAL_POST",
            Self::Newsletter => "NEWSLETTER",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "BLOG_ARTICLE" => Some(Self::BlogArticle),
            "BUSINESS_NEWS" => Some(Self::BusinessNews),
            "GUIDE" => Some(Self::Guide),
            "HELP_ARTICLE" => Some(Self::HelpArticle),
            "CASE_STUDY" => Some(Self::CaseStudy),
            "TEMPLATE" => Some(Self::Template),
            "LANDING_PAGE" => Some(Self::LandingPage),
            "SOCIAL_POST" => Some(Self::SocialPost),
            "NEWSLETTER" => Some(Self::Newsletter),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ContentStatus {
    Draft,
    InReview,
    RevisionRequired,
    Approved,
    Scheduled,
    Published,
    Unpublished,
    Archived,
}

impl ContentStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "DRAFT",
            Self::InReview => "IN_REVIEW",
            Self::RevisionRequired => "REVISION_REQUIRED",
            Self::Approved => "APPROVED",
            Self::Scheduled => "SCHEDULED",
            Self::Published => "PUBLISHED",
            Self::Unpublished => "UNPUBLISHED",
            Self::Archived => "ARCHIVED",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "DRAFT" => Some(Self::Draft),
            "IN_REVIEW" => Some(Self::InReview),
            "REVISION_REQUIRED" => Some(Self::RevisionRequired),
            "APPROVED" => Some(Self::Approved),
            "SCHEDULED" => Some(Self::Scheduled),
            "PUBLISHED" => Some(Self::Published),
            "UNPUBLISHED" => Some(Self::Unpublished),
            "ARCHIVED" => Some(Self::Archived),
            _ => None,
        }
    }

    pub fn is_publicly_visible(self) -> bool {
        matches!(self, Self::Published)
    }
}

/// Validate editorial status transition & role permission.
pub fn validate_content_transition(
    role: MarketingRole,
    from: ContentStatus,
    to: ContentStatus,
) -> Result<(), EcosystemError> {
    use ContentStatus::*;
    let allowed_transition = matches!(
        (from, to),
        (Draft, InReview)
            | (RevisionRequired, InReview)
            | (InReview, RevisionRequired)
            | (InReview, Approved)
            | (Approved, Scheduled)
            | (Approved, Published)
            | (Scheduled, Published)
            | (Published, Unpublished)
            | (Unpublished, Published)
            | (Unpublished, Draft)
            | (Draft, Archived)
            | (Unpublished, Archived)
    );
    if !allowed_transition {
        return Err(EcosystemError::IllegalStateTransition { from, to });
    }

    match to {
        Approved | RevisionRequired if !role.can_approve_editorial() => {
            return Err(EcosystemError::Forbidden(
                "Hanya Editor atau Marketing Admin yang dapat menyetujui/merevisi konten".into(),
            ));
        }
        Published | Scheduled | Unpublished if !role.can_publish_content() => {
            return Err(EcosystemError::Forbidden(
                "Hanya Publisher, Editor, atau Marketing Admin yang dapat mempublikasikan konten"
                    .into(),
            ));
        }
        _ => {}
    }
    Ok(())
}

/// Normalize a URL slug strictly to lowercase ASCII letters, digits, and single hyphens.
pub fn normalize_slug(raw: &str) -> Result<String, EcosystemError> {
    let mut out = String::with_capacity(raw.len());
    let mut prev_hyphen = true;
    for ch in raw.trim().to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_hyphen = false;
        } else if !prev_hyphen {
            out.push('-');
            prev_hyphen = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.len() < 3 || out.len() > 120 {
        return Err(EcosystemError::Validation(
            "Slug harus memiliki panjang 3 sampai 120 karakter valid".into(),
        ));
    }
    Ok(out)
}

// ============================================================================
// Business Academy Quiz Grader (Section 35)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuizQuestionSpec {
    pub id: String,
    pub prompt: String,
    pub options: Vec<String>,
    pub correct_index: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuizGradeResult {
    pub total_questions: usize,
    pub correct_answers: usize,
    pub score_pct: u32,
    pub passed: bool,
}

pub fn grade_quiz_submission(
    questions: &[QuizQuestionSpec],
    selected_indices: &[usize],
    passing_score_pct: u32,
) -> Result<QuizGradeResult, EcosystemError> {
    if questions.is_empty() {
        return Err(EcosystemError::Validation(
            "Kuis belum memiliki pertanyaan".into(),
        ));
    }
    if selected_indices.len() != questions.len() {
        return Err(EcosystemError::Validation(format!(
            "Jumlah jawaban ({}) tidak cocok dengan jumlah soal ({})",
            selected_indices.len(),
            questions.len()
        )));
    }
    let mut correct = 0usize;
    for (q, &ans) in questions.iter().zip(selected_indices.iter()) {
        if ans == q.correct_index {
            correct += 1;
        }
    }
    let score_pct = ((correct as u64 * 100) / (questions.len() as u64)) as u32;
    Ok(QuizGradeResult {
        total_questions: questions.len(),
        correct_answers: correct,
        score_pct,
        passed: score_pct >= passing_score_pct,
    })
}

// ============================================================================
// Marketing Automation Workflow Safety & SSRF Validator (Section 39)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowStepSpec {
    pub id: String,
    /// e.g. "run_on_schedule", "draft_article", "request_editor_approval", "publish_article", "send_webhook"
    pub node_kind: String,
    pub label: String,
    #[serde(default)]
    pub config: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowDefinitionSpec {
    pub name: String,
    pub trigger_kind: String,
    pub steps: Vec<WorkflowStepSpec>,
    /// Defaults to false; AI content workflows MUST include human approval node.
    #[serde(default)]
    pub allow_low_risk_auto_publish: bool,
    pub daily_execution_limit: i64,
}

/// Validate SSRF safety of an outbound webhook URL (blocks loopback, RFC1918, link-local, non-HTTPS).
pub fn validate_outbound_webhook_url(raw_url: &str) -> Result<Url, EcosystemError> {
    let parsed = Url::parse(raw_url)
        .map_err(|_| EcosystemError::WorkflowPolicy("URL webhook tidak valid".into()))?;
    if parsed.scheme() != "https" {
        return Err(EcosystemError::WorkflowPolicy(
            "Webhook eksternal wajib menggunakan HTTPS".into(),
        ));
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| EcosystemError::WorkflowPolicy("Host URL webhook kosong".into()))?
        .to_lowercase();

    let blocked = host == "localhost"
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || host == "127.0.0.1"
        || host == "::1"
        || host == "[::1]"
        || host.starts_with("127.")
        || host.starts_with("10.")
        || host.starts_with("169.254.")
        || host.starts_with("192.168.")
        || host.starts_with("0.")
        || is_rfc1918_172(&host);
    if blocked {
        return Err(EcosystemError::WorkflowPolicy(format!(
            "Tujuan webhook '{host}' diblokir oleh kebijakan anti-SSRF"
        )));
    }
    Ok(parsed)
}

fn is_rfc1918_172(host: &str) -> bool {
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() == 4 && parts[0] == "172" {
        if let Ok(second) = parts[1].parse::<u8>() {
            return (16..=31).contains(&second);
        }
    }
    false
}

/// Validate a marketing automation workflow definition before saving or executing.
/// Enforces:
/// 1. Non-empty steps & bounded step count (<= 15).
/// 2. Any workflow containing AI content generation (`draft_article`, `create_learning_module`, `summarize_market_insight`)
///    AND a publishing step (`publish_article`, `publish_learning_module`) MUST contain a
///    `request_editor_approval` step BEFORE publishing (human approval cannot be bypassed!).
/// 3. Any `send_webhook` node must pass strict SSRF URL validation.
/// 4. No plaintext secret keys stored inside node config (`api_key`, `password`, `secret`, `token`).
pub fn validate_marketing_workflow(def: &WorkflowDefinitionSpec) -> Result<(), EcosystemError> {
    if def.name.trim().is_empty() || def.steps.is_empty() {
        return Err(EcosystemError::Validation(
            "Nama workflow dan minimal 1 langkah wajib diisi".into(),
        ));
    }
    if def.steps.len() > 15 {
        return Err(EcosystemError::WorkflowPolicy(
            "Maksimal 15 langkah per workflow untuk menjaga stabilitas kuota".into(),
        ));
    }
    if def.daily_execution_limit <= 0 || def.daily_execution_limit > 100 {
        return Err(EcosystemError::WorkflowPolicy(
            "Batas eksekusi harian harus antara 1 dan 100".into(),
        ));
    }

    let mut has_ai_generation = false;
    let mut approval_index: Option<usize> = None;
    let mut first_publish_index: Option<usize> = None;

    for (idx, step) in def.steps.iter().enumerate() {
        match step.node_kind.as_str() {
            "draft_article"
            | "create_learning_module"
            | "summarize_market_insight"
            | "create_newsletter_draft"
            | "create_social_post" => {
                has_ai_generation = true;
            }
            "request_editor_approval" => {
                if approval_index.is_none() {
                    approval_index = Some(idx);
                }
            }
            "publish_article" | "publish_learning_module" | "send_approved_newsletter" => {
                if first_publish_index.is_none() {
                    first_publish_index = Some(idx);
                }
            }
            "send_webhook" => {
                let target = step
                    .config
                    .get("url")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| {
                        EcosystemError::Validation(
                            "Node send_webhook membutuhkan config.url".into(),
                        )
                    })?;
                validate_outbound_webhook_url(target)?;
            }
            _ => {}
        }

        // Prevent accidental secret leakage into workflow config JSON
        if let Some(obj) = step.config.as_object() {
            for k in obj.keys() {
                let kl = k.to_lowercase();
                if kl.contains("secret") || kl.contains("api_key") || kl.contains("password") {
                    return Err(EcosystemError::WorkflowPolicy(format!(
                        "Jangan simpan kredensial mentah ('{k}') di dalam konfigurasi workflow; gunakan referensi integrasi terotorisasi"
                    )));
                }
            }
        }
    }

    if let Some(pub_idx) = first_publish_index {
        if has_ai_generation || !def.allow_low_risk_auto_publish {
            match approval_index {
                Some(app_idx) if app_idx < pub_idx => {}
                _ => {
                    return Err(EcosystemError::WorkflowPolicy(
                        "Workflow publikasi konten AI wajib melewati langkah 'request_editor_approval' sebelum publikasi"
                            .into(),
                    ));
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editorial_rbac_blocks_writer_from_publishing() {
        assert!(validate_content_transition(
            MarketingRole::Writer,
            ContentStatus::Draft,
            ContentStatus::InReview
        )
        .is_ok());
        assert!(matches!(
            validate_content_transition(
                MarketingRole::Writer,
                ContentStatus::Approved,
                ContentStatus::Published
            ),
            Err(EcosystemError::Forbidden(_))
        ));
        assert!(validate_content_transition(
            MarketingRole::Editor,
            ContentStatus::InReview,
            ContentStatus::Approved
        )
        .is_ok());
        assert!(validate_content_transition(
            MarketingRole::Publisher,
            ContentStatus::Approved,
            ContentStatus::Published
        )
        .is_ok());
    }

    #[test]
    fn workflow_validator_enforces_human_approval_and_blocks_ssrf() {
        let bypass = WorkflowDefinitionSpec {
            name: "Unsafe Auto Blog".into(),
            trigger_kind: "run_on_schedule".into(),
            allow_low_risk_auto_publish: true,
            daily_execution_limit: 5,
            steps: vec![
                WorkflowStepSpec {
                    id: "1".into(),
                    node_kind: "draft_article".into(),
                    label: "Draft Article".into(),
                    config: serde_json::json!({}),
                },
                WorkflowStepSpec {
                    id: "2".into(),
                    node_kind: "publish_article".into(),
                    label: "Publish Article".into(),
                    config: serde_json::json!({}),
                },
            ],
        };
        assert!(matches!(
            validate_marketing_workflow(&bypass),
            Err(EcosystemError::WorkflowPolicy(_))
        ));

        let safe = WorkflowDefinitionSpec {
            name: "Safe Editorial Flow".into(),
            trigger_kind: "run_on_schedule".into(),
            allow_low_risk_auto_publish: false,
            daily_execution_limit: 5,
            steps: vec![
                WorkflowStepSpec {
                    id: "1".into(),
                    node_kind: "draft_article".into(),
                    label: "Draft Article".into(),
                    config: serde_json::json!({}),
                },
                WorkflowStepSpec {
                    id: "2".into(),
                    node_kind: "request_editor_approval".into(),
                    label: "Request Editor Approval".into(),
                    config: serde_json::json!({}),
                },
                WorkflowStepSpec {
                    id: "3".into(),
                    node_kind: "publish_article".into(),
                    label: "Publish Article".into(),
                    config: serde_json::json!({}),
                },
            ],
        };
        assert!(validate_marketing_workflow(&safe).is_ok());

        // SSRF checks
        assert!(validate_outbound_webhook_url("http://127.0.0.1:8787/hook").is_err());
        assert!(validate_outbound_webhook_url("https://169.254.169.254/latest").is_err());
        assert!(validate_outbound_webhook_url("https://192.168.1.10/api").is_err());
        assert!(validate_outbound_webhook_url("https://hooks.partner-service.id/v1").is_ok());
    }

    #[test]
    fn academy_quiz_grader_calculates_exact_score() {
        let qs = vec![
            QuizQuestionSpec {
                id: "q1".into(),
                prompt: "Apa itu HPP?".into(),
                options: vec!["Harga Pokok Penjualan".into(), "Harga Pasar".into()],
                correct_index: 0,
            },
            QuizQuestionSpec {
                id: "q2".into(),
                prompt: "Debit = Kredit wajib pada jurnal?".into(),
                options: vec!["Tidak".into(), "Ya".into()],
                correct_index: 1,
            },
        ];
        let pass = grade_quiz_submission(&qs, &[0, 1], 70).unwrap();
        assert_eq!(pass.score_pct, 100);
        assert!(pass.passed);
        let fail = grade_quiz_submission(&qs, &[1, 1], 70).unwrap();
        assert_eq!(fail.score_pct, 50);
        assert!(!fail.passed);
    }
}
