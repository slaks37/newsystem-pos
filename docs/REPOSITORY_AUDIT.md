# Audit awal New System POS

Tanggal audit 9 Desember 2026. Objek audit adalah default branch `main` pada [commit c853c4b36ab877fe24d56dd6af62ab78921f85a0](https://github.com/slaks37/newsystem-pos/tree/c853c4b36ab877fe24d56dd6af62ab78921f85a0). Verifikasi kode baru dirangkum di [bukti pengujian](TEST_EVIDENCE.md).

| Area yang diperiksa | Status awal | Bukti di source dan batasnya |
| --- | --- | --- |
| Arsitektur Rust dan edge | IMPLEMENTED | Cargo workspace, Leptos, IndexedDB, workers-rs, D1, SQLite Durable Object dan hibernasi WebSocket tercantum dalam manifest, Worker, dan konfigurasi. |
| Kasir tunai, katalog dan stok | IMPLEMENTED | UI dan API memproses penjualan, mutasi stok, diskon/pajak, HPP berbasis snapshot, struk, stok awal dan retur penuh melalui D1. |
| Sinkronisasi, replay dan restart | SECURITY REVIEW REQUIRED | Outbox D1 dan IndexedDB tersedia. Uji historis mencakup dua konteks Chrome, replay dan offline reload. Pengurangan stok memakai snapshot lama saat retry dan perlu diuji di bawah konkurensi. |
| Platform owner dan staf | SECURITY REVIEW REQUIRED | Bootstrap publik menjalankan cek jumlah akun terpisah dari penulisan. Flag MFA ditetapkan saat membuat akun. Login hanya memeriksa kata sandi dan API menggunakan peran dari token lama. |
| Akademi Bisnis | SECURITY REVIEW REQUIRED | Kursus, pelajaran, kuis dan progres tersedia. SSR keanggotaan memeriksa keberadaan header dan semula merespons dengan cache publik. Kuis anggota memerlukan pengecekan hak akses yang sama. |
| Studio Konten | SECURITY REVIEW REQUIRED | Draf, revisi, tahap editorial dan publikasi terhubung ke D1. Admin dan Studio perlu pengamanan sesi dan rendering; daftar konten menyisipkan respons API ke HTML. |
| Akses transaksi platform | SECURITY REVIEW REQUIRED | Dukungan dengan grant tersedia, tetapi pencatatan gagal diam-diam dan linimasa mengasumsikan siaran berhasil. Detail baris, filter dan paginasi belum lengkap. |
| Website dan SEO teknis | PARTIAL | Rust SSR menghasilkan metadata, halaman 404, sitemap, robots dan RSS. Belum ada bukti Search Console, permintaan keyword atau konversi. |
| Kontrak dan SDK | PARTIAL | API JSON digunakan oleh Leptos. Rute OpenAPI lama hanya memberi ringkasan dan mencantumkan beberapa metode tanpa handler. Empat SDK tidak ada. |
| MCP | PARTIAL | Discovery, pertukaran PKCE, daftar tool merchant dan revoke berjalan dengan test harness internal. Consent browser, binding resource, penggunaan klien independen dan verifikasi per klien belum terbukti. |
| Gateway dan webhook | NOT IMPLEMENTED | Kredensial MCP khusus tool. Outbox menyajikan event sinkronisasi internal. Registrasi aplikasi, otorisasi REST integrasi dan pengiriman webhook eksternal belum tersedia. |
| Otomasi pemasaran | PARTIAL | Definisi template, persetujuan, kuota dan riwayat eksekusi sederhana. Bukti status dan output template belum membuktikan eksekusi per node atau integrasi AI. |
| Analisis pasar | PARTIAL | Taksonomi produk, opt-in dan pembatasan kohor punya logika dan tes. Wawasan lanjutan, evaluasi model dan pengujian risiko re-identifikasi belum tersedia. |
| Pembayaran penyedia, aplikasi native dan Local Hub | BLOCKED | Dokumen arsitektur serta status QRIS belum membuktikan verifikasi provider atau perangkat fisik. Verifikasi memerlukan akses sandbox atau perangkat sesuai kemampuan masing-masing. |

## Rekonsiliasi bukti

- [Bukti historis](EXTENDED_TEST_EVIDENCE.md) mendokumentasikan suite yang pernah dijalankan pada Cloudflare Free. Hasil tersebut melekat pada deployment yang diuji saat itu, dengan batas cakupan yang tercantum.
- Respons penolakan SSR tanpa header tidak membuktikan validasi token atau entitlement. Satu tahap persetujuan workflow tidak membuktikan mesin workflow per node. Uji MCP internal tidak membuktikan interoperabilitas pihak ketiga.
- Konsumsi D1 dari suite historis tidak dapat diekstrapolasi sebagai kapasitas 1.000 pengguna aktif. Verifikasi produksi baru memerlukan artefak, migrasi, konfigurasi, dan pengujian pada revisi yang teridentifikasi.
- Perbandingan kemampuan fungsional dan dependensi pengujian terdapat di [matriks EPOS](EPOS_FEATURE_PARITY.md).
