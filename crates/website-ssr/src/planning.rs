use crate::{escape_html, render_layout, PageMeta};
use std::fmt::Write;

#[derive(Clone, Copy)]
struct Field(&'static str, &'static str, i64, i64, i64);

impl Field {
    const fn money(key: &'static str, label: &'static str, example: i64) -> Self {
        Self(key, label, example, 0, 1_000_000_000_000)
    }
}

struct Tool {
    path: &'static str,
    api: &'static str,
    name: &'static str,
    description: &'static str,
    method: &'static str,
    fields: &'static [Field],
    results: &'static [(&'static str, &'static str, &'static str)],
}

const TOOLS: &[Tool] = &[
    Tool {
        path: "/tools/kalkulator-arus-kas",
        api: "cash-flow",
        name: "Kalkulator Arus Kas",
        description: "Perkirakan saldo kas akhir dan kebutuhan kas untuk satu periode.",
        method: "Saldo akhir = kas awal + uang masuk − uang keluar. Catat hanya uang yang diperkirakan diterima atau dibayar pada periode yang sama.",
        fields: &[
            Field::money("opening_cash_idr", "Kas awal (Rp)", 5_000_000),
            Field::money("inflows_idr", "Kas masuk (Rp)", 15_000_000),
            Field::money("outflows_idr", "Kas keluar (Rp)", 12_000_000),
        ],
        results: &[
            ("net_cash_flow_idr", "Arus kas bersih", "idr"),
            ("closing_cash_idr", "Saldo kas akhir", "idr"),
            ("shortfall_idr", "Kekurangan kas", "idr"),
        ],
    },
    Tool {
        path: "/tools/kalkulator-cash-runway",
        api: "cash-runway",
        name: "Kalkulator Ketahanan Kas",
        description: "Perkirakan berapa lama kas usaha bertahan jika arus kas bulanan tetap.",
        method: "Bulan ketahanan = kas tersedia ÷ defisit kas per bulan. Gunakan rata-rata realistis dan perhitungkan bulan yang biasanya lebih sepi.",
        fields: &[
            Field::money("available_cash_idr", "Kas tersedia (Rp)", 30_000_000),
            Field::money("monthly_inflows_idr", "Kas masuk per bulan (Rp)", 8_000_000),
            Field::money("monthly_outflows_idr", "Kas keluar per bulan (Rp)", 12_000_000),
        ],
        results: &[
            ("monthly_burn_idr", "Defisit kas per bulan", "idr"),
            ("runway_months_x100", "Estimasi ketahanan kas", "decimal-month"),
        ],
    },
    Tool {
        path: "/tools/kalkulator-target-omzet",
        api: "revenue-target",
        name: "Kalkulator Target Omzet",
        description: "Hitung omzet bulanan minimum untuk menutup biaya tetap dan mencapai target laba operasional.",
        method: "Target omzet = (biaya tetap + target laba) ÷ margin kontribusi. Margin kontribusi adalah persentase omzet setelah biaya variabel.",
        fields: &[
            Field::money("monthly_fixed_cost_idr", "Biaya tetap bulanan (Rp)", 10_000_000),
            Field::money("target_operating_profit_idr", "Target laba operasional bulanan (Rp)", 5_000_000),
            Field("contribution_margin_pct", "Margin kontribusi (%)", 40, 1, 100),
        ],
        results: &[
            ("minimum_monthly_revenue_idr", "Target omzet bulanan minimum", "idr"),
            ("required_contribution_idr", "Kontribusi untuk biaya tetap dan laba", "idr"),
        ],
    },
    Tool {
        path: "/tools/kalkulator-target-harian",
        api: "daily-sales-target",
        name: "Kalkulator Target Penjualan Harian",
        description: "Ubah target omzet bulanan menjadi target omzet dan jumlah transaksi setiap hari buka.",
        method: "Omzet per hari = omzet bulanan ÷ hari buka. Perkiraan transaksi = omzet per hari ÷ rata-rata nilai struk. Target minimum dibulatkan ke atas.",
        fields: &[
            Field::money("monthly_revenue_target_idr", "Target omzet bulanan (Rp)", 30_000_000),
            Field("average_ticket_idr", "Rata-rata nilai transaksi (Rp)", 50_000, 1, 1_000_000_000_000),
            Field("trading_days", "Hari buka dalam satu bulan", 26, 1, 31),
        ],
        results: &[
            ("minimum_daily_revenue_idr", "Omzet minimum per hari buka", "idr"),
            ("minimum_daily_transactions", "Transaksi minimum per hari buka", "count"),
        ],
    },
    Tool {
        path: "/tools/kalkulator-ekspansi",
        api: "outlet-expansion",
        name: "Simulasi Ekspansi Outlet",
        description: "Uji skenario biaya pembukaan, kontribusi penjualan, dan waktu pengembalian modal sederhana.",
        method: "Biaya awal = penyiapan outlet + stok awal. Proyeksi laba = omzet × margin kontribusi − biaya tetap. Payback membagi biaya awal dengan proyeksi laba bulanan positif. Uji juga skenario penjualan yang lebih rendah.",
        fields: &[
            Field::money("setup_idr", "Biaya penyiapan outlet (Rp)", 50_000_000),
            Field::money("initial_stock_idr", "Biaya stok awal (Rp)", 10_000_000),
            Field::money("monthly_revenue_idr", "Omzet bulanan perkiraan (Rp)", 30_000_000),
            Field::money("monthly_fixed_cost_idr", "Biaya tetap bulanan (Rp)", 8_000_000),
            Field("contribution_margin_pct", "Margin kontribusi (%)", 40, 0, 100),
        ],
        results: &[
            ("initial_cost_idr", "Biaya awal", "idr"),
            ("projected_monthly_operating_profit_idr", "Proyeksi laba operasional bulanan", "idr"),
            ("estimated_payback_months", "Estimasi bulan pengembalian biaya awal", "month"),
        ],
    },
    Tool {
        path: "/tools/kalkulator-kebutuhan-modal",
        api: "capital-requirement",
        name: "Kalkulator Kebutuhan Modal",
        description: "Perkirakan biaya awal dan dana cadangan yang masih perlu disiapkan untuk rencana usaha.",
        method: "Kebutuhan modal = biaya awal + cadangan untuk menutup defisit bulanan. Kekurangan dana dihitung setelah memperhitungkan kas yang sudah disiapkan. Tambahkan biaya yang khusus untuk usahamu ke estimasi.",
        fields: &[
            Field::money("opening_cost_idr", "Biaya awal (Rp)", 40_000_000),
            Field::money("available_cash_idr", "Kas yang sudah disiapkan (Rp)", 15_000_000),
            Field::money("monthly_inflows_idr", "Kas masuk per bulan (Rp)", 7_000_000),
            Field::money("monthly_outflows_idr", "Kas keluar per bulan (Rp)", 10_000_000),
            Field("reserve_months", "Target cadangan (bulan)", 3, 1, 24),
        ],
        results: &[
            ("operating_reserve_idr", "Cadangan operasional", "idr"),
            ("total_capital_needed_idr", "Perkiraan kebutuhan modal total", "idr"),
            ("funding_gap_idr", "Dana yang masih perlu disiapkan", "idr"),
        ],
    },
];

