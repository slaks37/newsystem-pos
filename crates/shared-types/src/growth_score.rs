use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScoreDimension {
    FinancialHealth,
    SalesGrowth,
    Operations,
    Governance,
    CustomerGrowth,
    Learning,
}

impl ScoreDimension {
    pub const fn labels(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::FinancialHealth => (
                "Kesehatan keuangan",
                "Margin usaha dari omzet bersih, HPP yang diketahui, dan biaya operasional tercatat",
                "Lengkapi HPP dan periksa biaya operasional pada periode penilaian.",
            ),
            Self::SalesGrowth => (
                "Pertumbuhan penjualan",
                "Perubahan omzet tunai bersih dibandingkan periode yang sama panjang",
                "Catat penjualan pada kedua periode dan periksa barang dengan penjualan menurun.",
            ),
            Self::Operations => (
                "Keunggulan operasional",
                "Porsi baris stok opname yang cocok dengan saldo buku sebelum koreksi",
                "Periksa stok fisik dan telusuri selisih pada barang yang paling sering bergerak.",
            ),
            Self::Governance => (
                "Tata kelola",
                "Porsi transaksi tunai tercatat dengan verifikasi yang sesuai dan tanpa rekonsiliasi terbuka",
                "Sinkronkan kasir dan selesaikan transaksi yang memerlukan rekonsiliasi.",
            ),
            Self::CustomerGrowth => (
                "Pertumbuhan pelanggan",
                "Porsi pelanggan teridentifikasi yang membeli kembali dalam periode penilaian",
                "Gunakan kode anggota secara konsisten saat kasir mencatat pembelian.",
            ),
            Self::Learning => (
                "Pembelajaran dan pengembangan",
                "Porsi kuis Academy terverifikasi yang lulus pada periode penilaian",
                "Selesaikan kuis Academy yang sesuai kebutuhan tim dan tinjau materi yang belum dikuasai.",
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreCriterion {
    pub dimension: ScoreDimension,
    pub weight_pct: u16,
    pub floor_bps: i32,
    pub target_bps: i32,
    pub minimum_records: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreRules {
    pub window_days: u16,
    pub min_sale_days: u16,
    pub min_coverage_pct: u16,
    pub min_customer_link_pct: u16,
    pub criteria: Vec<ScoreCriterion>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreEvidence {
    pub period_start: String,
    pub period_end: String,
    pub baseline_start: String,
    pub baseline_end: String,
    pub latest_confirmed_sale: Option<String>,
    pub net_sales_idr: Option<i64>,
    pub baseline_sales_idr: Option<i64>,
    pub cost_idr: Option<i64>,
    pub expenses_idr: Option<i64>,
    pub sales_count: u64,
    pub sales_days: u64,
    pub baseline_count: u64,
    pub baseline_days: u64,
    pub costed_sales: u64,
    pub posted_expenses: u64,
    pub stocktake_lines: u64,
    pub matching_stocktake_lines: u64,
    pub recorded_sales: u64,
    pub reconciled_sales: u64,
    pub customer_sales: u64,
    pub identified_customers: u64,
    pub repeat_customers: u64,
    pub crm_contacts: u64,
    pub members: u64,
    pub academy_quizzes: u64,
    pub academy_passes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreComponent {
    pub dimension: ScoreDimension,
    pub score: Option<u16>,
    pub metric_bps: Option<i64>,
    pub weight_pct: u16,
    pub records: u64,
    pub reason: String,
    pub action: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreReport {
    pub rule_version: i64,
    pub assessed_at: String,
    pub score: Option<u16>,
    pub coverage_pct: u16,
    pub required_coverage_pct: u16,
    pub evidence: ScoreEvidence,
    pub components: Vec<ScoreComponent>,
    pub changes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreHistoryPoint {
    pub rule_version: i64,
    pub period_end: String,
    pub assessed_at: String,
    pub score: Option<u16>,
    pub coverage_pct: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrowthScoreProfile {
    pub report: ScoreReport,
    pub history: Vec<ScoreHistoryPoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreRuleVersion {
    pub version: i64,
    pub revision: i64,
    pub status: String,
    pub rules: ScoreRules,
    pub change_note: String,
    pub created_by: Option<String>,
    pub reviewed_by: Option<String>,
    pub published_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveScoreRules {
    pub rules: ScoreRules,
    pub change_note: String,
    #[serde(default)]
    pub revision: Option<i64>,
    #[serde(default)]
    pub request_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishedScoreMethod {
    pub version: i64,
    pub published_at: Option<String>,
    pub rules: ScoreRules,
}
