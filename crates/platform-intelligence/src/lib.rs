//! Platform Administration RBAC, Isolated Platform Tokens, Controlled Support Access,
//! PII Masking, Product Taxonomy Classification, and Privacy-Preserving Market Intelligence
//! with Mandatory Small-Cell Cohort Suppression.

use std::collections::{HashMap, HashSet};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use newsystem_pos_security::constant_time_eq;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use thiserror::Error;

type HmacSha256 = Hmac<Sha256>;

/// Minimum distinct opted-in merchants required before any market trend or benchmark cell is disclosed.
pub const DEFAULT_MIN_COHORT_MERCHANTS: usize = 5;
pub const PRODUCT_TAXONOMY_VERSION: &str = "newsystem-pos-taxonomy-v1.0.0";

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PlatformError {
    #[error("invalid or tampered platform token")]
    InvalidToken,
    #[error("platform session expired")]
    TokenExpired,
    #[error("platform permission denied: {0}")]
    Forbidden(String),
    #[error("support access grant required or expired")]
    SupportGrantRequired,
}

/// Separate Platform Administration roles (strictly isolated from Merchant roles).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlatformRole {
    PlatformOwner,
    PlatformAdmin,
    SupportAgent,
    SecurityAnalyst,
    FinanceAdmin,
    MarketResearchAnalyst,
    MarketingAdmin,
    ContentEditor,
    ContentWriter,
    ContentPublisher,
    DevOpsEngineer,
}

impl PlatformRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PlatformOwner => "platform_owner",
            Self::PlatformAdmin => "platform_admin",
            Self::SupportAgent => "support_agent",
            Self::SecurityAnalyst => "security_analyst",
            Self::FinanceAdmin => "finance_admin",
            Self::MarketResearchAnalyst => "market_research_analyst",
            Self::MarketingAdmin => "marketing_admin",
            Self::ContentEditor => "content_editor",
            Self::ContentWriter => "content_writer",
            Self::ContentPublisher => "content_publisher",
            Self::DevOpsEngineer => "devops_engineer",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "platform_owner" => Some(Self::PlatformOwner),
            "platform_admin" => Some(Self::PlatformAdmin),
            "support_agent" => Some(Self::SupportAgent),
            "security_analyst" => Some(Self::SecurityAnalyst),
            "finance_admin" => Some(Self::FinanceAdmin),
            "market_research_analyst" => Some(Self::MarketResearchAnalyst),
            "marketing_admin" => Some(Self::MarketingAdmin),
            "content_editor" => Some(Self::ContentEditor),
            "content_writer" => Some(Self::ContentWriter),
            "content_publisher" => Some(Self::ContentPublisher),
            "devops_engineer" => Some(Self::DevOpsEngineer),
            _ => None,
        }
    }

    pub fn can_view_platform_overview(self) -> bool {
        matches!(
            self,
            Self::PlatformOwner
                | Self::PlatformAdmin
                | Self::FinanceAdmin
                | Self::SecurityAnalyst
                | Self::DevOpsEngineer
        )
    }

    /// Marketing users and Market Research Analysts NEVER receive raw merchant transaction inspection!
    pub fn can_inspect_transactions_with_grant(self) -> bool {
        matches!(
            self,
            Self::PlatformOwner | Self::PlatformAdmin | Self::SupportAgent | Self::SecurityAnalyst
        )
    }

    /// Only SupportAgent strictly requires an active scoped SupportAccessGrant; PlatformOwner/Admin/Security
    /// still log every access with documented purpose into immutable `privileged_access_logs`.
    pub fn requires_explicit_support_grant(self) -> bool {
        matches!(self, Self::SupportAgent)
    }

    pub fn can_manage_support_grants(self) -> bool {
        matches!(self, Self::PlatformOwner | Self::PlatformAdmin)
    }

    pub fn can_view_market_intelligence(self) -> bool {
        matches!(
            self,
            Self::PlatformOwner
                | Self::PlatformAdmin
                | Self::MarketResearchAnalyst
                | Self::MarketingAdmin
        )
    }

    pub fn is_marketing_role(self) -> bool {
        matches!(
            self,
            Self::PlatformOwner
                | Self::MarketingAdmin
                | Self::ContentEditor
                | Self::ContentWriter
                | Self::ContentPublisher
        )
    }
}

/// Separate Platform Admin / Studio token claims (domain-separated prefix prevents merchant token reuse!).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformSessionClaims {
    pub domain: String, // MUST equal "newsystem_pos_platform_admin"
    pub jti: String,
    pub platform_user_id: String,
    pub email: String,
    pub name: String,
    pub role: PlatformRole,
    pub iat: i64,
    pub exp: i64,
}

