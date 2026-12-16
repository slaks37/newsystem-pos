# Master Implementation Plan

## Phase 00 · Audit repositori

Dasar pengembangan adalah `656e8ec` pada `codex/pos-free`, sumber versi 0.8.0 yang terakhir diverifikasi di produksi. `main` masih di `c853c4b`. Cabang `feat/business-growth-ecosystem` berangkat dari versi gratis agar mencakup perubahan kasir, stok, pembelian, dan biaya operasional yang sudah dirilis. PR pembayaran lanjutan tetap tersimpan pada jalur sebelumnya. Tinjau SDK Python, keranjang offline, dan perbaikan konkurensi secara tersendiri sebelum memindahkan perubahan yang independen dari jalur itu.

### Matriks kapabilitas dasar

| Fase | Kondisi awal | Gap dan kriteria penerimaan |
| --- | --- | --- |
| 00 · Repositori | PASS · Cargo workspace, Worker, Leptos, D1, OpenAPI dan repo diperiksa. P0 lokal lulus 18 grup. | Gunakan bukti per commit dan bedakan hasil lokal, staging, dan produksi. |
| 01 · Fondasi produk | PARTIAL · POS inti gratis. Halaman harga masih tersedia. | Gunakan identitas New System POS, token desain dan sumber copy terstruktur. Arahkan URL harga lama ke penjelasan model gratis. |
| 02 · Situs publik | PARTIAL · SSR, solusi lima sektor, empat kalkulator, sitemap, robots, RSS dan Academy sudah ada. | Bangun narasi pertumbuhan, demo kasir terisolasi dan kalkulator yang berguna. Kirim HTML awal yang utuh dan uji tautan serta formulir. |
| 03 · CMS | PARTIAL · `content_items`, revisi, peran editorial, Academy dan redirect sudah ada. | Editor beranda membutuhkan validasi terstruktur, preview privat, persetujuan dan revisi publik yang stabil selama suntingan draf. |
| 04 · Pengalaman merchant | PARTIAL · Signup, login, produk, kasir, laporan, stok dan biaya berfungsi. | Pandu merchant menuju produk dan penjualan nyata pertama tanpa asesmen wajib. Gunakan konfirmasi D1 sebagai peristiwa aktivasi. |
| 05 · Lima sektor | PARTIAL · Signup mendukung lima sektor dan alur kasir dasar. | Turunkan alur kerja aktual per sektor. F&B memerlukan meja/pesanan/dapur, retail varian dan satuan, laundry pelacakan order, carwash pekerjaan, salon booking. |
| 06 · Growth | PARTIAL · Laporan keuangan dan bukti transaksi tersedia untuk sumber resmi. | Batasi baca ke metrik harian dan target aktif. Uji saldo target setelah refund, isolasi merchant, bukti misi berulang dan kasus data tidak cukup. Perlu versi aturan sebelum mengeluarkan skor atau level resmi. |
| 07 · Admin | PARTIAL · Admin memiliki MFA, peran dan audit dukungan. | Metrik aktivasi dan konfigurasi growth perlu izin sempit, persetujuan dan audit. |
| 08 · Developer dan automation | PARTIAL · REST, OAuth, SDK Rust/TS, webhook, MCP dan approval workflow tersedia. | Perlu verifikasi klien pihak ketiga, SDK Python independen, batas scope growth, dan operasi terjadwal yang dapat dipulihkan. |
| 09 · Partnership dan consent | BLOCKED untuk operasi eksternal. | Implementasi internal wajib opt-in, dengan persetujuan terpisah, pencabutan, akses per kasus dan jejak audit. Peluncuran menunggu persetujuan bisnis dan legal. |
| 10 · Portofolio | NOT TESTED · Belum tersedia. | Setelah sistem kasus dan consent, evaluasi pencatatan perjanjian, milestone dan pemantauan internal. |
| 11 · Hardening | PARTIAL · Tes browser, migrasi, tenant, offline, pemulihan dan staging sudah ada untuk baseline. | Ulangi terhadap kandidat yang akan dirilis. Butuh otorisasi terpisah untuk produksi. |

### Temuan audit

