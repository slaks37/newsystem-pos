# Pelacak implementasi master prompt

Baseline audit pada 9 Desember 2026 adalah `main` di `c853c4b` dan fondasi keamanan di `8472a15` pada [draft PR #1](https://github.com/slaks37/newsystem-pos/pull/1). ID mengikuti fase pada instruksi lanjutan. Sel kolom implementasi menyebut lapisan yang terbukti ada. Pekerjaan yang belum lewat dari lapisan tersebut tercantum pada kolom terakhir. Bukti terperinci dan versi lingkungan ada di [TEST_EVIDENCE.md](TEST_EVIDENCE.md).

Status yang dipakai adalah `NOT STARTED`, `IN PROGRESS`, `PARTIAL`, `IMPLEMENTED`, `LOCAL PASS`, `STAGING PASS`, `HOSTED PASS`, `BLOCKED`, dan `FAIL`. DB berarti skema D1, UI berarti antarmuka pengguna, dan API mencakup REST kecuali jika disebutkan protokol lain. Tanda — menunjukkan belum ada bukti pada lapisan tersebut.

## P0 fondasi dan rilis

| ID | Persyaratan | Prioritas | Status | Sumber dan lapisan implementasi | Bukti lokal | Bukti hosted | Dependensi dan pekerjaan tersisa |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 00-01 | Audit branch, PR, perubahan, audit dan panduan repo | P0 | IMPLEMENTED | Git, PR #1, dokumen audit dan pelacak ini | Baseline ditinjau dan diuji ulang | Head PR dan main dikonfirmasi di GitHub | Perbarui dengan setiap milestone |
| 01-01 | Bootstrap platform owner, enroll MFA, TOTP dan recovery satu kali | P0 | LOCAL PASS | DB 0003; backend/API `platform_auth.rs`; UI `console/admin.*` | `extended_ecosystem` | — | Bootstrap dan pemulihan hosted |
| 01-02 | Pencabutan sesi dan perubahan peran | P0 | LOCAL PASS | DB 0003; backend `platform_auth.rs`, `db.rs`; API platform/merchant; UI admin | `extended_ecosystem`, `api_contract` | — | Uji staf dan sesi paralel di staging |
| 01-03 | Academy entitlement, cache privat, XSS dan proteksi Studio | P0 | LOCAL PASS | DB 0003; backend/API `ecosystem_api.rs`, `platform_api.rs`; UI Academy, Studio | `extended_ecosystem` | — | Penerimaan browser dan HTTP hosted |
| 01-04 | Audit akses istimewa wajib dan verifikasi integritas | P0 | LOCAL PASS | DB 0003; backend/API `platform_api.rs`; UI admin | `extended_ecosystem` | — | Pemeriksaan hosted dan retensi eksternal |
| 01-05 | Isolasi tenant, line item, stok konkuren, unik nomor struk dan urutan event | P0 | LOCAL PASS | DB 0001–0004; backend/API `db.rs`; UI POS; Rust/TS SDK transaksi | `phase1_multidevice`, `pos_concurrency`, `api_contract` | — | Uji pada D1 dan Durable Objects staging |
| 01-06 | Antrean offline, reconnect WebSocket, outbox dan replay | P0 | LOCAL PASS | DB 0001, 0005; backend `coordinator.rs`, `webhooks.rs`; UI Leptos, IndexedDB, SW; REST/WS | `phase1_browser_e2e`, `phase1_multidevice`, `broadcast_recovery` | — | Kompatibilitas SW/klien lama lintas versi; sinyal offline masih dari klien |
| 01-07 | OAuth consent, PKCE, pertukaran atomik, refresh, revoke dan kuota API | P0 | LOCAL PASS | DB 0004; backend/API `integrations.rs`; UI consent; Rust/TS SDK | `api_contract`, kasus paralel dan kuota | — | Uji hosted, lifecycle dan kuota penggunaan berkelanjutan |
| 01-08 | Webhook outbound, tanda tangan, otorisasi, retry dan deduplikasi | P0 | LOCAL PASS | DB 0005; backend/API `webhooks.rs`; SDK verifier/helper | `webhooks` | — | Penerima sandbox, retry cron dan uji durabilitas hosted |
| 01-09 | Rotasi kunci MFA serta tanda tangan audit | P0 | PARTIAL | DB 0003; backend `platform_auth.rs`, `platform_api.rs` memakai satu kunci saat baseline | Enkripsi dan verifikasi dasar | — | Key ID, baca kunci lama, pengujian rotasi dan prosedur operator |
| 01-10 | Retensi audit eksternal dan distribusi pembatas login | P0 | PARTIAL | DB 0003 pembatas per akun; backend platform | Pembatas per akun dan log lokal | — | Proteksi per sumber, sink eksternal dan kebijakan retensi |
| 02-01 | Format, lint native/WASM, unit dan audit dependensi | P0 | LOCAL PASS | `.github/workflows/quality.yml`, Cargo dan npm lockfiles | fmt, Clippy, unit sebelumnya, audit dependensi | — | Verifikasi hasil GitHub Actions dan tindak lanjuti warning advisori |
| 02-02 | Build WASM/Worker, TS, OpenAPI, SDK, migrasi, multi-device, keamanan, offline, webhook dan dry-run | P0 | IN PROGRESS | Workflow, `scripts/test-p0-local.sh`, laporan JSON dan ringkasan checks | Baseline P0 lulus | — | Periksa kedua job pada head kandidat |
| 02-03 | Perlindungan main dan kredensial CI | P0 | BLOCKED | Workflow berjalan tanpa kredensial deploy | — | API branch protection menolak login CLI saat ini | Akses GitHub Administration dan paket repo privat yang mendukung proteksi |
| 03-01 | Isolasi local, staging, production dan integration sandbox | P0 | IN PROGRESS | `infrastructure/cloudflare/qa-targets.json`, `scripts/cloud-qa.mjs`; D1 APAC terpisah, Worker/DO/rute sendiri, kredensial QA privat | QA menolak target production | Cloudflare mengonfirmasi dua identitas D1 kosong yang berbeda | Deploy, cek Access/rute, bukti binding, pengguna QA dan konfigurasi integrasi |
| 04-01 | Migrasi 0003–0005 dan berikutnya dengan data lama | P0 | PARTIAL | `infrastructure/migrations`, `tests/integration/migration_upgrade.mjs` | Instalasi baru 0001–0005; fixture lama 0003–0004 | Riwayat remote production dibaca; 0003–0005 tertunda | Fixture transaksi dan ledger di DB representatif, apply dan rekonsiliasi hosted |
| 04-02 | Backup/restore, rollback aplikasi, MFA operator dan antrean SW lintas versi | P0 | PARTIAL | D1 lokal, fixture migrasi, `scripts/test-p0-local.sh`, panduan Cloudflare | Salinan D1 lokal dipulihkan dan outbox dibaca | — | Pemulihan D1 hosted, sesi lama, rollback skema kompatibel dan SW lintas versi |
| 05-01 | Metadata SHA, versi aplikasi, versi Worker, versi migrasi dan lingkungan | P0 | IN PROGRESS | Health v1, OpenAPI, SDK TS, konfigurasi Worker | — | — | Cocokkan SHA dan versi Cloudflare dengan deployment dan D1 aktual |
| 05-02 | Penerimaan hosted auth, MFA, tenant, Academy, POS, offline, concurrency, SDK, OAuth, webhook, recover dan SSR/SEO | P0 | IN PROGRESS | Suite Node, Playwright dan Rust | Suite P0 lokal | — | Bukti hosted per kelompok, siapkan review PR |
| 05-03 | Rilis production, operasi smoke dan rollback | P0 | BLOCKED | `docs/CLOUDFLARE_DEPLOYMENT.md` | — | Production v0.2.0 historis | Persetujuan eksplisit, review, migrasi/backup tervalidasi dan rencana perubahan |

## P0 operasional kasir

| ID | Persyaratan | Prioritas | Status | Sumber dan lapisan implementasi | Bukti lokal | Bukti hosted | Dependensi dan pekerjaan tersisa |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 06-PAY-01 | Dynamic QRIS, adapter resmi, callback bertanda tangan, expiry | P0 | PARTIAL | DB transaksi 0001; domain status pembayaran; kasir tunai dan QRIS konfirmasi manual | Transaksi tunai dan status manual | — | Adapter resmi, HMAC dan expiry; verifikasi memerlukan merchant dan kredensial sandbox provider |
| 06-PAY-02 | Split, parsial dan deposit | P0 | NOT STARTED | — | — | — | Model tender/alokasi, ledger, UI dan tests |
| 06-PAY-03 | Refund, settlement, biaya dan rekonsiliasi pembayaran | P0 | PARTIAL | DB jurnal/stok; backend/API refund merchant; UI transaksi | Refund tunai teruji | — | Rekonsiliasi pangan waktu deposit/settlement, refund provider, biaya, audit dan UI |
| 06-SHIFT-01 | Buka shift dan saldo awal, kas penjualan, penarikan dan setoran | P0 | NOT STARTED | — | — | — | Satu siklus kas per kasir, nama outlet, idempotensi dan atribusi penjualan lama/offline |
| 06-SHIFT-02 | Kas ekspektasi/aktual, selisih, supervisor dan laporan | P0 | NOT STARTED | — | — | — | Tutup, approval, laporan, audit dan rekonsiliasi saldo |
| 06-INV-01 | Varian, konversi multi-unit, recipe/BOM, komposit dan deduksi bahan | P0 | PARTIAL | Domain inventory, DB produk/stok; backend/API SKU tunggal; UI produk | Stok dan costing dasar | — | Model unit, varian/komposit dan pemakaian bahan atomik |
| 06-INV-02 | Opname, pesanan/penerimaan pembelian, pemasok dan transfer | P0 | PARTIAL | DB stock movement; backend/API adjustment; UI stok | Adjustment dan histori | — | Jalur approval, pemasok, PO, receiving, transfer dua sisi dan audit |
| 06-INV-03 | Batch, kedaluwarsa dan histori HPP | P0 | PARTIAL | DB line items dan jurnal; backend HPP snapshot, pergerakan; SDK ringkasan | Harga pokok transaksi dasar | — | Batch, FEFO, dan biaya penerimaan |
| 06-FIN-01 | Biaya operasional, cash flow, utang dan piutang | P0 | PARTIAL | `crates/finance`; DB jurnal; API jurnal | Debit/kredit POS dan refund | — | Operasi keuangan bergerak dengan jurnal seimbang dan UI |
| 06-FIN-02 | Laba rugi, HPP, rekonsiliasi dan konsolidasi outlet | P0 | PARTIAL | DB item dan jurnal; backend/API profit summary; UI dashboard; Rust/TS SDK | Margin transaksi dan jurnal | — | Laporan rentang waktu, cash flow provider dan konsolidasi |

## Platform dan ekosistem

| ID | Persyaratan | Prioritas | Status | Sumber dan lapisan implementasi | Bukti lokal | Bukti hosted | Dependensi dan pekerjaan tersisa |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 07-01 | Kontrak OpenAPI, Rust, JavaScript/TypeScript | P0 | LOCAL PASS | `contracts/openapi.yaml`, `sdk/rust`, `sdk/typescript`; REST 38 operasi | Kontrak Worker dan fixture SDK | — | Kontrak hosted, cakupan fitur baru dan lifecycle SDK lengkap |
| 07-02 | Python, PHP dan SDK Content Studio terbatas | P1 | NOT STARTED | — | — | — | Paket, cakupan, model, auth, uji dan panduan; pisahkan SDK merchant dari platform |
| 07-03 | Developer Portal, quick start, API, OAuth, webhooks, MCP, contoh n8n/Make/Python/JS/Rust | P1 | PARTIAL | SSR halaman developers; `docs/SDK_GUIDE.md`, `docs/WEBHOOK_GUIDE.md` dan `sdk` | SSR dan dokumen lokal | — | Integrasi contoh yang dijalankan, portal referensi lengkap dan sandbox |
| 07-04 | Kesiapan publikasi crates.io, npm, PyPI, Packagist | P1 | NOT STARTED | Manifes Rust dan TS lokal | Build SDK | — | Cek nama dan tarball, otomasi publikasi manual, izin publisher |
| 08-01 | MCP merchant, discovery, OAuth/PKCE, refresh/revoke, scopes, quota dan audit | P1 | PARTIAL | DB MCP 0002; backend/API `mcp_api.rs`; schema `crates/mcp-tools`; REST berbeda | Tes internal MCP | — | Klien independen, audience/resource, lifecycle penuh dan negosiasi |
| 08-02 | MCP Inspector/SDK independen, ChatGPT/Claude, Hubungkan AI Anda | P1 | PARTIAL | Dokumen `MCP_INTEROPERABILITY.md`; integrasi internal | Uji internal saja | — | Uji Inspector/client, UI pengguna, koneksi publik yang disetujui; batas QA |
| 08-03 | Adapter pihak ketiga n8n/Make/dan mitra | P1 | PARTIAL | REST/OAuth, webhooks | Fixture transport lokal | — | Koneksi resmi akun dan contoh teruji |
| 09-01 | Restoran dan cafe | P1 | PARTIAL | DB sektor dan POS; UI produk/checkout | Penjualan dasar | — | Meja, waiter, KDS, QR, split bill, dapur pusat, antrean pelanggan, recipe dan self-order |
| 09-02 | Retail dan minimarket | P1 | PARTIAL | DB sektor, SKU; UI kasir dan stok | Penjualan dasar | — | Barcode perangkat, varian, grosir, opname, PO, serial/IMEI, expiry, timbangan dan self-checkout |
| 09-03 | Laundry | P1 | PARTIAL | DB sektor dan kuantitas pecahan | POS dasar | — | Job status, bobot/tarif, tag QR, foto, antar-jemput, notifikasi |
| 09-04 | Carwash dan detailing | P1 | PARTIAL | DB sektor dan POS | POS dasar | — | Kendaraan, antrean, paket, staf, foto, komisi, membership |
| 09-05 | Barbershop dan salon | P1 | PARTIAL | DB sektor dan POS | POS dasar | — | Booking, jadwal, walk-in, histori pelanggan, paket, komisi, membership |
| 10-01 | Situs publik, solusi, harga, Academy, Blog/News, tools, Developer | P1 | PARTIAL | Backend SSR `crates/website-ssr`, `ecosystem_api.rs`; halaman dan kontrak tools | SSR dasar | — | Desain, konten substantif, kualitas seluler dan perjalanan pengguna |
| 10-02 | Metadata, schema, sitemap, robots, canonical, Search Console, SEO Center dan analitik | P1 | PARTIAL | SSR sitemap/robots/schema dan canonical | Snapshot halaman lokal | — | Pemeriksaan indexability release, akses Search Console, pelaporan dan QA |
| 11-01 | Academy dan Content Studio, persetujuan editorial, versi, media dan publikasi | P1 | PARTIAL | DB 0002/0003, platform REST, UI Studio SSR | Proteksi dan artikel dasar | — | Entitlement UI peserta, review/versioning, media, preview dan audit publikasi |
| 11-02 | Marketing workflow, penjadwalan, audit, retensi dan provider | P1 | PARTIAL | DB ekosistem, cron job dasar, UI Studio | Fixture internal | — | Builder node, eksekusi/retry, channel terverifikasi, review dan metrik |
| 12-01 | Platform admin merchant, pengguna, dukungan, impersonasi yang diaudit | P1 | PARTIAL | DB platform/security, backend/API privat, UI admin | Entitlement, MFA dan audit | — | Kontrol garis penuh, persetujuan dan pengujian hosted |
| 12-02 | Paket, billing, integrasi, feature flags, observabilitas dan laporan | P1 | PARTIAL | DB 0002, panel admin dasar | Fixture lokal | — | Operasi admin penuh, data riil, SLA dan audit |
| 13-01 | Business AI dan market intelligence, sumber, biaya, kontrol manusia | P2 | PARTIAL | `crates/platform-intelligence`, `docs/MARKET_INTELLIGENCE.md`, SSR/UI alat | Kalkulator atau analisis deterministik | — | Provider/sumber berizin, persetujuan, rekam evaluasi, forecasting, OCR |
| 14-01 | Tauri desktop/mobile, printing, scanner, timbangan, kios dan Local Hub | P2 | PARTIAL | PWA offline dan dokumen Local Hub; konfigurasi Tauri dasar | Playwright desktop | — | Build native, perangkat fisik, network lokal, eskalasi konflik dan distribusi |
| 15-01 | Anggaran Free dan uji 1.000 pengguna aktif sampai 12 jam | P2 | PARTIAL | `docs/FREE_TIER_LIMITS.md`, `docs/EXTENDED_CAPACITY_MODEL.md` dan benchmark | Pengukuran historis terbatas | — | Beban representatif QA, kuota/biaya aktual, penurunan fungsi yang aman dan pengukuran production terotorisasi |