const PLATFORM_TOKEN_PREFIX: &str = "kpa.";

pub fn sign_platform_token(
    claims: &PlatformSessionClaims,
    secret: &[u8],
) -> Result<String, PlatformError> {
    let payload_bytes = serde_json::to_vec(claims).map_err(|_| PlatformError::InvalidToken)?;
    let payload_b64 = URL_SAFE_NO_PAD.encode(&payload_bytes);
    let mut mac = HmacSha256::new_from_slice(secret).map_err(|_| PlatformError::InvalidToken)?;
    mac.update(b"NEWSYSTEM_POS_PLATFORM_ADMIN_V1:");
    mac.update(payload_b64.as_bytes());
    let sig_b64 = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    Ok(format!("{PLATFORM_TOKEN_PREFIX}{payload_b64}.{sig_b64}"))
}

pub fn verify_platform_token(
    token: &str,
    secret: &[u8],
    now_unix_secs: i64,
) -> Result<PlatformSessionClaims, PlatformError> {
    let stripped = token
        .strip_prefix(PLATFORM_TOKEN_PREFIX)
        .ok_or(PlatformError::InvalidToken)?;
    let mut parts = stripped.split('.');
    let payload_b64 = parts.next().ok_or(PlatformError::InvalidToken)?;
    let sig_b64 = parts.next().ok_or(PlatformError::InvalidToken)?;
    if parts.next().is_some() {
        return Err(PlatformError::InvalidToken);
    }

    let provided_sig = URL_SAFE_NO_PAD
        .decode(sig_b64)
        .map_err(|_| PlatformError::InvalidToken)?;
    let mut mac = HmacSha256::new_from_slice(secret).map_err(|_| PlatformError::InvalidToken)?;
    // Accept previously issued sessions until their original expiration.
    let mut legacy_mac = mac.clone();
    mac.update(b"NEWSYSTEM_POS_PLATFORM_ADMIN_V1:");
    mac.update(payload_b64.as_bytes());
    let domain = if constant_time_eq(&provided_sig, &mac.finalize().into_bytes()) {
        "newsystem_pos_platform_admin"
    } else {
        legacy_mac.update(b"KARSA_PLATFORM_ADMIN_V1:");
        legacy_mac.update(payload_b64.as_bytes());
        if !constant_time_eq(&provided_sig, &legacy_mac.finalize().into_bytes()) {
            return Err(PlatformError::InvalidToken);
        }
        "karsa_platform_admin"
    };

    let bytes = URL_SAFE_NO_PAD
        .decode(payload_b64)
        .map_err(|_| PlatformError::InvalidToken)?;
    let claims: PlatformSessionClaims =
        serde_json::from_slice(&bytes).map_err(|_| PlatformError::InvalidToken)?;
    if claims.domain != domain {
        return Err(PlatformError::InvalidToken);
    }
    if claims.exp <= now_unix_secs {
        return Err(PlatformError::TokenExpired);
    }
    Ok(claims)
}

/// Mask email or customer personal text for Transaction Explorer (Section 43.1).
pub fn mask_email(email: &str) -> String {
    let Some((local, domain)) = email.split_once('@') else {
        return "***".to_string();
    };
    let visible: String = local.chars().take(2).collect();
    format!("{visible}***@{domain}")
}

pub fn mask_customer_note(note: Option<&str>) -> Option<String> {
    note.map(|n| {
        // Mask Indonesian phone digits (08xxxxxxxx or +628xxxxxxxx) inside freeform notes
        let mut out = String::with_capacity(n.len());
        let mut digit_run = 0usize;
        for ch in n.chars() {
            if ch.is_ascii_digit() {
                digit_run += 1;
                if digit_run > 4 {
                    out.push('*');
                } else {
                    out.push(ch);
                }
            } else {
                digit_run = 0;
                out.push(ch);
            }
        }
        out
    })
}

// ============================================================================
// Product Classification Engine (Section 44.1 — Preserves Original Merchant Records)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductClassification {
    pub original_name: String,
    pub normalized_name: String,
    pub standard_category: &'static str,
    pub standard_subcategory: &'static str,
    /// Confidence in basis points (0..=10000 -> e.g. 9200 = 92.00%).
    pub confidence_bps: i32,
    pub taxonomy_version: &'static str,
    pub needs_manual_review: bool,
}

