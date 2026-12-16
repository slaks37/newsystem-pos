# Operasi Cloudflare New System POS

## Portal admin

`admin.newsystem.space` menggunakan CNAME DNS-only ke proyek Vercel `newsystem-pos-admin`. Konfigurasi di `infrastructure/admin-proxy` meneruskan halaman utama ke `https://origin-pos.newsystem.space/admin` dan meneruskan aset serta API staf ke origin yang sama. Pertahankan `PLATFORM_ADMIN_DOMAIN_ENABLED=false` agar origin tidak mengarahkan permintaan kembali ke proxy. Pasang hanya `origin-pos.newsystem.space` sebagai custom domain Worker. Domain admin harus tetap dikelola Vercel untuk TLS.

Periksa halaman login di `/` dan `/admin`, respons 401 dari `/api/v1/platform/console/access` tanpa sesi, serta 404 dari `/app`. Jalur alternatif tersedia di `https://pos.newsystem.space/admin`.

## Lingkungan dan akses

| Lingkungan | Worker | D1 | Rute |
| --- | --- | --- | --- |
| Lokal | Wrangler dan workerd | D1 SQLite lokal dengan penyimpanan sementara untuk tes | Loopback |
| Staging | `newsystem-pos-staging` | `newsystem-pos-staging-db` | [Staging](https://staging-pos.newsystem.space) |
| Integration sandbox | `newsystem-pos-sandbox` | `newsystem-pos-sandbox-db` | [Integration sandbox](https://sandbox-pos.newsystem.space) |
| Salinan pemulihan QA | Tanpa Worker | `newsystem-pos-qa-restore-db` | Akses operator D1 |
| Produksi | `newsystem-pos-api` | Binding `DB` dan `DB_SHARD_1` sampai `DB_SHARD_4` | [Produksi](https://pos.newsystem.space) |

Gunakan `npm run deploy -- --dry-run` untuk memeriksa target produksi tanpa mengunggah. Perintah `npm run deploy` memakai nama Worker produksi dari `infrastructure/cloudflare/wrangler.jsonc`. Kelima binding D1 memakai UUID tetap agar perubahan nama layanan tidak memindahkan data.

Binding, rahasia, lingkungan dan Durable Objects staging dan sandbox dipisahkan. Nama dan UUID D1 QA dikunci di `infrastructure/cloudflare/qa-targets.json`; skrip juga mencocokkan identitas D1 di Cloudflare. Semua permintaan QA menggunakan TLS dan autentikasi header operator atau cookie browser khusus host. Assets ikut melalui gate QA. Sandbox menerima callback hanya untuk fixture yang aktif dan lulus verifikasi tanda tangan. Worker QA menutup crawler dan menggunakan respons tanpa cache HTTP. Staging membatasi webhook outbound ke origin sandbox.

## Build, migrasi dan penerimaan QA

```bash
npm ci
npm run build
npm run test:p0
node scripts/cloud-qa.mjs staging credentials
node scripts/cloud-qa.mjs staging dry-run
node scripts/cloud-qa.mjs staging migrate
node scripts/cloud-qa.mjs staging deploy
node scripts/test-hosted-qa.mjs staging "$(git rev-parse HEAD)"
```

Gunakan working tree bersih untuk mengunggah build. Build mencatat SHA terpisah untuk Worker dan aplikasi web. Stored secrets QA berada di direktori lokal privat `.wrangler/qa`. Simpan backup dan laporan rinci pada penyimpanan operator yang terkontrol.

Sandbox pertama kali memakai `node scripts/cloud-qa.mjs sandbox legacy-schema` pada DB yang masih kosong. `node scripts/verify-d1-recovery.mjs` kemudian menanam fixture, mengekspor snapshot pra-migrasi, memulihkannya ke D1 QA kosong kedua, menjalankan migrasi dan mencocokkan hasil keuangan, persediaan dan event. Jalankan `node scripts/cloud-qa.mjs sandbox webhook-fixture` sesudah migrasi. Gunakan `sandbox deploy` dan `node scripts/test-hosted-qa.mjs sandbox "$(git rev-parse HEAD)"` untuk verifikasi API akun sintetis lama. Skrip pemulihan dapat melanjutkan setelah ekspor dan impor terverifikasi melalui nama direktori recovery yang sama. [Impor dan ekspor Cloudflare D1](https://developers.cloudflare.com/d1/best-practices/import-export-data/)

## Persiapan rilis produksi

1. Cocokkan commit yang disetujui, persyaratan GitHub, hasil staging, Worker version ID aktif, dan daftar migrasi D1 aktual. Minta persetujuan produksi eksplisit untuk jadwal perubahan, backup, uji smoke dan rencana kembali.
2. Catat skema, migration history dan saldo rekonsiliasi tanpa menyalin data produksi ke QA. Ambil bookmark D1 dan ekspor dengan akses operator yang disetujui. Verifikasi checksum dan tes impor di target terbatas. Pertimbangkan antrean browser yang belum terkirim. [Cloudflare D1 Time Travel](https://developers.cloudflare.com/d1/reference/time-travel/)
3. Cocokkan akun platform lama ke proses undangan MFA. Simpan rahasia pada secret store. Terapkan migrasi maju sesuai urutan pada jadwal yang disetujui. Terapkan versi Worker dan periksa SHA, versi aplikasi, versi Worker dan migrasi melalui health.
4. Uji status login owner/staf dan MFA, transaksi cash terkontrol, sinkronisasi dan rekonsiliasi, serta halaman publik, canonical dan sitemap. Catat perubahan kuota, error dan selisih.
5. Untuk gangguan Worker, kembalikan Worker ke version ID yang dipastikan kompatibel dengan skema aktif dan versi enkripsi/tanda tangan yang sudah tersimpan. Pertahankan data transaksi sejak rilis. Pemulihan database in-place memerlukan persetujuan insiden tersendiri setelah evaluasi transaksi yang sudah masuk semenjak snapshot dan antrean offline.

## Setelan GitHub

Jadikan **Lint and dependency security** dan **P0 acceptance and Worker dry run** sebagai required checks, minta review sebelum merge, dan lindungi `main` dari force push. Workflow PR menggunakan kredensial baca dan dry run lokal. Apabila deployment produksi lewat CI disetujui di masa depan, gunakan environment terproteksi, reviewer, dan token Cloudflare dengan scope minimum. Akses Administration yang berwenang diperlukan untuk menerapkan pengaturan branch protection pada repo privat. [GitHub protected branches](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches)

## Rollback setelah migrasi 0013

Sandbox menjalankan rollback aplikasi 0.11.0 ke 0.10.0 dengan skema 0013 tetap aktif. Data penjualan gabungan, pembayaran, stok dan jurnal tetap utuh. Worker lama menolak refund gabungan sebelum transaksi database selesai. Setelah kandidat 0.11.0 dipasang kembali, pengembalian dengan bukti transfer berhasil. Gunakan Worker yang mengenali pembayaran gabungan ketika menjadwalkan rollback setelah rilis fitur tersebut. [Bukti QA](TEST_EVIDENCE.md)
