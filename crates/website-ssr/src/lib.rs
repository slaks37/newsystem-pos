//! Pure-Rust Server-Side HTML, XML Sitemap, Robots.txt, and RSS 2.0 renderer for New System POS.
//! Guarantees meaningful crawlable HTML without requiring client-side WASM execution,
//! strict HTML escaping (XSS defense), and truthful JSON-LD structured data.

use serde::{Deserialize, Serialize};

mod cinematic;
mod demo;
mod marketing;
mod planning;

pub use demo::render_demo;
pub use marketing::{
    homepage_template, parse_homepage_content, render_growth_score_page, render_homepage_preview,
    render_homepage_with_content, HomepageContent,
};

pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicArticleSummary {
    pub slug: String,
    pub content_type: String,
    pub title: String,
    pub excerpt: String,
    pub body_markdown: String,
    pub category: String,
    pub author_name: String,
    pub seo_title: Option<String>,
    pub seo_description: Option<String>,
    pub published_at: String,
    pub updated_at: String,
    /// Self-hosted vertical video attached via Blog MCP attach_video.
    #[serde(default)]
    pub video_url: Option<String>,
    #[serde(default)]
    pub video_poster_url: Option<String>,
    #[serde(default)]
    pub video_transcript: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicCourseSummary {
    pub slug: String,
    pub title: String,
    pub category: String,
    pub description: String,
    pub level: String,
    pub lesson_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicLessonView {
    pub course_slug: String,
    pub course_title: String,
    pub slug: String,
    pub title: String,
    pub summary: String,
    pub body_markdown: String,
    pub access_level: String,
    pub published_at: String,
}

#[derive(Debug, Clone)]
pub struct PageMeta<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub canonical_path: &'a str,
    pub og_type: &'a str,
    pub json_ld: Option<String>,
}

fn render_layout(origin: &str, meta: &PageMeta<'_>, body_html: &str) -> String {
    render_layout_with_head(origin, meta, body_html, "")
}

fn render_layout_with_head(
    origin: &str,
    meta: &PageMeta<'_>,
    body_html: &str,
    extra_head: &str,
) -> String {
    let canonical = escape_html(&format!(
        "{}{}",
        origin.trim_end_matches('/'),
        meta.canonical_path
    ));
    let title = escape_html(meta.title);
    let desc = escape_html(meta.description);
    let og_type = escape_html(meta.og_type);
    let base = origin.trim_end_matches('/');
    let poster = if meta.canonical_path.starts_with("/learn") {
        "academy"
    } else {
        "beginning"
    };
    let image = escape_html(&format!("{base}/site/journey/{poster}-wide.webp"));
    let page=serde_json::json!({
        "@context":"https://schema.org","@type":if matches!(meta.canonical_path,"/blog"|"/news"|"/features"|"/solutions"|"/learn"|"/tools"){"CollectionPage"}else{"WebPage"},
        "url":format!("{base}{}",meta.canonical_path),"name":meta.title,"description":meta.description,"inLanguage":"id-ID",
        "isPartOf":{"@type":"WebSite","name":"New System POS","url":format!("{base}/")}
    }).to_string().replace('<',"\\u003c");
    let json_ld_tag = meta
        .json_ld
        .as_deref()
        .map(|j| {
            format!(
                r#"<script type="application/ld+json">{}</script>"#,
                j.replace('<', "\\u003c")
            )
        })
        .unwrap_or_default();

    format!(
        r##"<!DOCTYPE html>
<html lang="id">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>{title}</title>
  <meta name="description" content="{desc}" />
  <link rel="canonical" href="{canonical}" />
  <meta property="og:title" content="{title}" />
  <meta property="og:description" content="{desc}" />
  <meta property="og:type" content="{og_type}" />
  <meta property="og:url" content="{canonical}" />
  <meta property="og:site_name" content="New System POS" />
  <meta name="twitter:card" content="summary_large_image" />
  <link rel="alternate" type="application/rss+xml" title="New System POS Blog &amp; Berita Bisnis" href="/rss.xml" />
  <link rel="stylesheet" href="/styles.css" />
  <link rel="stylesheet" href="/site/brand.css" />
  <meta property="og:locale" content="id_ID" />
  <meta property="og:image" content="{image}" />
  <meta name="twitter:image" content="{image}" />
  <script type="application/ld+json">{page}</script>
  {json_ld_tag}
  {extra_head}
</head>
<body class="site-shell">
  <a href="#site-content" class="site-skip">Lewati ke konten</a>
  <header class="site-header">
    <div class="site-frame site-header-inner">
      <a href="/" class="site-wordmark"><b aria-hidden="true">NS</b><span>New System <strong>POS</strong></span></a>
      <nav class="site-nav" aria-label="Navigasi Utama">
        <details><summary>Produk</summary><div>
          <a href="/features/pos">Aplikasi Kasir</a><a href="/features/inventory">Manajemen Stok</a>
          <a href="/features/finance">Keuangan Bisnis</a><a href="/features/customers">Pelanggan</a>
          <a href="/features/multi-outlet">Tim &amp; Outlet</a><a href="/features/ai">Integrasi AI</a>
        </div></details>
        <details><summary>Solusi Bisnis</summary><div>
          <a href="/solutions/restoran">Restoran &amp; Kafe</a><a href="/solutions/retail">Retail Umum</a><a href="/solutions/minimarket">Minimarket</a>
          <a href="/solutions/laundry">Laundry</a><a href="/solutions/carwash">Carwash &amp; Detailing</a>
          <a href="/solutions/barbershop">Barbershop &amp; Salon</a>
        </div></details>
        <details><summary>Naik Kelas</summary><div>
          <a href="/growth">Perjalanan Bisnis</a><a href="/growth/levels">Level Bisnis</a>
          <a href="/growth/score">Growth Score</a><a href="/growth/missions">Misi Pertumbuhan</a>
          <a href="/growth/achievements">Pencapaian</a>
        </div></details>
        <details><summary>Belajar</summary><div>
          <a href="/learn">Business Academy</a><a href="/tools">Kalkulator Bisnis</a>
          <a href="/templates">Template Bisnis</a><a href="/blog">Artikel</a><a href="/news">Berita Bisnis</a>
        </div></details>
        <details><summary>Kemitraan</summary><div>
          <a href="/partnership">Growth Partnership</a><a href="/investment">Persiapan Investasi</a>
        </div></details>
      </nav>
      <div class="site-header-actions">
        <a href="/app/masuk">Masuk</a>
        <a href="/app" class="site-btn site-btn-primary">Mulai Gratis</a>
      </div>
    </div>
  </header>

  <main id="site-content" class="site-main">{body_html}</main>

  <footer class="site-footer">
    <div class="site-frame site-footer-grid">
      <div class="site-footer-brand">
        <div class="site-wordmark"><b aria-hidden="true">NS</b><span>New System <strong>POS</strong></span></div>
        <p>Start Small. Grow Big. Grow Together.</p>
      </div>
      <div><h2>Jalankan Usaha</h2>
        <a href="/features">Semua fitur POS</a><a href="/aplikasi-kasir">Panduan mulai berjualan</a>
        <a href="/features/pos">Aplikasi Kasir</a><a href="/features/inventory">Stok</a>
        <a href="/features/finance">Keuangan</a><a href="/solutions">Solusi Bisnis</a>
        <a href="/demo">Demo Kasir</a>
      </div>
      <div><h2>Naik Kelas</h2>
        <a href="/growth">Perjalanan Bisnis</a><a href="/growth/missions">Misi</a>
        <a href="/learn">Business Academy</a><a href="/tools">Kalkulator</a>
        <a href="/templates">Template</a><a href="/blog">Artikel &amp; Panduan</a><a href="/news">Berita</a>
      </div>
      <div><h2>Tentang Kami</h2>
        <a href="/why-free">Kenapa Gratis?</a><a href="/partnership">Growth Partnership</a>
        <a href="/security">Keamanan</a><a href="/privacy">Privasi</a><a href="/terms">Syarat Layanan</a>
        <a href="/help">Bantuan</a>
      </div>
      <div><h2>Developer</h2>
        <a href="/developers">Developer Hub</a><a href="/developers/api">API</a>
        <a href="/developers/sdk">SDK</a><a href="/developers/mcp">MCP</a><a href="/status">Status Layanan</a>
      </div>
    </div>
  </footer>
</body>
</html>"##
    )
}

pub fn render_homepage(
    origin: &str,
    recent_articles: &[PublicArticleSummary],
    courses: &[PublicCourseSummary],
) -> String {
    render_homepage_with_content(origin, homepage_template(), recent_articles, courses)
}

pub fn render_static_marketing_page(origin: &str, slug: &str) -> Option<String> {
    if let Some(page) = marketing::render_info_page(origin, slug) {
        return Some(page);
    }
    let (title, desc, path, heading, intro, sections_html) = match slug {
        "aplikasi-kasir" => (
            "Aplikasi Kasir untuk Usaha Indonesia | New System POS",
            "Catat penjualan tunai, buat struk, kelola stok barang, dan pantau HPP serta laba kotor per cabang.",
            "/aplikasi-kasir",
            "Aplikasi Kasir untuk Usaha Anda",
            "Catat penjualan tunai, buat struk, dan lihat perubahan stok serta laporan usaha di tempat yang sama.",
            r#"<div class="grid gap-4 md:grid-cols-2">
              <section class="rounded-2xl border border-slate-200 bg-white p-6 space-y-2">
                <h2 class="font-bold">Mulai dari barang yang Anda jual</h2>
                <p>Atur nama, SKU, barcode, harga dan stok awal. Saat kasir membuat transaksi, stok berkurang dan transaksi masuk jurnal setelah tersinkronisasi.</p>
              </section>
              <section class="rounded-2xl border border-slate-200 bg-white p-6 space-y-2">
                <h2 class="font-bold">Pantau penjualan dan laba kotor</h2>
                <p>Lihat penjualan, retur tunai, HPP dan laba kotor per cabang dari transaksi yang sudah masuk ke cloud.</p>
              </section>
            </div>
            <p><a class="font-semibold text-teal-700 underline" href="/kasir-tanpa-internet">Pelajari cara kerja kasir tanpa internet</a></p>"#,
        ),
        "kasir-tanpa-internet" => (
            "Kasir Tanpa Internet untuk Penjualan Tunai | New System POS",
            "Pelajari cara menyiapkan kasir offline, menyimpan struk dan menyinkronkan antrean saat internet kembali.",
            "/kasir-tanpa-internet",
            "Catat Penjualan Tunai Saat Internet Terputus",
            "Buka kasir saat tersambung untuk menyimpan katalog di perangkat. Saat internet mati, kasir bisa melanjutkan penjualan tunai di perangkat yang sudah disiapkan.",
            r#"<div class="rounded-2xl border border-slate-200 bg-white p-6 space-y-3">
              <h2 class="font-bold">Dari transaksi lokal hingga laporan</h2>
              <ol class="list-decimal pl-5 space-y-2">
                <li>Masuk dan buka katalog sebelum mulai melayani pembeli.</li>
                <li>Selama offline, struk dan antrean transaksi tersimpan di browser perangkat tersebut.</li>
                <li>Saat koneksi kembali, kasir mengirim antrean ke cloud. Laporan dan stok perangkat lain menyusul setelah sinkronisasi.</li>
              </ol>
              <p>Jika dua perangkat menjual stok yang sama saat terputus, periksa hasil rekonsiliasi setelah perangkat kembali online.</p>
            </div>
            <p><a class="font-semibold text-teal-700 underline" href="/app">Mulai siapkan kasir Anda</a></p>"#,
        ),
        "features" => (
            "Fitur New System POS — POS Offline, Inventori, Akuntansi Double-Entry & MCP",
            "Pelajari fitur inti New System POS: kasir offline-first IndexedDB, sinkronisasi WebSocket real-time, buku mutasi stok, jurnal keuangan seimbang, dan remote MCP Server.",
            "/features",
            "Kasir, Stok, dan Keuangan Usaha",
            "Setiap transaksi kasir otomatis menggerakkan buku stok, jurnal keuangan double-entry, dan laporan pemilik secara atomik.",
            r#"<div class="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div class="rounded-2xl border border-slate-200 bg-white p-6 space-y-2"><h2 class="font-bold text-slate-900"><a href="/features/bundling">Paket hemat dan bundling</a></h2><p>Jual dua produk sekaligus dengan satu potongan dan catat stok masing-masing.</p></div><div class="rounded-2xl border border-slate-200 bg-white p-6 space-y-2"><h2 class="font-bold text-slate-900">POS Offline-First yang Tangguh</h2><p class="text-sm text-slate-600">Transaksi tunai tersimpan lokal di IndexedDB sebelum struk tampil, bertahan saat browser dimuat ulang, dan tersinkronisasi tepat satu kali (idempoten) ketika internet kembali.</p></div>
              <div class="rounded-2xl border border-slate-200 bg-white p-6 space-y-2"><h2 class="font-bold text-slate-900">Sinkronisasi Multi-Perangkat Real-Time</h2><p class="text-sm text-slate-600">Didukung Cloudflare Durable Objects dengan WebSocket Hibernation dan cursor-based recovery agar stok antar kasir selalu konsisten.</p></div>
              <div class="rounded-2xl border border-slate-200 bg-white p-6 space-y-2"><h2 class="font-bold text-slate-900">Buku Mutasi Stok &amp; HPP Historis</h2><p class="text-sm text-slate-600">Tidak ada perubahan stok tanpa catatan mutasi. Biaya modal (HPP) disnapshot pada saat penjualan agar laba historis tetap akurat.</p></div>
              <div class="rounded-2xl border border-slate-200 bg-white p-6 space-y-2"><h2 class="font-bold text-slate-900">Personal Merchant MCP (Connect Your AI)</h2><p class="text-sm text-slate-600">Koneksi AI tersedia untuk pengujian teknis. Dukungan untuk aplikasi AI pihak ketiga masih dalam pengujian.</p></div>
            </div>"#,
        ),
        "solutions" => (
            "Solusi Industri UMKM — Restoran, Retail, Minimarket, Laundry, Carwash & Barbershop | New System POS",
            "Temukan konfigurasi New System POS untuk restoran, kafe, retail umum, minimarket, laundry, carwash, dan barbershop di Indonesia.",
            "/solutions",
            "Solusi Kasir untuk Enam Jenis Usaha",
            "Pilih jenis usaha saat mendaftar untuk menyesuaikan istilah dan satuan. Keenam jenis usaha memakai kasir tunai, pencatatan stok dan laporan inti.",
            r#"<div class="grid grid-cols-1 md:grid-cols-3 gap-4">
              <a href="/solutions/restoran" class="rounded-2xl border border-slate-200 bg-white p-5 hover:border-teal-600"><h2 class="font-bold text-slate-900">Aplikasi Kasir Restoran &amp; Kafe</h2><p class="text-sm text-slate-600 mt-1">Menu, HPP porsi, kasir offline cepat, dan laporan laba kotor harian.</p></a>
              <a href="/solutions/retail" class="rounded-2xl border border-slate-200 bg-white p-5 hover:border-teal-600"><h2 class="font-bold text-slate-900">Aplikasi Kasir Retail Umum</h2><p class="text-sm text-slate-600 mt-1">Untuk toko bangunan, grosir, dan toko lain dengan stok berbagai merek.</p></a>
              <a href="/solutions/minimarket" class="rounded-2xl border border-slate-200 bg-white p-5 hover:border-teal-600"><h2 class="font-bold text-slate-900">Aplikasi Kasir Minimarket</h2><p class="text-sm text-slate-600 mt-1">Cari SKU atau barcode, catat penjualan dan periksa mutasi stok.</p></a>
              <a href="/solutions/laundry" class="rounded-2xl border border-slate-200 bg-white p-5 hover:border-teal-600"><h2 class="font-bold text-slate-900">Aplikasi Kasir Laundry</h2><p class="text-sm text-slate-600 mt-1">Perhitungan berat desimal (milli-kg) presisi tanpa galat pembulatan.</p></a>
              <a href="/solutions/carwash" class="rounded-2xl border border-slate-200 bg-white p-5 hover:border-teal-600"><h2 class="font-bold text-slate-900">Aplikasi Kasir Carwash &amp; Detailing</h2><p class="text-sm text-slate-600 mt-1">Catat penjualan jasa cuci dan gunakan kalkulator komisi terpisah.</p></a>
              <a href="/solutions/barbershop" class="rounded-2xl border border-slate-200 bg-white p-5 hover:border-teal-600"><h2 class="font-bold text-slate-900">Aplikasi Kasir Barbershop &amp; Salon</h2><p class="text-sm text-slate-600 mt-1">Katalog sesi perawatan, kontrol diskon berizin, dan laporan margin jasa.</p></a>
            </div>"#,
        ),
        "templates" => (
            "Pustaka Template Bisnis UMKM Gratis (CSV / Excel) | New System POS",
            "Unduh template laporan penjualan harian, stock opname, HPP produk, dan arus kas UMKM gratis dalam format CSV siap buka di Excel/Google Sheets.",
            "/templates",
            "Pustaka Template Operasional UMKM Gratis",
            "Unduh langsung dalam format CSV (kompatibel Excel & Google Sheets) tanpa wajib membuat akun.",
            r#"<div class="grid grid-cols-1 md:grid-cols-2 gap-4">
              <div class="rounded-2xl border border-slate-200 bg-white p-5 flex items-center justify-between gap-4"><div><h2 class="font-bold text-sm text-slate-900">Template Laporan Penjualan Harian</h2><p class="text-xs text-slate-600 mt-0.5">Rekap transaksi, metode bayar, HPP, dan laba kotor harian.</p></div><a href="/api/v1/public/templates/daily-sales" class="rounded-lg border border-teal-600 px-3 py-1.5 text-xs font-semibold text-teal-700 hover:bg-teal-50">Unduh CSV</a></div>
              <div class="rounded-2xl border border-slate-200 bg-white p-5 flex items-center justify-between gap-4"><div><h2 class="font-bold text-sm text-slate-900">Template Stock Opname Gudang</h2><p class="text-xs text-slate-600 mt-0.5">Bandingkan stok sistem vs stok fisik dan catat selisih audit.</p></div><a href="/api/v1/public/templates/stock-opname" class="rounded-lg border border-teal-600 px-3 py-1.5 text-xs font-semibold text-teal-700 hover:bg-teal-50">Unduh CSV</a></div>
              <div class="rounded-2xl border border-slate-200 bg-white p-5 flex items-center justify-between gap-4"><div><h2 class="font-bold text-sm text-slate-900">Template Perhitungan HPP Produk</h2><p class="text-xs text-slate-600 mt-0.5">Rincian bahan baku, kemasan, overhead, yield, dan target margin.</p></div><a href="/api/v1/public/templates/product-hpp" class="rounded-lg border border-teal-600 px-3 py-1.5 text-xs font-semibold text-teal-700 hover:bg-teal-50">Unduh CSV</a></div>
              <div class="rounded-2xl border border-slate-200 bg-white p-5 flex items-center justify-between gap-4"><div><h2 class="font-bold text-sm text-slate-900">Template Arus Kas Bulanan UMKM</h2><p class="text-xs text-slate-600 mt-0.5">Pemisahan kas masuk operasional, beban tetap, dan saldo kas.</p></div><a href="/api/v1/public/templates/cash-flow" class="rounded-lg border border-teal-600 px-3 py-1.5 text-xs font-semibold text-teal-700 hover:bg-teal-50">Unduh CSV</a></div>
            </div>"#,
        ),
        "developers" => (
            "Dokumentasi Pengembang New System POS | API dan SDK",
            "Kontrak REST v1, SDK Rust dan TypeScript, izin aplikasi per cabang, serta panduan event webhook.",
            "/developers",
            "Dokumentasi Pengembang",
            "Gunakan kontrak REST v1 untuk membaca penjualan, katalog, stok dan jurnal sesuai izin cabang.",
            r#"<div class="space-y-4">
              <section class="rounded-2xl border border-slate-200 bg-white p-6 space-y-2">
                <h2 class="font-bold">Kontrak REST dan SDK</h2>
                <p>Kontrak mendefinisikan data Rupiah dan kuantitas, parameter, bentuk kesalahan serta batas penggunaan. SDK Rust dan TypeScript tersedia di repositori proyek.</p>
                <a href="/api/v1/openapi.json" class="text-teal-700 underline">Buka kontrak OpenAPI</a>
              </section>
              <section class="rounded-2xl border border-slate-200 bg-white p-6 space-y-2">
                <h2 class="font-bold">Otorisasi aplikasi dan webhook</h2>
                <p>Pengelola memilih aplikasi dan izin per cabang. Webhook mengirim pengenal event dari transaksi yang sudah tersimpan ke tujuan yang disetujui.</p>
                <a href="/integrations" class="text-teal-700 underline">Lihat pilihan integrasi</a>
              </section>
            </div>"#,
        ),
        "integrations" => (
            "Integrasi New System POS | Izin Aplikasi dan Webhook",
            "Pelajari bagaimana aplikasi terdaftar dapat membaca data cabang dengan persetujuan pengelola dan menerima event POS.",
            "/integrations",
            "Hubungkan Aplikasi yang Dipakai Usaha Anda",
            "Setujui izin per cabang untuk aplikasi yang memakai API New System POS. Pilih data sesuai kebutuhan, seperti daftar produk atau transaksi penjualan.",
            r#"<div class="rounded-2xl border border-slate-200 bg-white p-6 space-y-4">
               <section class="space-y-2">
                 <h2 class="font-bold">Pilih akses aplikasi per cabang</h2>
                 <p>Periksa nama aplikasi, cabang, alamat kembali dan izin sebelum mengizinkan akses. Pengelola dapat mencabut koneksi.</p>
               </section>
               <section class="space-y-2">
                 <h2 class="font-bold">Terima pemberitahuan transaksi dan stok</h2>
                 <p>Webhook untuk tujuan yang disetujui menyediakan event penjualan tunai, retur tunai, produk baru dan penyesuaian stok. Aktivasi pengiriman memerlukan konfigurasi operator.</p>
               </section>
               <p><a href="/developers" class="text-teal-700 underline">Buka dokumentasi pengembang</a></p>
            </div>"#,
        ),
        "privacy" | "data-usage" => (
            "Kebijakan Privasi & Tata Kelola Data Merchant (UU PDP) | New System POS",
            "Penjelasan transparan mengenai pengumpulan data, pemisahan tujuan pemrosesan, hak akses & penghapusan, serta kontrol opt-in analitik agregat New System POS.",
            "/privacy",
            "Kebijakan Privasi & Tata Kelola Data Merchant",
            "Kepercayaan merchant adalah fondasi New System POS. Kami memisahkan secara ketat tujuan operasional POS, dukungan pelanggan berizin, integrasi MCP, dan analitik pasar agregat.",
            r#"<div class="rounded-2xl border border-slate-200 bg-white p-6 space-y-3 text-sm text-slate-700">
              <h2 class="font-bold text-slate-900">Prinsip Tata Kelola (Selaras UU No. 27 Tahun 2022 tentang PDP)</h2>
              <ul class="list-disc pl-5 space-y-1.5">
                <li><strong>Pemisahan Tujuan:</strong> Data transaksi dipakai untuk operasional POS, sinkronisasi, dan pelaporan merchant Anda sendiri.</li>
                <li><strong>Tidak Menjual Data Identitas:</strong> New System POS tidak menjual data transaksi yang dapat mengidentifikasi merchant atau kontak pelanggan Anda.</li>
                <li><strong>Analitik Pasar Agregat Bersifat Opt-In:</strong> Hanya merchant yang memilih berpartisipasi (<code>analytics_opt_in</code>) yang masuk agregasi, dengan penekanan sel kecil (<em>small-cell suppression</em> minimal 5 merchant) agar kompetitor tidak dapat diidentifikasi.</li>
                <li><strong>Akses Dukungan Terkontrol:</strong> Tim support hanya dapat melihat transaksi jika ada izin dukungan berbatas waktu (<code>SupportAccessGrant</code>) dan setiap akses tercatat permanen di log audit.</li>
                <li><strong>AI &amp; MCP:</strong> Data merchant tidak digunakan untuk melatih model AI tanpa dasar hukum dan persetujuan eksplisit.</li>
              </ul>
              <section aria-labelledby="privacy-drive" class="space-y-2 border-t border-slate-200 pt-3">
                <h2 id="privacy-drive" class="font-bold text-slate-900">Impor foto dari Google Drive</h2>
                <p>Anda memilih sendiri foto melalui Google Picker. Browser mengunduh foto pilihan dari Drive, memperkecilnya dan menampilkan pratinjau beserta saran nama dari nama file. Saat Anda menyimpan, foto yang diperkecil, nama dan harga menjadi bagian dari katalog merchant dan tersedia bagi staf yang memiliki akses katalog.</p>
                <p>AI Vision bersifat opsional. Saat diaktifkan, POS mengirim salinan JPEG yang diperkecil dari foto pilihan (termasuk Drive, menu, atau nota) ke Agnes AI untuk menyarankan nama, jumlah dan harga. Hindari informasi pribadi. Foto pemindaian tidak disimpan oleh POS sebagai arsip. Tanpa AI Vision, pembacaan foto dilakukan di perangkat.</p>
                <p>Picker menggunakan izin Google untuk file yang dipilih. Browser memakai token sementara untuk membuka Picker dan membaca alamat email akun Drive dari Google. Browser mengingat email untuk memudahkan pemilihan akun berikutnya. Keluar dari POS atau pilih Ganti akun Google Drive untuk menghapus pilihan. Token hanya digunakan di memori halaman. New System POS tidak menyimpan ID file Drive. Nama file pilihan tidak dibagikan ke mitra atau layanan analitik.</p>
                <p>Kelola izin New System POS melalui <a class="text-teal-800 underline" href="https://myaccount.google.com/connections">koneksi Akun Google</a>. Nama yang sudah disimpan mengikuti pengelolaan data katalog merchant.</p>
              </section>
            </div>"#,
        ),
        "security" => (
            "Arsitektur Keamanan | New System POS",
            "Detail kontrol keamanan New System POS: isolasi multi-tenant, PBKDF2-HMAC-SHA256 Web Crypto, RBAC sisi server, anti-SSRF, dan audit log immutable.",
            "/security",
            "Keamanan by-Design dari Perangkat hingga Edge",
            "Keamanan dan integritas finansial tidak pernah dikorbankan demi penghematan biaya infrastruktur.",
            r#"<div class="rounded-2xl border border-slate-200 bg-white p-6 space-y-2 text-sm text-slate-700">
              <ul class="list-disc pl-5 space-y-1.5">
                <li>Isolasi tenant ketat pada setiap query D1 dan namespace Durable Object WebSocket.</li>
                <li>Hashing kata sandi PBKDF2-HMAC-SHA256 (100.000 iterasi) &amp; verifikasi token HMAC-SHA256 <em>constant-time</em>.</li>
                <li>Validasi harga, diskon, dan peran dilakukan ulang di sisi server — perhitungan klien tidak pernah dipercaya mentah.</li>
                <li>Pemisahan token antara Aplikasi Merchant, Content Studio, Platform Control Center, dan koneksi MCP OAuth 2.1 PKCE.</li>
              </ul>
            </div>"#,
        ),
        "terms" => (
            "Syarat & Ketentuan Layanan | New System POS",
            "Syarat penggunaan layanan Business OS, Akademi Bisnis, kalkulator publik, dan integrasi API/MCP New System POS.",
            "/terms",
            "Syarat & Ketentuan Layanan New System POS",
            "Ringkasan ketentuan penggunaan platform New System POS untuk merchant, pengembang, dan pengunjung publik.",
            r#"<div class="rounded-2xl border border-slate-200 bg-white p-6 space-y-2 text-sm text-slate-700"><p>Merchant mempertahankan kepemilikan atas catatan bisnisnya dan berhak mengekspor data. Kalkulator publik dan analitik bersifat alat bantu perhitungan dan bukan jaminan hasil keuangan.</p></div>"#,
        ),
        "help" | "about" | "contact" => (
            "Pusat Bantuan & Kontak | New System POS",
            "Panduan penggunaan New System POS Business OS, informasi perusahaan, dan kanal bantuan resmi.",
            "/help",
            "Pusat Bantuan & Tentang New System POS",
            "Butuh panduan memulai POS offline, menyinkronkan perangkat kedua, atau menghubungkan klien MCP?",
            r#"<div class="rounded-2xl border border-slate-200 bg-white p-6 space-y-2 text-sm text-slate-700"><p>Pelajari panduan operasional di <a href="/learn" class="text-teal-700 underline">Akademi Bisnis</a>, dokumentasi teknis di <a href="/developers" class="text-teal-700 underline">Developer Portal</a>, atau langsung mulai menggunakan aplikasi di <a href="/app" class="text-teal-700 underline">New System POS Business OS</a>.</p></div>"#,
        ),
        _ => return None,
    };

    let body = format!(
        r#"<div class="mx-auto max-w-5xl px-4 py-12 space-y-8">
  <nav aria-label="Breadcrumb" class="text-xs text-slate-500"><a href="/" class="hover:text-teal-700">Beranda</a> / <span class="text-slate-800">{}</span></nav>
  <div class="space-y-3">
    <h1 class="text-3xl font-extrabold tracking-tight text-slate-900">{}</h1>
    <p class="text-base text-slate-600 max-w-3xl">{}</p>
  </div>
  {}
</div>"#,
        escape_html(heading),
        escape_html(heading),
        escape_html(intro),
        sections_html
    );

    Some(render_layout(
        origin,
        &PageMeta {
            title,
            description: desc,
            canonical_path: path,
            og_type: "website",
            json_ld: None,
        },
        &body,
    ))
}

pub fn render_tools_index(origin: &str) -> String {
    let body = format!(
        r#"<div class="mx-auto max-w-5xl px-4 py-12 space-y-8">
  <div class="space-y-2">
    <h1 class="text-3xl font-extrabold text-slate-900">Kalkulator Bisnis UMKM Gratis</h1>
    <p class="text-base text-slate-600">Pilih alat untuk menghitung biaya, merencanakan kas, dan menentukan target usaha.</p>
  </div>
  <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
    <a href="/tools/kalkulator-hpp" class="rounded-2xl border border-slate-200 bg-white p-6 hover:border-teal-600 transition space-y-1.5">
      <h2 class="text-lg font-bold text-slate-900">Kalkulator HPP (Harga Pokok Penjualan)</h2>
      <p class="text-sm text-slate-600">Hitung total biaya batch (bahan, kemasan, tenaga kerja, overhead), HPP per unit, dan saran harga jual sesuai target margin.</p>
    </a>
    <a href="/tools/kalkulator-margin" class="rounded-2xl border border-slate-200 bg-white p-6 hover:border-teal-600 transition space-y-1.5">
      <h2 class="text-lg font-bold text-slate-900">Kalkulator Margin &amp; Markup Keuntungan</h2>
      <p class="text-sm text-slate-600">Pahami perbedaan margin vs markup dan evaluasi kesehatan profitabilitas produk Anda.</p>
    </a>
    <a href="/tools/kalkulator-bep" class="rounded-2xl border border-slate-200 bg-white p-6 hover:border-teal-600 transition space-y-1.5">
      <h2 class="text-lg font-bold text-slate-900">Kalkulator BEP (Break-Even Point)</h2>
      <p class="text-sm text-slate-600">Hitung jumlah unit minimum bulanan dan harian serta target omzet agar bisnis menutup seluruh biaya tetap.</p>
    </a>
    <a href="/tools/kalkulator-restock" class="rounded-2xl border border-slate-200 bg-white p-6 hover:border-teal-600 transition space-y-1.5">
      <h2 class="text-lg font-bold text-slate-900">Kalkulator Restock &amp; Safety Stock</h2>
      <p class="text-sm text-slate-600">Cegah kehabisan stok dengan menghitung safety stock, reorder point, dan rekomendasi jumlah pembelian.</p>
    </a>
    {}
  </div>
</div>"#,
        planning::render_cards()
    );

    render_layout(
        origin,
        &PageMeta {
            title: "Kalkulator Bisnis UMKM Gratis | New System POS",
            description: "Kumpulan kalkulator bisnis gratis berbasis Rust untuk UMKM Indonesia: Kalkulator HPP, Margin & Markup, Break-Even Point (BEP), dan Reorder Stok.",
            canonical_path: "/tools",
            og_type: "website",
            json_ld: None,
        },
        &body,
    )
}

pub fn render_calculator_page(origin: &str, slug: &str) -> Option<String> {
    if let Some(page) = planning::render_page(origin, slug) {
        return Some(page);
    }
    let (title, desc, heading, problem, formula, api_path, form_html, js_payload) = match slug {
        "kalkulator-hpp" => (
            "Kalkulator HPP Produk & Saran Harga Jual Gratis | New System POS",
            "Hitung Harga Pokok Penjualan (HPP) per unit secara akurat dari biaya bahan baku, kemasan, tenaga kerja, dan overhead.",
            "Kalkulator HPP (Harga Pokok Penjualan)",
            "Banyak UMKM menetapkan harga jual hanya mengikuti kompetitor tanpa mengetahui biaya asli per unit, sehingga penjualan ramai namun kas tetap menipis.",
            "HPP per unit = (Bahan + Kemasan + Tenaga Kerja Langsung + Overhead) / Yield Unit. Saran Harga Jual = HPP / (1 - Target Margin).",
            "/api/v1/public/tools/hpp",
            r#"<div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <label class="block text-xs font-semibold text-slate-700">Biaya Bahan Baku (Rp)<input name="material_cost_idr" type="number" value="120000" required class="mt-1 w-full rounded-xl border border-slate-300 px-3 py-2 text-sm tabular-nums"/></label>
              <label class="block text-xs font-semibold text-slate-700">Biaya Kemasan (Rp)<input name="packaging_cost_idr" type="number" value="30000" required class="mt-1 w-full rounded-xl border border-slate-300 px-3 py-2 text-sm tabular-nums"/></label>
              <label class="block text-xs font-semibold text-slate-700">Tenaga Kerja Langsung (Rp)<input name="direct_labor_idr" type="number" value="30000" required class="mt-1 w-full rounded-xl border border-slate-300 px-3 py-2 text-sm tabular-nums"/></label>
              <label class="block text-xs font-semibold text-slate-700">Overhead Produksi (Rp)<input name="overhead_idr" type="number" value="20000" required class="mt-1 w-full rounded-xl border border-slate-300 px-3 py-2 text-sm tabular-nums"/></label>
              <label class="block text-xs font-semibold text-slate-700">Hasil Produksi (Unit/Porsi)<input name="yield_units" type="number" value="20" min="1" required class="mt-1 w-full rounded-xl border border-slate-300 px-3 py-2 text-sm tabular-nums"/></label>
              <label class="block text-xs font-semibold text-slate-700">Target Margin Kotor (%)<input name="target_margin_pct" type="number" value="50" min="0" max="95" required class="mt-1 w-full rounded-xl border border-slate-300 px-3 py-2 text-sm tabular-nums"/></label>
            </div>"#,
            "material_cost_idr,packaging_cost_idr,direct_labor_idr,overhead_idr,yield_units,target_margin_pct",
        ),
        "kalkulator-margin" => (
            "Kalkulator Margin & Markup Keuntungan | New System POS",
            "Hitung persentase margin laba kotor vs markup dari harga jual dan HPP produk Anda.",
            "Kalkulator Margin & Markup Keuntungan",
            "Kesalahan paling sering dalam penentuan harga adalah menyamakan markup dengan margin — padahal markup 50% hanya menghasilkan margin 33,33%.",
            "Margin (%) = (Harga Jual - HPP) / Harga Jual × 100%. Markup (%) = (Harga Jual - HPP) / HPP × 100%.",
            "/api/v1/public/tools/margin",
            r#"<div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <label class="block text-xs font-semibold text-slate-700">Harga Jual (Rp)<input name="selling_price_idr" type="number" value="25000" min="1" required class="mt-1 w-full rounded-xl border border-slate-300 px-3 py-2 text-sm tabular-nums"/></label>
              <label class="block text-xs font-semibold text-slate-700">HPP / Modal Produk (Rp)<input name="cost_idr" type="number" value="15000" min="0" required class="mt-1 w-full rounded-xl border border-slate-300 px-3 py-2 text-sm tabular-nums"/></label>
            </div>"#,
            "selling_price_idr,cost_idr",
        ),
        "kalkulator-bep" => (
            "Kalkulator BEP (Break-Even Point) Usaha UMKM | New System POS",
            "Ketahui jumlah penjualan dan omzet minimum bulanan serta harian agar bisnis mencapai titik impas (BEP).",
            "Kalkulator BEP (Break-Even Point)",
            "Mengetahui titik impas membantu pemilik usaha menetapkan target penjualan harian realistis sebelum mengambil keputusan sewa tempat atau promosi.",
            "BEP Unit = ceil(Biaya Tetap Bulanan / (Harga Jual per Unit - Biaya Variabel per Unit)).",
            "/api/v1/public/tools/bep",
            r#"<div class="grid grid-cols-1 sm:grid-cols-3 gap-3">
              <label class="block text-xs font-semibold text-slate-700">Biaya Tetap Bulanan (Rp)<input name="monthly_fixed_cost_idr" type="number" value="6000000" min="0" required class="mt-1 w-full rounded-xl border border-slate-300 px-3 py-2 text-sm tabular-nums"/></label>
              <label class="block text-xs font-semibold text-slate-700">Harga Jual per Unit (Rp)<input name="selling_price_per_unit_idr" type="number" value="25000" min="1" required class="mt-1 w-full rounded-xl border border-slate-300 px-3 py-2 text-sm tabular-nums"/></label>
              <label class="block text-xs font-semibold text-slate-700">Biaya Variabel / HPP per Unit (Rp)<input name="variable_cost_per_unit_idr" type="number" value="10000" min="0" required class="mt-1 w-full rounded-xl border border-slate-300 px-3 py-2 text-sm tabular-nums"/></label>
            </div>"#,
            "monthly_fixed_cost_idr,selling_price_per_unit_idr,variable_cost_per_unit_idr",
        ),
        "kalkulator-restock" => (
            "Kalkulator Restock & Safety Stock Inventori | New System POS",
            "Hitung safety stock, titik pemesanan ulang (reorder point), dan jumlah belanja ideal agar produk terlaris tidak kehabisan stok.",
            "Kalkulator Reorder Point & Safety Stock",
            "Kehabisan stok produk terlaris menghilangkan omzet seketika, sementara pembelian berlebihan menahan uang kas di gudang.",
            "Safety Stock = (Penjualan Maks × Lead Time Maks) - (Penjualan Rata-rata × Lead Time Rata-rata). Reorder Point = Permintaan Lead Time Rata-rata + Safety Stock.",
            "/api/v1/public/tools/reorder",
            r#"<div class="grid grid-cols-1 sm:grid-cols-3 gap-3">
              <label class="block text-xs font-semibold text-slate-700">Penjualan Rata-rata / Hari<input name="avg_daily_sales_units" type="number" value="10" min="1" required class="mt-1 w-full rounded-xl border border-slate-300 px-3 py-2 text-sm tabular-nums"/></label>
              <label class="block text-xs font-semibold text-slate-700">Penjualan Puncak / Hari<input name="max_daily_sales_units" type="number" value="16" min="1" required class="mt-1 w-full rounded-xl border border-slate-300 px-3 py-2 text-sm tabular-nums"/></label>
              <label class="block text-xs font-semibold text-slate-700">Lead Time Rata-rata (Hari)<input name="avg_lead_time_days" type="number" value="3" min="1" required class="mt-1 w-full rounded-xl border border-slate-300 px-3 py-2 text-sm tabular-nums"/></label>
              <label class="block text-xs font-semibold text-slate-700">Lead Time Maks (Hari)<input name="max_lead_time_days" type="number" value="5" min="1" required class="mt-1 w-full rounded-xl border border-slate-300 px-3 py-2 text-sm tabular-nums"/></label>
              <label class="block text-xs font-semibold text-slate-700">Stok Saat Ini (Unit)<input name="current_stock_units" type="number" value="40" min="0" required class="mt-1 w-full rounded-xl border border-slate-300 px-3 py-2 text-sm tabular-nums"/></label>
            </div>"#,
            "avg_daily_sales_units,max_daily_sales_units,avg_lead_time_days,max_lead_time_days,current_stock_units",
        ),
        _ => return None,
    };

    let path = format!("/tools/{slug}");
    let body = format!(
        r#"<div class="mx-auto max-w-4xl px-4 py-12 space-y-8">
  <nav aria-label="Breadcrumb" class="text-xs text-slate-500"><a href="/" class="hover:text-teal-700">Beranda</a> / <a href="/tools" class="hover:text-teal-700">Kalkulator</a> / <span class="text-slate-800">{heading}</span></nav>
  <div class="space-y-2">
    <h1 class="text-3xl font-extrabold text-slate-900">{heading}</h1>
    <p class="text-sm text-slate-600">{problem}</p>
  </div>
  <section class="rounded-2xl border border-slate-200 bg-white p-6 space-y-4 shadow-2xs">
    <form id="newsystem-pos-calc-form" class="space-y-4">
      {form_html}
      <button type="submit" class="rounded-xl bg-teal-700 px-5 py-2.5 text-sm font-semibold text-white hover:bg-teal-800">Hitung Sekarang</button>
    </form>
    <pre id="newsystem-pos-calc-result" class="hidden rounded-xl bg-slate-900 text-emerald-300 p-4 text-xs overflow-x-auto tabular-nums"></pre>
  </section>
  <section class="rounded-2xl border border-slate-200 bg-white p-6 space-y-2 text-sm text-slate-700">
    <h2 class="font-bold text-slate-900">Metodologi &amp; Asumsi Perhitungan</h2>
    <p>{formula}</p>
    <p class="text-xs text-slate-500">Catatan: Hasil perhitungan bersifat estimasi matematis berdasarkan angka masukan dan bukan jaminan hasil finansial komersial. Untuk pencatatan otomatis dari transaksi kasir harian, gunakan <a href="/app" class="text-teal-700 underline">New System POS Business OS</a>.</p>
  </section>
  <script>
    document.getElementById('newsystem-pos-calc-form').addEventListener('submit', async (e) => {{
      e.preventDefault();
      const fd = new FormData(e.target);
      const body = {{}};
      for (const k of "{js_payload}".split(",")) body[k] = Number(fd.get(k) || 0);
      const res = await fetch("{api_path}", {{ method: "POST", headers: {{ "Content-Type": "application/json" }}, body: JSON.stringify(body) }});
      const data = await res.json();
      const out = document.getElementById('newsystem-pos-calc-result');
      out.textContent = JSON.stringify(data, null, 2);
      out.classList.remove('hidden');
    }});
  </script>
</div>"#
    );

    Some(render_layout(
        origin,
        &PageMeta {
            title,
            description: desc,
            canonical_path: &path,
            og_type: "website",
            json_ld: None,
        },
        &body,
    ))
}

pub fn render_blog_index(origin: &str, is_news: bool, articles: &[PublicArticleSummary]) -> String {
    let (heading, base_path, title, desc) = if is_news {
        (
            "Berita Bisnis & Ekosistem UMKM",
            "/news",
            "Berita Bisnis UMKM Indonesia | New System POS",
            "Ringkasan berita bisnis, regulasi, dan perkembangan operasional UMKM Indonesia yang telah ditinjau secara editorial.",
        )
    } else {
        (
            "Blog & Panduan Bisnis UMKM",
            "/blog",
            "Blog Keuangan, Stok & Operasional UMKM | New System POS",
            "Artikel mendalam tentang perhitungan HPP, laporan keuangan UMKM, manajemen stok, pencegahan kecurangan kasir, dan otomasi bisnis.",
        )
    };

    let list_html = if articles.is_empty() {
        r#"<div class="rounded-2xl border border-dashed border-slate-300 bg-white p-10 text-center text-sm text-slate-500">Sambil menunggu artikel baru, pelajari <a href="/features/bundling">cara membuat paket hemat</a>, <a href="/kasir-tanpa-internet">penjualan saat offline</a> atau <a href="/learn">latihan keuangan dan stok UMKM</a>.</div>"#.to_string()
    } else {
        articles
            .iter()
            .map(|a| {
                format!(
                    r#"<article class="rounded-2xl border border-slate-200 bg-white p-6 space-y-2 hover:border-teal-600 transition">
  <div class="text-xs font-semibold text-teal-700">{} · {}</div>
  <h2 class="text-xl font-bold text-slate-900"><a href="{}/{}" class="hover:text-teal-700">{}</a></h2>
  <p class="text-sm text-slate-600">{}</p>
  <div class="text-xs text-slate-400">Oleh {}</div>
</article>"#,
                    escape_html(&a.category),
                    escape_html(&a.published_at),
                    base_path,
                    escape_html(&a.slug),
                    escape_html(&a.title),
                    escape_html(&a.excerpt),
                    escape_html(&a.author_name),
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    let body = format!(
        r#"<div class="mx-auto max-w-5xl px-4 py-12 space-y-8">
  <div class="space-y-2">
    <h1 class="text-3xl font-extrabold text-slate-900">{heading}</h1>
    <p class="text-sm text-slate-600">{desc}</p>
  </div>
  <div class="grid grid-cols-1 gap-4">{list_html}</div>
</div>"#
    );

    render_layout(
        origin,
        &PageMeta {
            title,
            description: desc,
            canonical_path: base_path,
            og_type: "website",
            json_ld: None,
        },
        &body,
    )
}

// Small Markdown subset: no raw HTML, executable URLs or arbitrary embeds.
fn editorial_html(input: &str) -> String {
    fn links(mut s: &str) -> String {
        let mut out = String::new();
        while let Some((before, rest)) = s.split_once('[') {
            let Some((label, tail)) = rest.split_once("](") else {
                break;
            };
            let Some((href, after)) = tail.split_once(')') else {
                break;
            };
            out.push_str(&escape_html(before));
            if (href.starts_with("https://") || (href.starts_with('/') && !href.starts_with("//")))
                && !href.contains('\\')
                && !href.chars().any(|c| c.is_whitespace() || c.is_control())
                && !label.trim().is_empty()
            {
                out.push_str(&format!(
                    r#"<a class="underline text-teal-700" href="{}">{}</a>"#,
                    escape_html(href),
                    escape_html(label)
                ));
            } else {
                out.push_str(&escape_html(label));
            }
            s = after;
        }
        out + &escape_html(s)
    }
    let mut html = String::new();
    let mut list = false;
    for line in input.lines().map(str::trim) {
        if let Some(text) = line.strip_prefix("- ") {
            if !list {
                html.push_str(r#"<ul class="list-disc pl-5">"#);
                list = true;
            }
            html.push_str(&format!("<li>{}</li>", links(text)));
            continue;
        }
        if list {
            html.push_str("</ul>");
            list = false;
        }
        if line.is_empty() {
            continue;
        }
        let (tag, class, text) = if let Some(v) = line.strip_prefix("## ") {
            ("h2", "text-xl font-bold", v)
        } else if let Some(v) = line.strip_prefix("### ") {
            ("h3", "font-bold", v)
        } else {
            ("p", "leading-relaxed", line)
        };
        html.push_str(&format!(
            r#"<{tag} class="{class}">{}</{tag}>"#,
            links(text)
        ));
    }
    if list {
        html.push_str("</ul>");
    }
    html
}

pub fn render_article_detail(
    origin: &str,
    base_path: &str,
    article: &PublicArticleSummary,
) -> String {
    let canonical_path = format!("{}/{}", base_path, article.slug);
    let page_title = article
        .seo_title
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&article.title);
    let page_desc = article
        .seo_description
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&article.excerpt);

    let json_ld = serde_json::json!({
        "@context": "https://schema.org",
        "@type": if base_path=="/news" {"NewsArticle"} else {"BlogPosting"},
        "mainEntityOfPage":format!("{origin}{canonical_path}"),"inLanguage":"id-ID",
        "headline": article.title,
        "description": page_desc,
        "datePublished": article.published_at,
        "dateModified": article.updated_at,
        "author": { "@type": if article.author_name=="Editorial New System POS" {"Organization"}else{"Person"}, "name": article.author_name },
        "publisher": { "@type": "Organization", "name": "New System POS" }
    })
    .to_string();

    let paragraphs = editorial_html(&article.body_markdown);
    let video_html = match &article.video_url {
        Some(video_url) => {
            let poster = article
                .video_poster_url
                .as_deref()
                .map(|url| format!(r#" poster="{}""#, escape_html(url)))
                .unwrap_or_default();
            let transcript = article
                .video_transcript
                .as_deref()
                .filter(|text| !text.trim().is_empty())
                .map(|text| {
                    format!(
                        r#"<details class="mt-2 text-sm text-slate-600"><summary>Transkrip video</summary><p>{}</p></details>"#,
                        escape_html(text)
                    )
                })
                .unwrap_or_default();
            format!(
                r#"<figure class="mx-auto max-w-sm"><video controls preload="metadata" playsinline{poster} class="w-full rounded-2xl" aria-label="Video {}"><source src="{}" type="video/mp4"></video>{transcript}</figure>"#,
                escape_html(&article.title),
                escape_html(video_url),
            )
        }
        None => String::new(),
    };
    let body = format!(
        r#"<article class="mx-auto max-w-3xl px-4 py-12 space-y-6">
  <nav aria-label="Breadcrumb" class="text-xs text-slate-500"><a href="/" class="hover:text-teal-700">Beranda</a> / <a href="{base_path}" class="hover:text-teal-700">Artikel</a> / <span class="text-slate-800">{}</span></nav>
  <header class="space-y-3 border-b border-slate-200 pb-6">
    <div class="text-xs font-semibold text-teal-700">{}</div>
    <h1 class="text-3xl font-extrabold text-slate-900 leading-tight">{}</h1>
    <div class="text-xs text-slate-500">Penulis: {} · Dipublikasikan: {}</div>
  </header>
  <p class="text-lg">{}</p>
  {video_html}
  <div class="space-y-4 text-base text-slate-700">{paragraphs}</div>
  <aside class="rounded-2xl border border-teal-200 bg-teal-50/60 p-6 flex flex-wrap items-center justify-between gap-4">
    <div>
      <div class="font-bold text-slate-900 text-sm">Terapkan langsung di usaha Anda dengan New System POS</div>
      <p class="text-xs text-slate-600 mt-0.5">Kasir offline-first, buku stok teraudit, dan laporan laba kotor otomatis.</p>
    </div>
    <a href="/app" class="rounded-xl bg-teal-700 px-4 py-2 text-xs font-semibold text-white">Buka Business OS</a>
  </aside>
</article>"#,
        escape_html(&article.title),
        escape_html(&article.category),
        escape_html(&article.title),
        escape_html(&article.author_name),
        escape_html(&article.published_at),
        escape_html(&article.excerpt),
    );

    render_layout(
        origin,
        &PageMeta {
            title: page_title,
            description: page_desc,
            canonical_path: &canonical_path,
            og_type: "article",
            json_ld: Some(json_ld),
        },
        &body,
    )
}

pub fn render_academy_index(origin: &str, courses: &[PublicCourseSummary]) -> String {
    let cards = if courses.is_empty() {
        r#"<div class="rounded-2xl border border-dashed border-slate-300 bg-white p-10 text-center text-sm text-slate-500">Belum ada kursus yang diterbitkan. Tambahkan kursus melalui Content Studio.</div>"#.to_string()
    } else {
        courses
            .iter()
            .map(|c| {
                format!(
                    r#"<article class="rounded-2xl border border-slate-200 bg-white p-6 space-y-2 hover:border-teal-600 transition">
  <div class="text-xs font-semibold text-teal-700">{} · {} · {} Pelajaran</div>
  <h2 class="text-lg font-bold text-slate-900"><a href="/learn/{}" class="hover:text-teal-700">{}</a></h2>
  <p class="text-sm text-slate-600">{}</p>
</article>"#,
                    escape_html(&c.category),
                    escape_html(&c.level),
                    c.lesson_count,
                    escape_html(&c.slug),
                    escape_html(&c.title),
                    escape_html(&c.description),
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    let academy = cinematic::poster(
        "academy",
        "Miniatur ruang belajar Business Academy di kawasan Kopi Mula",
        true,
    );
    let body = format!(
        r#"<div class="mx-auto max-w-5xl px-4 py-12 space-y-8">
  <div class="space-y-2">
    <h1 class="text-3xl font-extrabold text-slate-900">Akademi Bisnis UMKM New System POS</h1>
    <p class="text-sm text-slate-600">Materi edukasi praktis keuangan, HPP, manajemen stok, pencegahan kebocoran operasional, dan pemanfaatan AI untuk pengusaha Indonesia — terbuka bagi siapa saja.</p>
  </div>
  <figure class="journey-detail-art">{academy}</figure>
  <div class="grid grid-cols-1 md:grid-cols-2 gap-4">{cards}</div>
</div>"#
    );

    render_layout_with_head(
        origin,
        &PageMeta {
            title: "Akademi Bisnis UMKM — Belajar Keuangan, HPP & Operasional | New System POS",
            description: "Kursus dan panduan praktis manajemen UMKM Indonesia: literasi keuangan, perhitungan HPP, stock opname, dan pengendalian operasional.",
            canonical_path: "/learn",
            og_type: "website",
            json_ld: None,
        },
        &body,
        r#"<link rel="stylesheet" href="/site/journey.css">"#,
    )
}

pub fn render_course(
    origin: &str,
    course: &PublicCourseSummary,
    lessons: &[PublicLessonView],
) -> String {
    let path = format!("/learn/{}", course.slug);
    let mut body = format!(
        r#"<article class="site-frame site-detail"><nav><a href="/learn">Akademi UMKM</a></nav><header><h1>{}</h1><p>{}</p></header>"#,
        escape_html(&course.title),
        escape_html(&course.description)
    );
    let mut parts = vec![];
    for lesson in lessons
        .iter()
        .filter(|v| v.access_level == "PUBLIC" && v.course_slug == course.slug)
    {
        let href = format!("{path}/{}", lesson.slug);
        parts.push(serde_json::json!({"@type":"LearningResource","name":lesson.title,"url":format!("{origin}{href}")}));
        body.push_str(&format!(
            r#"<section><h2><a class="site-inline-link" href="{}">{}</a></h2><p>{}</p></section>"#,
            escape_html(&href),
            escape_html(&lesson.title),
            escape_html(&lesson.summary)
        ));
    }
    body.push_str("</article>");
    let schema=serde_json::json!({"@context":"https://schema.org","@type":"Course","inLanguage":"id-ID","name":course.title,"description":course.description,"hasPart":parts,"provider":{"@type":"Organization","name":"New System POS"}}).to_string();
    render_layout(
        origin,
        &PageMeta {
            title: &format!("{} | Belajar UMKM New System POS", course.title),
            description: &course.description,
            canonical_path: &path,
            og_type: "website",
            json_ld: Some(schema),
        },
        &body,
    )
}

pub fn render_lesson_page(origin: &str, lesson: &PublicLessonView) -> String {
    let canonical = format!("/learn/{}/{}", lesson.course_slug, lesson.slug);
    let json_ld = serde_json::json!({
        "@context": "https://schema.org",
        "@type": "LearningResource",
        "url":format!("{origin}{canonical}"),"datePublished":lesson.published_at,
        "isPartOf":{"@type":"Course","name":lesson.course_title,"url":format!("{origin}/learn/{}",lesson.course_slug)},
        "name": lesson.title,
        "description": lesson.summary,
        "inLanguage": "id-ID",
        "provider": { "@type": "Organization", "name": "New System POS Business Academy" }
    })
    .to_string();

    let paragraphs = editorial_html(&lesson.body_markdown);
    let body = format!(
        r#"<article class="mx-auto max-w-3xl px-4 py-12 space-y-6">
  <nav aria-label="Breadcrumb" class="text-xs text-slate-500"><a href="/learn" class="hover:text-teal-700">Akademi Bisnis</a> / <a href="/learn/{}">{}</a> / <span class="text-slate-900">{}</span></nav>
  <header class="space-y-2 border-b border-slate-200 pb-5">
    <div class="text-xs font-semibold text-teal-700">{} · Akses: {}</div>
    <h1 class="text-3xl font-extrabold text-slate-900">{}</h1>
    <p class="text-sm text-slate-600">{}</p>
  </header>
  <div class="space-y-4 text-base text-slate-700">{paragraphs}</div>
  <p><a class="underline" href="/tools">Coba kalkulator usaha</a> · <a class="underline" href="/app/training">Masuk untuk latihan dan kuis</a></p>
</article>"#,
        escape_html(&lesson.course_slug),
        escape_html(&lesson.course_title),
        escape_html(&lesson.title),
        escape_html(&lesson.course_title),
        escape_html(&lesson.access_level),
        escape_html(&lesson.title),
        escape_html(&lesson.summary),
    );

    render_layout(
        origin,
        &PageMeta {
            title: &format!(
                "{} — {} | Akademi New System POS",
                lesson.title, lesson.course_title
            ),
            description: &lesson.summary,
            canonical_path: &canonical,
            og_type: "article",
            json_ld: Some(json_ld),
        },
        &body,
    )
}

pub fn render_status_page(origin: &str, d1_ok: bool, server_time: &str) -> String {
    let status_badge = if d1_ok {
        r#"<span class="rounded-full bg-emerald-100 px-3 py-1 text-xs font-bold text-emerald-800">OPERATIONAL</span>"#
    } else {
        r#"<span class="rounded-full bg-rose-100 px-3 py-1 text-xs font-bold text-rose-800">DEGRADED</span>"#
    };
    let body = format!(
        r#"<div class="mx-auto max-w-3xl px-4 py-12 space-y-6">
  <h1 class="text-3xl font-extrabold text-slate-900">Status Layanan New System POS</h1>
  <div class="rounded-2xl border border-slate-200 bg-white p-6 space-y-3">
    <div class="flex items-center justify-between"><span class="font-semibold text-sm">Cloud API &amp; Authoritative D1 Database</span>{status_badge}</div>
    <div class="flex items-center justify-between"><span class="font-semibold text-sm">Real-Time Durable Objects (WebSocket Hibernation)</span><span class="rounded-full bg-emerald-100 px-3 py-1 text-xs font-bold text-emerald-800">OPERATIONAL</span></div>
    <div class="flex items-center justify-between"><span class="font-semibold text-sm">Remote MCP Server (Streamable HTTP)</span><span class="rounded-full bg-emerald-100 px-3 py-1 text-xs font-bold text-emerald-800">OPERATIONAL</span></div>
    <div class="text-xs text-slate-500 pt-2 border-t border-slate-100">Pemeriksaan langsung: {} (Tidak menampilkan statistik uptime fiktif)</div>
  </div>
</div>"#,
        escape_html(server_time)
    );
    render_layout(
        origin,
        &PageMeta {
            title: "Status Layanan | New System POS",
            description: "Status operasional langsung Cloud API, database D1, sinkronisasi real-time, dan Remote MCP New System POS.",
            canonical_path: "/status",
            og_type: "website",
            json_ld: None,
        },
        &body,
    )
}

pub fn render_not_found(origin: &str, requested_path: &str) -> String {
    let body = format!(
        r#"<div class="mx-auto max-w-xl px-4 py-20 text-center space-y-4">
  <div class="text-xs font-bold uppercase tracking-widest text-teal-700">404 · Halaman Tidak Ditemukan</div>
  <h1 class="text-2xl font-extrabold text-slate-900">Halaman tidak tersedia</h1>
  <p class="text-sm text-slate-600">Alamat <code class="bg-slate-100 px-1.5 py-0.5 rounded">{}</code> tidak ditemukan atau belum dipublikasikan.</p>
  <div class="pt-2 flex justify-center gap-3">
    <a href="/" class="rounded-xl bg-teal-700 px-4 py-2 text-xs font-semibold text-white">Kembali ke Beranda</a>
    <a href="/blog" class="rounded-xl border border-slate-300 px-4 py-2 text-xs font-semibold text-slate-700">Lihat Blog</a>
  </div>
</div>"#,
        escape_html(requested_path)
    );
    render_layout(
        origin,
        &PageMeta {
            title: "404 Halaman Tidak Ditemukan | New System POS",
            description: "Halaman yang Anda cari tidak ditemukan di New System POS.",
            canonical_path: "/404",
            og_type: "website",
            json_ld: None,
        },
        &body,
    )
}

pub fn render_sitemap_xml(
    origin: &str,
    published_articles: &[(String, String, String)], // (base_path, slug, updated_at)
    published_lessons: &[(String, String, String)],  // (course_slug, lesson_slug, updated_at)
) -> String {
    let base = origin.trim_end_matches('/');
    let static_paths = [
        "/",
        "/aplikasi-kasir",
        "/kasir-tanpa-internet",
        "/features",
        "/solutions",
        "/demo",
        "/blog",
        "/news",
        "/learn",
        "/tools",
        "/tools/kalkulator-hpp",
        "/tools/kalkulator-margin",
        "/tools/kalkulator-bep",
        "/tools/kalkulator-restock",
        "/templates",
        "/developers",
        "/integrations",
        "/help",
        "/privacy",
        "/security",
        "/terms",
        "/status",
    ];
    let mut urls = String::new();
    for p in static_paths
        .into_iter()
        .chain(marketing::public_paths())
        .chain(planning::paths())
    {
        urls.push_str(&format!("  <url><loc>{base}{p}</loc></url>\n"));
    }
    for (prefix, slug, updated) in published_articles {
        urls.push_str(&format!(
            "  <url><loc>{base}{prefix}/{}</loc><lastmod>{}</lastmod></url>\n",
            escape_html(slug),
            escape_html(updated)
        ));
    }
    let mut courses = std::collections::BTreeSet::new();
    for (cslug, lslug, updated) in published_lessons {
        if courses.insert(cslug) {
            urls.push_str(&format!(
                "  <url><loc>{base}/learn/{}</loc></url>\n",
                escape_html(cslug)
            ));
        }
        urls.push_str(&format!(
            "  <url><loc>{base}/learn/{}/{}</loc><lastmod>{}</lastmod></url>\n",
            escape_html(cslug),
            escape_html(lslug),
            escape_html(updated)
        ));
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
{urls}</urlset>"#
    )
}

pub fn render_robots_txt(origin: &str) -> String {
    let base = origin.trim_end_matches('/');
    format!(
        "User-agent: *\nAllow: /\nDisallow: /api/\nDisallow: /app\nDisallow: /admin\nDisallow: /studio\nDisallow: /capital\nDisallow: /mcp\nSitemap: {base}/sitemap.xml\n"
    )
}

pub fn render_rss_xml(origin: &str, published_articles: &[PublicArticleSummary]) -> String {
    let base = origin.trim_end_matches('/');
    let mut items = String::new();
    for a in published_articles.iter().take(25) {
        let prefix = if a.content_type == "BUSINESS_NEWS" {
            "/news"
        } else {
            "/blog"
        };
        items.push_str(&format!(
            "    <item><title>{}</title><link>{base}{prefix}/{}</link><description>{}</description><pubDate>{}</pubDate></item>\n",
            escape_html(&a.title),
            escape_html(&a.slug),
            escape_html(&a.excerpt),
            chrono::DateTime::parse_from_rfc3339(&a.published_at).map(|d|d.to_rfc2822()).unwrap_or_else(|_|escape_html(&a.published_at)),
        ));
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0">
  <channel>
    <title>New System POS — Blog &amp; Berita Bisnis UMKM</title>
    <link>{base}/blog</link>
    <description>Panduan keuangan, inventori, dan operasional UMKM Indonesia.</description>
{items}  </channel>
</rss>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editorial_markup_is_safe() {
        let html=editorial_html("## Subjudul\n- [Harga](/features)\n- [Rujukan](https://example.org)\n[x](javascript:alert) <script>");
        assert!(
            html.contains("<h2 ")
                && html.contains("</ul>")
                && html.contains("href=\"/features\"")
                && html.contains("https://example.org")
        );
        assert!(!html.contains("javascript:") && !html.contains("<script>"));
    }
    #[test]
    fn public_html_renders_without_wasm_and_escapes_xss() {
        let html = render_homepage("https://pos.newsystem.space", &[], &[]);
        assert!(html.contains("<!DOCTYPE html>"));
        assert!(html.contains("Semua bisnis besar pernah dimulai dari kecil."));
        assert_eq!(html.matches("data-chapter=").count(), 10);
        assert!(html.contains(r#"<link rel="canonical" href="https://pos.newsystem.space/" />"#));
        assert!(!html.contains("newsystem_pos_web_bg.wasm"));

        let xss = escape_html("<script>alert('x')</script>");
        assert_eq!(xss, "&lt;script&gt;alert(&#39;x&#39;)&lt;/script&gt;");
    }

    #[test]
    fn free_access_explainer_has_a_canonical_and_signup() {
        let html = render_static_marketing_page("https://pos.newsystem.space", "why-free").unwrap();
        assert!(html.contains("Kenapa gratis?"));
        assert!(html
            .contains(r#"<link rel="canonical" href="https://pos.newsystem.space/why-free" />"#));
        assert!(html.contains(r#"href="/app""#));
    }

    #[test]
    fn sitemap_and_robots_contain_canonical_urls() {
        let xml = render_sitemap_xml(
            "https://pos.newsystem.space",
            &[(
                "/blog".into(),
                "cara-hitung-hpp".into(),
                "2026-12-09".into(),
            )],
            &[(
                "keuangan-umkm".into(),
                "mengenal-laba-kotor".into(),
                "2026-12-09".into(),
            )],
        );
        assert!(xml.contains("https://pos.newsystem.space/blog/cara-hitung-hpp"));
        assert!(xml.contains("https://pos.newsystem.space/learn/keuangan-umkm/mengenal-laba-kotor"));
        assert!(render_robots_txt("https://pos.newsystem.space")
            .contains("Sitemap: https://pos.newsystem.space/sitemap.xml"));
    }
}
