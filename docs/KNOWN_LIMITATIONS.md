# Keterbatasan yang diketahui

- Verifikasi revisi ini menggunakan Worker lokal, D1 lokal, Durable Object lokal, dan Chrome desktop. Permintaan baca ke domain publik menguji deployment yang sudah ada. Verifikasi tidak mencakup perubahan baru di hosted.
- Uji beban 1.000 pengguna aktif, kuota nyata, kebijakan retensi backup/audit dan pemulihan D1 hosted masih terbuka. Angka pemakaian sebelumnya berasal dari suite historis, bukan profil beban produksi.
- Flag offline saat sinkronisasi masih berasal dari klien. Kebijakan stok yang menolak penjualan online masih menerima penjualan yang telah tersimpan offline agar antrean tidak hilang, dan menandai saldo stok negatif untuk rekonsiliasi. IndexedDB dapat dihapus oleh pengguna, browser atau sistem perangkat.
- Pelajaran anggota dipagari di server dan bisa diakses melalui bearer sesi merchant yang berhak. Tampilan peserta dan distribusi akses dari aplikasi masih perlu penyelesaian.
- API REST integrasi awal menyediakan persetujuan browser untuk aplikasi terdaftar. Sandbox hosted, client credentials, pemantauan koneksi dan adapter provider belum lengkap. Kontrak OpenAPI mencakup REST merchant/integrasi, sementara protokol WebSocket, MCP dan API internal platform terpisah.
- Webhook outbound lulus uji lokal untuk empat event dan masih memerlukan konfigurasi serta pengujian hosted. QRIS dinamis sandbox/live, shift kasir, pengelolaan pelanggan, aplikasi Tauri/Local Hub, persediaan lanjutan dan alur industri belum memenuhi penerimaan terhadap master prompt.
- Interoperabilitas MCP pihak ketiga, Search Console dan eksekusi provider AI belum diuji. Lihat [roadmap](UPDATED_ROADMAP.md) dan [audit repo](REPOSITORY_AUDIT.md).