/// Deterministic rule & dictionary product taxonomy classifier for Indonesian UMKM.
/// Never alters the merchant's original product name.
pub fn classify_product_category(original_name: &str, sector: &str) -> ProductClassification {
    let normalized = original_name
        .trim()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    let (cat, sub, conf) = if (normalized.contains("kopi")
        || normalized.contains("coffee")
        || normalized.contains("latte"))
        && (normalized.contains("susu")
            || normalized.contains("milk")
            || normalized.contains("aren")
            || normalized.contains("latte"))
    {
        ("Minuman", "Kopi Susu", 9_400)
    } else if normalized.contains("kopi")
        || normalized.contains("espresso")
        || normalized.contains("americano")
        || normalized.contains("tubruk")
    {
        ("Minuman", "Kopi Hitam & Seduh", 9_100)
    } else if normalized.contains("teh")
        || normalized.contains("matcha")
        || normalized.contains("tea")
    {
        ("Minuman", "Teh & Non-Kopi", 9_000)
    } else if normalized.contains("roti")
        || normalized.contains("croissant")
        || normalized.contains("kue")
        || normalized.contains("cake")
    {
        ("Makanan", "Bakery & Camilan", 8_900)
    } else if normalized.contains("nasi")
        || normalized.contains("mie")
        || normalized.contains("ayam")
        || normalized.contains("bakso")
    {
        ("Makanan", "Makanan Berat", 9_000)
    } else if normalized.contains("cuci")
        && (sector == "laundry" || normalized.contains("kilo") || normalized.contains("setrika"))
    {
        ("Jasa Laundry", "Cuci & Setrika", 9_300)
    } else if normalized.contains("cuci")
        && (sector == "carwash"
            || normalized.contains("mobil")
            || normalized.contains("motor")
            || normalized.contains("wax"))
    {
        ("Otomotif", "Cuci & Detailing Kendaraan", 9_300)
    } else if normalized.contains("potong")
        || normalized.contains("haircut")
        || normalized.contains("cukur")
        || normalized.contains("creambath")
    {
        ("Perawatan Diri", "Potong & Perawatan Rambut", 9_200)
    } else if normalized.contains("air mineral")
        || normalized.contains("aqua")
        || normalized.contains("minyak")
        || normalized.contains("beras")
        || normalized.contains("gula")
    {
        ("Sembako & Ritel", "Kebutuhan Harian", 8_800)
    } else {
        ("Lainnya", "Belum Terklasifikasi", 4_500)
    };

    ProductClassification {
        original_name: original_name.to_string(),
        normalized_name: normalized,
        standard_category: cat,
        standard_subcategory: sub,
        confidence_bps: conf,
        taxonomy_version: PRODUCT_TAXONOMY_VERSION,
        needs_manual_review: conf < 7_500,
    }
}

// ============================================================================
// Privacy-Preserving Market Intelligence & Small-Cell Suppression (Section 44)
// ============================================================================

