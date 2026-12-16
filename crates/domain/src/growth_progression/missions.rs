use newsystem_pos_shared_types::{
    BusinessLevel, GrowthMission, MissionVerification, ScoreEvidence, SectorCode,
};

use super::tracks_inventory;

const MISSION_RULE_VERSION: i64 = 1;

pub struct MissionInputs<'a> {
    pub evidence: &'a ScoreEvidence,
    pub sector: SectorCode,
    pub achieved_level: Option<BusinessLevel>,
    pub today: &'a str,
    pub consistency_start: &'a str,
    pub consistency_days: u64,
    pub active_products: u64,
    pub products_with_hpp: u64,
    pub tracks_cash_goal: bool,
    pub tracks_margin_goal: bool,
    pub cash_goal_achieved_on: Option<&'a str>,
    pub margin_goal_achieved_on: Option<&'a str>,
}

#[derive(Clone, Copy)]
enum EvidenceKind {
    SalesDays,
    CatalogCost,
    Stocktake,
    RecordedExpenses,
    RepeatCustomers,
    Academy,
    AccurateSales,
    ThirtyDays,
    CashGoal,
    MarginGoal,
}

use EvidenceKind::*;

struct Definition {
    code: &'static str,
    title: &'static str,
    benefit: &'static str,
    requirement: &'static str,
    source: &'static str,
    kind: EvidenceKind,
    stock_sectors: bool,
    minimum_level: Option<BusinessLevel>,
    xp: i64,
}

const DEFINITIONS: [Definition; 10] = [
    Definition {
        code: "sales-five-days",
        title: "Biasakan mencatat penjualan",
        benefit: "Kenali pola penjualan sebelum menetapkan target omzet.",
        requirement: "Miliki penjualan terkonfirmasi pada 5 hari berbeda dalam periode penilaian.",
        source: "Penjualan tunai setelah retur",
        kind: SalesDays,
        stock_sectors: false,
        minimum_level: None,
        xp: 30,
    },
    Definition {
        code: "catalog-costed",
        title: "Lengkapi HPP katalog",
        benefit: "Ketahui margin barang atau menu yang benar-benar dijual.",
        requirement: "Isi HPP untuk seluruh produk aktif. Siapkan sekurangnya satu produk aktif.",
        source: "Produk aktif dengan HPP tercatat",
        kind: CatalogCost,
        stock_sectors: true,
        minimum_level: None,
        xp: 35,
    },
    Definition {
        code: "inventory-three-lines",
        title: "Hitung stok fisik",
        benefit: "Temukan selisih sebelum menambah pembelian.",
        requirement: "Posting stok opname dengan sekurangnya 3 baris pemeriksaan.",
        source: "Baris stok opname terposting",
        kind: Stocktake,
        stock_sectors: true,
        minimum_level: Some(BusinessLevel::Starter),
        xp: 45,
    },
    Definition {
        code: "record-operating-expenses",
        title: "Lengkapi catatan pengeluaran",
        benefit: "Pahami biaya yang mengurangi hasil usaha.",
        requirement: "Catat 3 biaya operasional yang masih berlaku dalam periode penilaian.",
        source: "Catatan biaya operasional setelah koreksi",
        kind: RecordedExpenses,
        stock_sectors: false,
        minimum_level: Some(BusinessLevel::Starter),
        xp: 35,
    },
    Definition {
        code: "repeat-three-customers",
        title: "Layani pelanggan yang kembali",
        benefit: "Kenali pelanggan yang kembali membeli atau memakai layanan.",
        requirement: "Tautkan transaksi sampai 3 pelanggan melakukan pembelian ulang.",
        source: "Pelanggan dengan lebih dari satu penjualan terkonfirmasi",
        kind: RepeatCustomers,
        stock_sectors: false,
        minimum_level: Some(BusinessLevel::Starter),
        xp: 50,
    },
    Definition {
        code: "academy-first-pass",
        title: "Lulus kuis Academy",
        benefit: "Periksa pemahaman materi yang sedang dipelajari.",
        requirement: "Lulus satu kuis Academy pada periode penilaian.",
        source: "Hasil kuis Academy yang lulus",
        kind: Academy,
        stock_sectors: false,
        minimum_level: None,
        xp: 30,
    },
    Definition {
        code: "reconcile-twenty-sales",
        title: "Rapikan rekonsiliasi kasir",
        benefit: "Bangun jejak transaksi untuk pemeriksaan kas harian.",
        requirement:
            "Miliki 20 transaksi berstatus sesuai dan tanpa kewajiban rekonsiliasi terbuka.",
        source: "Catatan penjualan dan retur dengan status verifikasi yang sesuai",
        kind: AccurateSales,
        stock_sectors: false,
        minimum_level: Some(BusinessLevel::Builder),
        xp: 55,
    },
    Definition {
        code: "sales-thirty-days",
        title: "Catat penjualan pada 30 hari usaha",
        benefit: "Bangun riwayat yang cukup untuk membandingkan kinerja usaha.",
        requirement: "Miliki penjualan terkonfirmasi pada 30 hari berbeda dalam 60 hari lengkap.",
        source: "Hari penjualan tunai setelah retur",
        kind: ThirtyDays,
        stock_sectors: false,
        minimum_level: Some(BusinessLevel::Builder),
        xp: 70,
    },
    Definition {
        code: "cash-reserve-target-met",
        title: "Bangun cadangan kas tercatat",
        benefit: "Pantau kas yang tersedia menurut jurnal POS.",
        requirement: "Capai satu target cadangan kas dengan saldo yang tercatat di jurnal.",
        source: "Bukti pencapaian target cadangan kas",
        kind: CashGoal,
        stock_sectors: false,
        minimum_level: Some(BusinessLevel::Starter),
        xp: 60,
    },
    Definition {
        code: "gross-margin-target-met",
        title: "Capai target margin kotor",
        benefit: "Lihat dampak penetapan harga dan HPP terhadap usaha.",
        requirement: "Capai satu target margin kotor dengan HPP yang lengkap.",
        source: "Bukti pencapaian target margin kotor",
        kind: MarginGoal,
        stock_sectors: false,
        minimum_level: Some(BusinessLevel::Starter),
        xp: 60,
    },
];

