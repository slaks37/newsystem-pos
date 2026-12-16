# Keterbatasan yang diketahui

- Produksi publik menjalankan versi POS gratis 0.8.0 dengan migrasi 0010. Kandidat Business Growth memiliki proses penerimaan dan otorisasi produksi tersendiri. [Master Implementation Plan](MASTER_IMPLEMENTATION_PLAN.md)
- Audit eksternal, kebijakan retensi formal, uji beban 1.000 pengguna aktif dan profil Cloudflare Free selama 12 jam masih terbuka. Kuota paket akun dan efektivitas rate limit lintas lokasi memerlukan pengukuran beban representatif.
- Klien mengirim sinyal offline. Penjualan offline tetap mengikuti rekonsiliasi untuk menjaga antrean tersimpan, termasuk ketika mendapati saldo stok negatif. Antrean IndexedDB tetap bergantung pada penyimpanan perangkat.
- Academy memakai entitlement di server. Distribusi akses dan pengalaman peserta dari aplikasi masih perlu diselesaikan.
- REST integrasi mendukung consent, refresh dan revoke untuk aplikasi terdaftar. Python tersedia dari repo. Paket publik, PHP, SDK Studio, client credentials dan pengelolaan koneksi lanjutan masih terbuka. REST merchant, WebSocket, MCP dan API internal platform memakai kontrak dan izin masing-masing.
- Dynamic QRIS belum terverifikasi. Prasyaratnya adalah merchant sandbox dari PJP resmi, konfigurasi QRIS yang aktif, kredensial API, endpoint callback dan data settlement uji. [DOKU SNAP QRIS](https://developers.doku.com/accept-payments/direct-api/snap/integration-guide/qris)
- Penerimaan kasir fisik, perangkat native dan Local Hub, klien MCP eksternal, Search Console serta provider AI masih terbuka. Detail per fitur tersedia di [pelacak master](MASTER_IMPLEMENTATION_TRACKER.md).

- Shift kasir memakai satu laci aktif per kasir dan cabang. Pembukaan, pergerakan kas, hitung tutup dan persetujuan membutuhkan koneksi. Penjualan offline yang menyertakan ID shift dapat terhubung setelah tutup dan ditampilkan terpisah. Transaksi lama tanpa ID shift tetap bisa disinkronkan. Multi-laci fisik dan integrasi perangkat masih terbuka.

- Satu lembar opname mencakup hingga 20 produk agar penyesuaian bisa diproses atomik. Jika saldo atau biaya produk berubah setelah pengambilan snapshot, buat lembar baru dan hitung ulang. Transfer antar-cabang dan pencatatan batch masih terbuka.

- Pemasok dikelola per cabang. Arsip mempertahankan identitas untuk dokumen historis. Pesanan 0.7.0 membutuhkan koneksi dan mencakup sampai 20 produk pada satu cabang. Penerimaan mendebit persediaan dan mengkredit utang usaha. Penerimaan parsial, pengiriman PO otomatis, retur pemasok dan jatuh tempo masih terbuka.

- Biaya 0.8.0 mencatat pembayaran bank yang sudah dilakukan di luar aplikasi atau beban yang masih terutang. Koreksi jurnal tercatat pada tanggal pembalik. Ringkasan WIB terbatas pada satu cabang dan 366 hari, dengan perubahan neto dari buku kas dan bank. Rekonsiliasi rekening bank dan penyelesaian utang memerlukan alur lanjutan.


- Naik Kelas memakai omzet tunai, target periode, dan bukti penjualan pertama. Skor 0–100, pengaturan aturan oleh admin, misi sektor, riwayat level dan Academy yang terhubung masih terbuka.
- Editor beranda memakai draf terstruktur, preview privat dan versi yang disetujui. Upload media, penjadwalan dan editor halaman lainnya masih terbuka. Editor artikel yang juga berhak menerbitkan dapat menyunting artikel tayang sesuai perilaku lama. Versi publik terpisah untuk artikel tetap dibutuhkan.
- Kemitraan dan kesiapan investasi saat ini memiliki halaman informasi. Intake, consent per kasus, ruang peninjau, dokumen dan portofolio masih menunggu implementasi dan tahapan persetujuan. [Rancangan Kemitraan](INVESTMENT_WORKFLOW.md)
- Utang pemasok 0.9.0 berasal dari penerimaan pembelian. Petugas keuangan mencatat referensi transfer yang sudah dilakukan. Alokasi lintas pesanan, pembayaran biaya terutang, jadwal pembayaran dan rekonsiliasi bank otomatis masih terbuka.

- Keranjang tertahan bergantung pada IndexedDB dan dapat dilanjutkan dari browser, merchant, cabang dan akun kasir yang sama. Harga saat melanjutkan berasal dari katalog yang tersedia. Data draf belum direplikasi lintas perangkat. Penjualan yang sudah diantrekan tetap mengikuti rekonsiliasi biasa.

- Pembayaran gabungan 0.11.0 menerima pencatatan satu porsi tunai dan satu porsi transfer yang sudah diterima. Pembayaran gabungan memerlukan koneksi dan pengguna dengan izin pencatatan transfer. Refund dilakukan penuh setelah porsi bank dikembalikan di luar aplikasi. Status transfer tetap `MANUALLY_CONFIRMED`. Klien yang menampilkan `payment_method` perlu mengenali nilai baru `SPLIT`. Worker sebelum 0.11.0 menolak refund gabungan pada skema 0013. Penyelesaian refund tersebut memerlukan Worker 0.11.0 atau yang lebih baru.
