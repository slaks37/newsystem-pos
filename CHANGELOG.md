# Changelog

## Retail & Pelanggan 0.12.0 — 10 Desember 2026 WIB

- Pisahkan Retail Umum dan Minimarket pada pendaftaran, halaman solusi, dan demo. Tambahkan merek dan kode barang internal pada katalog.
- Impor CSV, daftar pada foto dengan OCR Bahasa Indonesia, dan nama dari beberapa berkas foto. Siapkan pemilih Google Drive yang dapat diaktifkan dengan konfigurasi OAuth browser.
- Cocokkan SKU, barcode, kode barang dan kode pemasok dari nota. Catat jatuh tempo pemasok dan terima persediaan setelah konfirmasi.
- Tambahkan kontak dan kode anggota lintas sektor serta buku tagihan dengan jatuh tempo dan penanda lunas. Kontrak merchant 1.7 mencakup 77 operasi.
- Fitur terbit pada 0.12.0 gratis setelah uji lokal dan staging. [Bukti rilis](docs/TEST_EVIDENCE.md)

## [0.12.0] — Versi gratis, 10 Desember 2026 WIB

- Terbitkan halaman produk, demo kasir tunai, enam kalkulator, Content Studio beranda, dan Naik Kelas dengan aktivasi serta target omzet.
- Arahkan URL harga lama ke halaman model gratis. Uji penyimpanan ulang dan penerimaan di staging sebelum penerbitan.
- Simpan Growth Score lengkap dan pengajuan kemitraan untuk kelanjutan. [Bukti rilis produksi](docs/TEST_EVIDENCE.md)
## [0.11.1] — Kandidat retry kasir serentak

- Ulangi konflik urutan penjualan dan refund dengan jeda acak terbatas. Jika outlet masih sibuk, API menyampaikan `OUTLET_SYNC_BUSY` dan `Retry-After: 1`. Klien meneruskan kunci idempotensi dan antrean lama.
- Koreksi penanganan referensi pengembalian bank ganda agar respons konflik dapat ditindaklanjuti.
- Tambah tes tiga kasir serentak dan pemulihan setelah kondisi sibuk pada D1 lokal.

## [0.11.0] — Kandidat pembayaran gabungan

- Catat pembayaran tunai dan transfer bank yang sudah diterima pada satu struk, dengan referensi transfer unik per cabang.
- Hitung kembalian dan kas shift dari porsi tunai. Pisahkan jurnal kas dan bank. Pengembalian penuh membutuhkan bukti transfer pengembalian untuk porsi bank.
- Tambah izin pencatatan bank, audit, penjaga refund D1, OpenAPI 1.8 dan tipe Rust, TypeScript serta Python.

## [0.10.0] — Kandidat keranjang tertahan

- Tahan, perbarui, lanjutkan, atau batalkan keranjang dari browser kasir, termasuk saat offline dan setelah reload.
- Simpan keranjang per merchant, cabang dan kasir. Checkout keranjang tertahan menyimpan struk dan transaksi dalam satu commit IndexedDB.
- Catat referensi keranjang pada penjualan yang diterima di D1. REST, SDK Rust, TypeScript dan Python mengenali atribut opsional. Service Worker v5 mempertahankan format basis data browser.

## SDK Python 0.1.0

- Tambah SDK merchant Python dengan 69 metode dan model dari kontrak OpenAPI, OAuth PKCE, rotasi refresh, pencabutan akses, paginasi dan penanganan retry yang dibatasi.
- Siapkan paket wheel dan sumber serta uji lokal, Cloudflare sandbox dan CI.

## [0.9.0] — Kandidat pembayaran pemasok

- Lihat total, pembayaran dan sisa utang dari setiap penerimaan pembelian dengan jurnal utang.
- Catat transfer bank secara parsial atau penuh. Batasi nominal pada sisa utang dan cegah referensi aktif ganda dalam satu pesanan.
- Balik kesalahan dengan jurnal kompensasi, alasan, audit, empat operasi OpenAPI 1.6 dan metode SDK Rust/TypeScript.

## [0.8.0] — Kandidat biaya operasional

- Catat biaya operasi dari pembayaran bank yang sudah terjadi atau sebagai utang, dengan kategori dan referensi dokumen.
- Pertahankan pencatatan awal saat koreksi dilakukan lewat jurnal pembalik dengan alasan. Batasi penulisan ke owner, admin dan petugas keuangan cabang.
- Tampilkan penjualan, HPP, laba setelah biaya dan perubahan neto akun kas/bank pada periode WIB. Tambah lima operasi REST, kontrak OpenAPI 1.5 dan metode Rust/TypeScript.

## [0.7.0] — Kandidat pembelian dan penerimaan

- Catat pesanan per pemasok, persetujuan pengelola, pembatalan dan referensi surat jalan atau faktur.
- Terima seluruh pesanan satu kali, hitung ulang biaya rata-rata produk dan catat persediaan serta utang pemasok dalam satu transaksi D1.
- Tambah enam operasi OpenAPI 1.4, metode Rust/TypeScript, jejak audit dan event stok untuk perangkat yang terhubung.

## [0.6.0] — Kandidat master pemasok

- Kelola kontak pemasok per cabang dengan kode unik, pencarian, arsip dan pengaktifan kembali.
- Simpan revisi dan audit perubahan. Tambah empat operasi REST dan metode Rust/TypeScript.