pub fn evaluate_missions(input: &MissionInputs<'_>) -> Vec<GrowthMission> {
    let evidence = input.evidence;
    let standard = (&evidence.period_start[..], &evidence.period_end[..]);
    DEFINITIONS
        .iter()
        .filter(|entry| !entry.stock_sectors || tracks_inventory(input.sector))
        .filter(|entry| {
            entry.minimum_level.is_none() || input.achieved_level >= entry.minimum_level
        })
        .map(|entry| {
            let (actual, required, from, through, recommended) = match entry.kind {
                SalesDays => (
                    evidence.sales_days,
                    5,
                    standard.0,
                    standard.1,
                    evidence.sales_days < 5,
                ),
                CatalogCost => (
                    input.products_with_hpp,
                    input.active_products.max(1),
                    input.today,
                    input.today,
                    input.active_products > input.products_with_hpp || input.tracks_margin_goal,
                ),
                Stocktake => (
                    evidence.stocktake_lines,
                    3,
                    standard.0,
                    standard.1,
                    evidence.stocktake_lines < 3,
                ),
                RecordedExpenses => (
                    evidence.posted_expenses,
                    3,
                    standard.0,
                    standard.1,
                    input.tracks_margin_goal,
                ),
                RepeatCustomers => (
                    evidence.repeat_customers,
                    3,
                    standard.0,
                    standard.1,
                    !tracks_inventory(input.sector),
                ),
                Academy => (
                    evidence.academy_passes,
                    1,
                    standard.0,
                    standard.1,
                    evidence.academy_passes == 0,
                ),
                AccurateSales => (
                    evidence.reconciled_sales,
                    20,
                    standard.0,
                    standard.1,
                    evidence.reconciled_sales < evidence.recorded_sales,
                ),
                ThirtyDays => (
                    input.consistency_days,
                    30,
                    input.consistency_start,
                    standard.1,
                    false,
                ),
                CashGoal => {
                    let date = input.cash_goal_achieved_on.unwrap_or(input.today);
                    (
                        u64::from(input.cash_goal_achieved_on.is_some()),
                        1,
                        date,
                        date,
                        input.tracks_cash_goal,
                    )
                }
                MarginGoal => {
                    let date = input.margin_goal_achieved_on.unwrap_or(input.today);
                    (
                        u64::from(input.margin_goal_achieved_on.is_some()),
                        1,
                        date,
                        date,
                        input.tracks_margin_goal,
                    )
                }
            };
            GrowthMission {
                code: entry.code.into(),
                title: entry.title.into(),
                benefit: entry.benefit.into(),
                requirement: entry.requirement.into(),
                evidence: entry.source.into(),
                learn_path: "/learn".into(),
                verification: if matches!(entry.kind, Academy) {
                    MissionVerification::Academy
                } else {
                    MissionVerification::System
                },
                minimum_level: entry.minimum_level,
                rule_version: MISSION_RULE_VERSION,
                xp: entry.xp,
                actual,
                required,
                recommended,
                measured_from: from.into(),
                measured_through: through.into(),
                award: None,
            }
        })
        .collect()
}