#[derive(Debug, Clone)]
pub struct EligibleSaleSample {
    pub merchant_id: String,
    pub sector: String,
    pub analytics_opt_in: bool,
    pub standard_category: String,
    pub units_milli: i64,
    pub revenue_idr: i64,
    pub gross_profit_idr: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryTrendCell {
    pub standard_category: String,
    pub suppressed: bool,
    pub suppression_reason: Option<String>,
    pub eligible_merchant_count: Option<usize>,
    pub total_units_milli: Option<i64>,
    pub total_revenue_idr: Option<i64>,
    pub avg_revenue_per_merchant_idr: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketIntelligenceSummary {
    pub min_cohort_threshold: usize,
    pub total_eligible_opted_in_merchants: usize,
    pub excluded_opt_out_records: usize,
    pub methodology_note: &'static str,
    pub coverage_limitation: &'static str,
    pub categories: Vec<CategoryTrendCell>,
}

/// Aggregate eligible market sales with strict opt-in filtering and small-cell suppression.
pub fn aggregate_market_sales(
    samples: &[EligibleSaleSample],
    min_cohort_merchants: usize,
) -> MarketIntelligenceSummary {
    let threshold = min_cohort_merchants.max(2);
    let mut excluded_opt_out = 0usize;
    let mut all_opted_in_merchants: HashSet<String> = HashSet::new();
    let mut by_cat: HashMap<String, (HashSet<String>, i64, i64)> = HashMap::new();

    for s in samples {
        if !s.analytics_opt_in {
            excluded_opt_out += 1;
            continue;
        }
        all_opted_in_merchants.insert(s.merchant_id.clone());
        let entry = by_cat
            .entry(s.standard_category.clone())
            .or_insert_with(|| (HashSet::new(), 0, 0));
        entry.0.insert(s.merchant_id.clone());
        entry.1 += s.units_milli;
        entry.2 += s.revenue_idr;
    }

    let mut categories: Vec<CategoryTrendCell> = by_cat
        .into_iter()
        .map(|(cat, (merchants, units, rev))| {
            let count = merchants.len();
            if count < threshold {
                // Strictly suppress counts and revenue to eliminate individual competitor identification!
                CategoryTrendCell {
                    standard_category: cat,
                    suppressed: true,
                    suppression_reason: Some(format!(
                        "Disembunyikan untuk privasi merchant (jumlah merchant aktif < batas minimum kohort {threshold})"
                    )),
                    eligible_merchant_count: None,
                    total_units_milli: None,
                    total_revenue_idr: None,
                    avg_revenue_per_merchant_idr: None,
                }
            } else {
                CategoryTrendCell {
                    standard_category: cat,
                    suppressed: false,
                    suppression_reason: None,
                    eligible_merchant_count: Some(count),
                    total_units_milli: Some(units),
                    total_revenue_idr: Some(rev),
                    avg_revenue_per_merchant_idr: Some(rev / (count as i64)),
                }
            }
        })
        .collect();
    categories.sort_by(|a, b| a.standard_category.cmp(&b.standard_category));

    MarketIntelligenceSummary {
        min_cohort_threshold: threshold,
        total_eligible_opted_in_merchants: all_opted_in_merchants.len(),
        excluded_opt_out_records: excluded_opt_out,
        methodology_note: "Agregasi hanya mencakup merchant dengan persetujuan analitik (analytics_opt_in = true) dan transaksi terkonfirmasi cloud.",
        coverage_limitation: "Data mencerminkan sampel merchant New System POS yang berpartisipasi dan bukan representasi seluruh pasar Indonesia; transaksi offline yang belum tersinkronisasi tidak termasuk.",
        categories,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectorBenchmarkResult {
    pub sector: String,
    pub available: bool,
    pub suppression_reason: Option<String>,
    pub cohort_merchant_count: Option<usize>,
    pub benchmark_avg_revenue_idr: Option<i64>,
    pub benchmark_avg_margin_bps: Option<i64>,
    pub merchant_revenue_idr: i64,
    pub merchant_margin_bps: i64,
}

/// Generate a privacy-preserving sector benchmark comparing one merchant against opted-in peers.
pub fn generate_market_benchmark(
    target_merchant_id: &str,
    sector: &str,
    samples: &[EligibleSaleSample],
    min_cohort_merchants: usize,
) -> SectorBenchmarkResult {
    let threshold = min_cohort_merchants.max(2);
    let mut merchant_totals: HashMap<String, (i64, i64)> = HashMap::new();
    let mut target_rev = 0i64;
    let mut target_gp = 0i64;

    for s in samples {
        if s.sector != sector {
            continue;
        }
        if s.merchant_id == target_merchant_id {
            target_rev += s.revenue_idr;
            target_gp += s.gross_profit_idr;
        }
        if s.analytics_opt_in {
            let e = merchant_totals
                .entry(s.merchant_id.clone())
                .or_insert((0, 0));
            e.0 += s.revenue_idr;
            e.1 += s.gross_profit_idr;
        }
    }

    let target_margin_bps = if target_rev > 0 {
        (target_gp * 10_000) / target_rev
    } else {
        0
    };

    if merchant_totals.len() < threshold {
        return SectorBenchmarkResult {
            sector: sector.to_string(),
            available: false,
            suppression_reason: Some(format!(
                "Benchmark sektor '{sector}' belum tersedia: minimal {threshold} merchant berpartisipasi diperlukan untuk menjaga anonimitas kompetitor."
            )),
            cohort_merchant_count: None,
            benchmark_avg_revenue_idr: None,
            benchmark_avg_margin_bps: None,
            merchant_revenue_idr: target_rev,
            merchant_margin_bps: target_margin_bps,
        };
    }

    let cohort_n = merchant_totals.len() as i64;
    let total_rev: i64 = merchant_totals.values().map(|v| v.0).sum();
    let total_gp: i64 = merchant_totals.values().map(|v| v.1).sum();
    let avg_rev = total_rev / cohort_n;
    let avg_margin_bps = if total_rev > 0 {
        (total_gp * 10_000) / total_rev
    } else {
        0
    };

    SectorBenchmarkResult {
        sector: sector.to_string(),
        available: true,
        suppression_reason: None,
        cohort_merchant_count: Some(merchant_totals.len()),
        benchmark_avg_revenue_idr: Some(avg_rev),
        benchmark_avg_margin_bps: Some(avg_margin_bps),
        merchant_revenue_idr: target_rev,
        merchant_margin_bps: target_margin_bps,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn product_taxonomy_normalizes_variants_without_mutating_original() {
        let a = classify_product_category("Es Kopi Susu Gula Aren", "food_beverage");
        let b = classify_product_category("Iced Milk Coffee", "food_beverage");
        assert_eq!(a.original_name, "Es Kopi Susu Gula Aren");
        assert_eq!(a.standard_subcategory, "Kopi Susu");
        assert_eq!(b.standard_subcategory, "Kopi Susu");
        assert!(!a.needs_manual_review);
    }

    #[test]
    fn small_cell_suppression_protects_competitors_and_excludes_opt_out() {
        let mut samples = vec![];
        for i in 1..=3 {
            samples.push(EligibleSaleSample {
                merchant_id: format!("m-{i}"),
                sector: "food_beverage".into(),
                analytics_opt_in: true,
                standard_category: "Minuman".into(),
                units_milli: 10_000,
                revenue_idr: 200_000,
                gross_profit_idr: 100_000,
            });
        }
        // Opted-out merchant must be excluded
        samples.push(EligibleSaleSample {
            merchant_id: "m-optout".into(),
            sector: "food_beverage".into(),
            analytics_opt_in: false,
            standard_category: "Minuman".into(),
            units_milli: 50_000,
            revenue_idr: 1_000_000,
            gross_profit_idr: 500_000,
        });

        // With 3 opted-in merchants and min cohort 5 -> MUST be suppressed!
        let suppressed = aggregate_market_sales(&samples, 5);
        assert_eq!(suppressed.excluded_opt_out_records, 1);
        assert_eq!(suppressed.categories.len(), 1);
        assert!(suppressed.categories[0].suppressed);
        assert!(suppressed.categories[0].total_revenue_idr.is_none());

        // Add 2 more opted-in merchants (total 5) -> unlocks safely!
        for i in 4..=5 {
            samples.push(EligibleSaleSample {
                merchant_id: format!("m-{i}"),
                sector: "food_beverage".into(),
                analytics_opt_in: true,
                standard_category: "Minuman".into(),
                units_milli: 10_000,
                revenue_idr: 200_000,
                gross_profit_idr: 100_000,
            });
        }
        let unlocked = aggregate_market_sales(&samples, 5);
        assert!(!unlocked.categories[0].suppressed);
        assert_eq!(unlocked.categories[0].eligible_merchant_count, Some(5));
        assert_eq!(unlocked.categories[0].total_revenue_idr, Some(1_000_000));
    }

    #[test]
    fn platform_tokens_are_domain_separated_and_marketing_cannot_view_transactions() {
        assert!(!PlatformRole::MarketingAdmin.can_inspect_transactions_with_grant());
        assert!(!PlatformRole::MarketResearchAnalyst.can_inspect_transactions_with_grant());
        assert!(PlatformRole::SupportAgent.requires_explicit_support_grant());

        let claims = PlatformSessionClaims {
            domain: "newsystem_pos_platform_admin".into(),
            jti: "ps-1".into(),
            platform_user_id: "pu-1".into(),
            email: "admin@newsystem-pos.test".into(),
            name: "Admin".into(),
            role: PlatformRole::PlatformOwner,
            iat: 100,
            exp: 500,
        };
        let tok = sign_platform_token(&claims, b"platform-secret-32-bytes-key!!").unwrap();
        assert!(tok.starts_with("kpa."));
        assert_eq!(
            verify_platform_token(&tok, b"platform-secret-32-bytes-key!!", 200).unwrap(),
            claims
        );
        let mut previous = claims.clone();
        previous.domain = "karsa_platform_admin".into();
        let secret = b"platform-secret-32-bytes-key!!";
        let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&previous).unwrap());
        let mut mac = HmacSha256::new_from_slice(secret).unwrap();
        mac.update(b"KARSA_PLATFORM_ADMIN_V1:");
        mac.update(payload.as_bytes());
        let old = format!(
            "kpa.{payload}.{}",
            URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
        );
        assert_eq!(verify_platform_token(&old, secret, 200).unwrap(), previous);
        assert!(verify_platform_token(&old, secret, 500).is_err());
        let mismatched = sign_platform_token(&previous, secret).unwrap();
        assert!(verify_platform_token(&mismatched, secret, 200).is_err());
        assert_eq!(mask_email("budi.santoso@usaha.id"), "bu***@usaha.id");
    }
}