- Tidak ada paket, masa uji coba, penagihan merchant, atau tier cabang berbayar dalam alur POS yang ditemukan di repositori. `academy_course_entitlements` mengatur akses pelajaran anggota dan `webhook_subscriptions` mengatur pengiriman event. Kedua tabel memiliki fungsi operasional sendiri. Angka `platform_subscription_revenue_idr` berasal dari ringkasan admin dengan nilai tetap 0. Audit ini memeriksa kode dan migrasi, tanpa mengubah perjanjian atau data penagihan.
- Worker mencatat penjualan, mutasi persediaan, jurnal, respons idempotensi dan outbox. IndexedDB menyimpan antrean sebelum sinkronisasi. Hubungkan Growth ke transaksi terkonfirmasi dan pertahankan batas akses per tenant.
- Sistem editorial menggunakan jenis `LANDING_PAGE` yang sudah ada. Adaptasi sebagai konten beranda bertipe untuk menghindari CMS dan akun editor ganda. Pisahkan revisi yang sedang dikerjakan dari versi yang dibaca publik.
- Konfigurasi produksi, staging dan sandbox menunjuk D1 dan Durable Objects yang berbeda. D1 Free menerapkan batas harian pembacaan serta penulisan. Ukur penambahan operasi untuk Growth sebelum rilis. [Harga D1](https://developers.cloudflare.com/d1/platform/pricing/) · [Batas D1](https://developers.cloudflare.com/d1/platform/limits/) · [Batas Workers](https://developers.cloudflare.com/workers/platform/limits/)
- Referensi “Alur Aktivasi Dari Signup” tidak ditemukan di direktori proyek atau lampiran yang dapat diakses. Desain mengikuti arahan BOLD BUSINESS OS pada master prompt dan alur POS yang sudah ada.

### Urutan implementasi

1. Bangun identitas publik, redirect, konten terstruktur dan demo terisolasi.
2. Hubungkan beranda ke persetujuan dan riwayat revisi Content Studio.
3. Tambahkan penyelesaian tindakan pertama dan target merchant dari transaksi yang dikonfirmasi.
4. Lanjutkan per sektor, perluas bukti Growth dan Academy, lalu tambahkan tooling admin, integrasi dan consent berdasarkan kebutuhan yang terverifikasi.

### Batas rilis

Pertahankan akses gratis, jalur staging terisolasi, dan migrasi maju. Operasi investasi, perjanjian, transfer modal, serta penyimpanan dokumen sensitif memerlukan persetujuan terpisah. Jalankan checklist produksi pada kandidat yang disetujui. [Panduan Cloudflare](CLOUDFLARE_DEPLOYMENT.md)

## Bukti milestone

### Phase 00 · Baseline

- `npm run test:p0` pada `656e8ec`: PASS, 18 grup lokal pada 10 Desember 2026 WIB.
- Pengujian meliputi pemulihan D1, migrasi legacy, RBAC, multi-device, kasir offline, stok, pemasok, pembelian, biaya operasional, SDK dan webhook.

### Milestone 01–03 · Situs publik dan Content Studio

- PASS · Beranda SSR dan halaman informasi terstruktur, navigasi Bold Business OS, redirect permanen harga, demo kasir lima sektor yang memakai katalog simulasi. Calon rilis menyertakan font lokal dan foto dokumenter berlisensi. [Kredit aset](../apps/web/static/site/ASSETS.md)
- PASS · Browser 390, 768 dan 1440 px, keyboard, reduced motion, homepage tanpa JS, foto termuat, setiap URL sitemap merespons, demo keranjang, validasi tunai dan struk. Demo tidak mengirim permintaan ke API merchant.
- PASS · Editor beranda memuat dan menyimpan D1, menampilkan preview privat, memeriksa versi dan peran saat tinjauan, persetujuan dan publikasi. Tes mencakup permintaan bersamaan, revisi lama tetap aktif saat menyunting, pemulihan, penarikan, serta pengecualian dari RSS dan halaman artikel.
- PARTIAL · Editor mengelola beranda, CTA, FAQ dan urutan bagian. Lanjutkan editor halaman lain, navigasi/footer yang dapat dikelola, media dan publikasi terjadwal. Approval seluruh revisi artikel lama perlu dipisahkan dari alur revisi beranda.
- Berkas perubahan dapat dilihat dengan `git show --stat f9c5216` dan `git show --stat 3b8b2fc`. [Spesifikasi CMS](CONTENT_MANAGEMENT.md) · [Desain](DESIGN_SYSTEM.md)

### Milestone 04 dan 06 · Aktivasi dan target omzet

- PASS · Alur pendaftaran mempertahankan form POS dan menawarkan demo terpisah. Setelah login, pemilik dapat membuka Naik Kelas dan mengarah ke produk pertama atau kasir.
- PASS · Migrasi 0015 menambahkan proyeksi harian penjualan tunai dalam WIB, ledger First Sale dan target pemilik. Transaksi offline yang baru diterima masuk ke metrik. Pengulangan tidak menambah omzet atau XP. Retur mengoreksi omzet dan target, sekaligus menjaga bukti historis.
- PASS · Pengujian tenant membuktikan kasir tidak dapat mengakses target dan pemilik merchant lain tidak dapat mengarsipkan target. Browser memverifikasi status First Sale, penyimpanan target setelah navigasi dan pengarsipan.
- PASS · `cargo test --locked -p newsystem-pos-domain -p newsystem-pos-website-ssr`, `npm run build`, `npm run test:p0` dengan 19 grup lokal, `npm run build:sdk`, dan kontrak merender 68 operasi. [Spesifikasi Growth](GROWTH_ENGINE.md) · [OpenAPI](../contracts/openapi.yaml)
- PARTIAL · Target awal memakai omzet tunai. Penilaian multi-dimensi, level lanjut, target lainnya, misi lanjutan, academy progress dan aturan versi yang dapat dikelola admin masih terbuka. Perlu uji beban dan migrasi pada kandidat akhir sebelum produksi.

### Milestone 02 · Kalkulator dan kesiapan sektor

- PASS · Mesin Rust menambah enam kalkulator publik. Arus kas, ketahanan kas, target omzet, target harian, ekspansi outlet dan kebutuhan modal memiliki formulir, asumsi, hasil bertipe serta validasi.
- PASS untuk halaman sektor · Halaman lima sektor memuat alur yang tersedia dan menandai pekerjaan yang sedang dikembangkan. Perjalanan signup memakai demo tersendiri dan petunjuk produk pertama.
- PASS · Peran writer tidak dapat menyunting artikel yang sudah disetujui atau tayang. Penyuntingan artikel memeriksa versi dan status secara atomik. [Copywriting](COPYWRITING_GUIDE.md) · [Rencana Pengujian](TEST_PLAN.md)

## Checkpoint rilis 0.12.0

PASS · Kandidat 0.12.0 di `c3af568` tersedia pada staging privat. P0 lokal lulus 19 grup dan staging lulus 10 grup. Versi gratis 0.12.0 diterbitkan ke `pos.newsystem.space` pada 10 Desember 2026 WIB. Lihat bukti berikut untuk batas pengujian, versi Worker dan catatan keamanan. [Test Evidence](TEST_EVIDENCE.md)

## Kelanjutan prioritas

Retail Umum dan Minimarket, impor katalog, penerimaan pemasok dan CRM telah terbit pada versi gratis 0.12.0. Google Picker aktif di produksi. Pilihan banyak foto mengisi draf nama produk dari nama file. [Alur Retail, Pemasok, dan Pelanggan](RETAIL_OPERATIONS.md)

1. Tutup alur sektor melalui bukti transaksi dan rekonsiliasi. Prioritaskan penyiapan outlet/staf serta varian dan satuan retail, lalu pesanan F&B, status laundry, pekerjaan carwash dan jadwal salon.
2. Growth Score telah terbit dan mencakup enam dimensi, versi metode, cakupan, sumber bukti, riwayat skor, dan indikator pelanggan. Rilis produksi Naik Kelas menambahkan target margin dan kas, enam level berbukti, serta misi lanjutan dengan XP dan riwayat verifikasi. Rilis gratis berikutnya pada 11 Desember 2026 menambahkan baseline kondisi usaha, target laba operasional, dan target retensi dari kelompok pelanggan terverifikasi. Rilis gratis di produksi pada 11 Desember 2026 menambahkan target ekspansi outlet, akurasi stok opname, dan pengembangan tim lewat Academy. Verifikasi dokumen masih tercatat di roadmap. [Growth Engine](GROWTH_ENGINE.md)
3. Perluas editor CMS, Academy dan admin. Jadikan revisi artikel yang disetujui sebagai snapshot terpisah dan uji penjadwalan. Tambahkan analitik aktivasi yang memisahkan demo dari penjualan riil.
4. Pengajuan kemitraan aktif di produksi, dengan penugasan peninjau, persetujuan per kasus, dan audit. Layanan investasi eksternal, dokumen legal, persetujuan investasi dan transfer modal mengikuti otorisasi terpisah. [Alur Kemitraan](INVESTMENT_WORKFLOW.md)
5. Ukur kuota dan beban, verifikasi perangkat fisik dan klien MCP pihak ketiga, lalu siapkan keputusan rilis pada commit yang diuji.

Gunakan `git log origin/codex/pos-free..HEAD` dan `git diff --stat origin/codex/pos-free...HEAD` untuk meninjau berkas tiap milestone. Mulai sesi berikutnya dari kandidat ini, bukti pengujian dan daftar kelanjutan di atas.

## Growth sinematik · kandidat situs publik

Cabang `codex/cinematic-business-growth-website` berangkat dari basis `9a6988b`. Fase audit menangkap empat viewport dari beranda lama. Storyboard, model asli dan poster mengubah satu kedai menjadi kawasan usaha. Timeline, UI ponsel, simulator, Content Studio dan pengukuran telah masuk ke jalur produk yang ada. Tutorial, kalkulator dan halaman produk tetap dapat ditemukan melalui HTML dan sitemap.

Bukti kandidat dicatat di [Bukti pengujian](TEST_EVIDENCE.md#beranda-growth-sinematik). Sebelum produksi, gunakan revisi Git yang persis sama untuk build, dry run dan staging. Jadwal publikasi konten oleh Content Studio berbeda dari penerapan Worker ke domain produksi. Penerapan produksi untuk kandidat ini memerlukan persetujuan rilis tersendiri.
