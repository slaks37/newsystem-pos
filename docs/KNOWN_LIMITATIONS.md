# Keterbatasan yang diketahui

- Bukti untuk kandidat rilis berasal dari staging, sandbox dan salinan D1 QA di Cloudflare serta perangkat virtual lokal. Produksi publik masih versi 0.2.0. Migrasi produksi 0003–0005 menunggu persetujuan perubahan dan backup operator.
- Audit eksternal, kebijakan retensi formal, uji beban 1.000 pengguna aktif dan profil Cloudflare Free selama 12 jam masih terbuka. Kuota paket akun dan efektivitas rate limit lintas lokasi memerlukan pengukuran beban representatif.
- Klien mengirim sinyal offline. Penjualan offline tetap mengikuti rekonsiliasi untuk menjaga antrean tersimpan, termasuk ketika mendapati saldo stok negatif. Antrean IndexedDB tetap bergantung pada penyimpanan perangkat.
- Academy memakai entitlement di server. Distribusi akses dan pengalaman peserta dari aplikasi masih perlu diselesaikan.
- REST integrasi mendukung consent, refresh dan revoke untuk aplikasi terdaftar. Paket publik, Python/PHP, client credentials dan antarmuka koneksi masih terbuka. REST merchant, WebSocket, MCP dan API internal platform memakai kontrak dan izin masing-masing.
- Dynamic QRIS belum terverifikasi. Prasyaratnya adalah merchant sandbox dari PJP resmi, konfigurasi QRIS yang aktif, kredensial API, endpoint callback dan data settlement uji. [DOKU SNAP QRIS](https://developers.doku.com/accept-payments/direct-api/snap/integration-guide/qris)
- Penerimaan kasir fisik, perangkat native dan Local Hub, klien MCP eksternal, Search Console serta provider AI masih terbuka. Detail per fitur tersedia di [pelacak master](MASTER_IMPLEMENTATION_TRACKER.md).

- Shift kasir memakai satu laci aktif per kasir dan cabang. Pembukaan, pergerakan kas, hitung tutup dan persetujuan membutuhkan koneksi. Penjualan offline yang menyertakan ID shift dapat terhubung setelah tutup dan ditampilkan terpisah. Transaksi lama tanpa ID shift tetap bisa disinkronkan. Multi-laci fisik dan integrasi perangkat masih terbuka.

- Satu lembar opname mencakup hingga 20 produk agar penyesuaian bisa diproses atomik. Jika saldo atau biaya produk berubah setelah pengambilan snapshot, buat lembar baru dan hitung ulang. Transfer antar-cabang, pencatatan batch, dan penerimaan pembelian masih terbuka.

- Pemasok dikelola per cabang. Arsip mempertahankan identitas untuk dokumen historis. Persetujuan pesanan, penerimaan dan retur pemasok, jatuh tempo pembayaran dan saldo utang belum terhubung.