pub fn paths() -> impl Iterator<Item = &'static str> {
    TOOLS.iter().map(|tool| tool.path)
}

pub fn render_cards() -> String {
    let mut cards = String::new();
    for tool in TOOLS {
        let _ = write!(
            cards,
            r#"<a href="{}" class="rounded-2xl border border-slate-200 bg-white p-6 hover:border-teal-600 space-y-1.5"><h2 class="text-lg font-bold">{}</h2><p class="text-sm text-slate-600">{}</p></a>"#,
            tool.path,
            escape_html(tool.name),
            escape_html(tool.description)
        );
    }
    cards
}

pub fn render_page(origin: &str, slug: &str) -> Option<String> {
    let tool = TOOLS
        .iter()
        .find(|tool| tool.path.strip_prefix("/tools/") == Some(slug))?;
    let mut fields = String::new();
    for Field(key, label, example, min, max) in tool.fields {
        let _ = write!(
            fields,
            r#"<label class="block text-sm font-semibold">{}<input type="number" name="{key}" min="{min}" max="{max}" value="{example}" step="1" inputmode="numeric" required class="mt-1 w-full rounded-lg border border-slate-300 bg-white p-2 text-base tabular-nums"></label>"#,
            escape_html(label)
        );
    }
    let mut outputs = String::new();
    for (key, label, unit) in tool.results {
        let _ = write!(
            outputs,
            r#"<div class="flex items-center justify-between gap-4 border-t border-slate-200 py-3"><dt>{}</dt><dd data-result="{key}" data-unit="{unit}" class="text-right font-extrabold tabular-nums"></dd></div>"#,
            escape_html(label)
        );
    }
    let title = format!("{} | New System POS", tool.name);
    let body = format!(
        r#"
<article class="site-frame site-detail">
  <nav aria-label="Breadcrumb"><a href="/tools">Kalkulator Bisnis</a> <span aria-hidden="true">/</span> {name}</nav>
  <header><h1>{name}</h1><p>{description}</p></header>
  <section aria-labelledby="planning-assumptions"><h2 id="planning-assumptions">Asumsi perhitungan</h2>
    <p>{method}</p>
    <p class="mt-2">Hasil adalah estimasi dari angka yang kamu masukkan. Data perhitungan dipakai untuk simulasi ini.</p>
  </section>
  <noscript><p class="mt-4">Aktifkan JavaScript untuk menghitung simulasi.</p></noscript>
  <form id="planning-tool" data-endpoint="{api}" hidden class="mt-6 max-w-3xl space-y-4 rounded-xl border border-slate-200 bg-white p-4 sm:p-6">
    <div class="grid gap-3 sm:grid-cols-2">{fields}</div>
    <button type="submit" class="site-btn site-btn-primary">Hitung Simulasi</button>
    <p id="planning-status" role="status"></p>
    <section id="planning-results" hidden aria-label="Hasil simulasi">
      <dl class="text-sm">{outputs}</dl>
    </section>
  </form>
</article>
<script src="/site/planning.js" defer></script>"#,
        name = escape_html(tool.name),
        description = escape_html(tool.description),
        method = escape_html(tool.method),
        api = tool.api
    );
    Some(render_layout(
        origin,
        &PageMeta {
            title: &title,
            description: tool.description,
            canonical_path: tool.path,
            og_type: "website",
            json_ld: None,
        },
        &body,
    ))
}