## [0.5.0] — Kandidat stok opname

- Tambah lembar hitung fisik dengan snapshot saldo dan biaya, penyimpanan parsial, pembatalan dan riwayat.
- Terapkan penyesuaian stok, jurnal seimbang dan outbox satu kali dalam transaksi D1. Perubahan stok selama penghitungan memicu hitung ulang.
- Tambah enam operasi OpenAPI dan metode Rust/TypeScript untuk stok opname.

## [0.4.0] — Kandidat shift kasir

- Buka dan tutup shift dengan perhitungan kas yang diharapkan, kas fisik, serta persetujuan selisih oleh petugas lain.
- Catat setoran, penarikan, penjualan dan refund tunai pada jurnal pembantu laci yang diaudit. Penjualan offline setelah tutup tampil terpisah.
- Tambah enam operasi REST dan dukungan Rust/TypeScript, beserta tes Chrome serta D1.

## [0.3.0] — Kandidat rilis fondasi

- Tambah CI dengan format, lint, unit, audit dependensi, build WASM, kontrak SDK, test D1/browser dan dry run.
- Tambah Cloudflare staging dan sandbox terpisah, health dengan SHA aplikasi, Worker version dan skema D1, serta latihan backup dan restore terisolasi.
- Tambah pembatas autentikasi platform per sumber, dukungan rotasi AES-GCM MFA, dan keyring verifikasi audit.
- Uji Chrome untuk pembaruan Service Worker saat transaksi IndexedDB masih antre. Uji callback webhook bertanda tangan dengan kegagalan dan retry antara dua Worker QA.

## [0.2.0] - 2026-12-09 — Extended Digital Business Ecosystem (Phases A–F Local Milestone)
### Added
- **Public Rust SSR Website & SEO (`crates/website-ssr`)**: Zero-WASM server-rendered HTML pages (`/`, `/features`, `/solutions/*`, `/pricing`, `/blog/*`, `/news/*`, `/learn/*`, `/tools/*`, `/templates`, `/developers`, `/privacy`, `/security`, `/status`), dynamic `/sitemap.xml`, `/robots.txt`, `/rss.xml`, CMS `301`/`302` redirects, custom `404`, and truthful JSON-LD.
- **Deterministic Business Calculators & CSV Templates (`crates/business-tools`)**: Zero-login fixed-point Rust calculators (HPP, Margin/Markup, BEP, Inventory Reorder/Safety Stock, Commission) and downloadable CSV templates.
- **Headless CMS, Business Academy & Marketing Automation (`crates/ecosystem`, `/studio`)**: Editorial RBAC state machine (`DRAFT` → `IN_REVIEW` → `APPROVED` → `PUBLISHED` → `UNPUBLISHED`), revisions & restore, Business Academy public/member lessons & quiz grader, and visual workflow validator enforcing non-bypassable human approval gates, anti-SSRF checks, secret blocking, idempotency, and daily execution quotas.
- **Personal Merchant Remote MCP Server (`crates/mcp-tools`, `/mcp`)**: Streamable HTTP JSON-RPC 2.0 + OAuth 2.1 PKCE `S256` discovery and token exchange (SHA-256 hashed tokens), double-gate `Role × Scope` enforcement, 16 typed merchant tools (read-only & draft-only), mandatory freshness/offline caveats, prompt-injection data boundaries, and **Hubungkan AI (MCP)** management tab in `/app`.
- **Platform Control Center & Privacy-Preserving Market Intelligence (`crates/platform-intelligence`, `/admin`)**: Isolated `kpa.` platform auth, GMV vs subscription revenue separation, time-limited `SupportAccessGrant` Transaction Explorer with PII masking & immutable `privileged_access_logs`, UU PDP opt-in preferences, product taxonomy preserving original merchant names, and strict small-cell cohort suppression (minimum 5 opted-in merchants).
- **Forward D1 Migration**: `infrastructure/migrations/0002_ecosystem_platform.sql` (31 non-destructive statements).

## [0.1.0] - 2026-12-09 — Phase 0 Foundation & Phase 1 Technical Vertical Slice
### Added
- Greenfield Cargo Workspace (`newsystem-pos`) completely independent of any prior product or codebase.
- Phase 0 architecture, PRD, ERD, API specification, event protocol, offline architecture, financial/inventory engine specs, security threat model, design system, and verified Cloudflare Free tier capacity model.
- Portable Rust business domain crates (`newsystem-pos-shared-types`, `newsystem-pos-domain`, `newsystem-pos-finance`, `newsystem-pos-inventory`, `newsystem-pos-sync-engine`, `newsystem-pos-security`).
- Browser WASM IndexedDB local persistence adapter (`newsystem-pos-storage-indexeddb`).
- Rust Cloudflare Worker backend (`apps/cloud-api`) using `workers-rs 0.9.0`, Cloudflare D1 atomic batch commits, SQLite-backed `OutletCoordinator` Durable Object with WebSocket Hibernation, and Workers Static Assets.
- Leptos 0.8 CSR WASM + Tailwind CSS v4 PWA (`apps/web`) with Bahasa Indonesia (default) / English toggle, Cashier Workspace, Owner Overview/Reports/Inventory/Finance views, printable receipt preview, and offline-first durable outbox recovery.
