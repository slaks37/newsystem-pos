# Growth Engine

## Pengalaman yang tersedia

Ruang **Naik Kelas** di `/app/growth` tersedia untuk pemilik merchant. Halaman menampilkan ringkasan 30 hari WIB, bukti penjualan pertama, target aktif dan nilai pembanding setiap target. Pemilik dapat membuat dan mengarsipkan hingga 20 target aktif. Akses POS tetap gratis ketika target berubah atau tercapai.

## Sumber dan periode

- Metrik harian berasal dari penjualan tunai yang telah diterima server dengan status pembayaran terverifikasi dan tanpa penanda rekonsiliasi. Omzet bersih mengurangi pajak. Retur penuh mengurangi omzet pada hari penjualan asal sehingga target lama mencerminkan retur yang diterima kemudian.
- Data diproyeksikan dari transaksi otoritatif di dalam transaksi D1. Entri harian memiliki kunci `(merchant_id, sale_day)`. Migrasi 0015 mengisi proyeksi dari data lama satu kali. Dasbor membaca proyeksi harian melalui rentang indeks. Pembukaan dasbor tidak memindai tabel penjualan.
- Target menyimpan jumlah Rupiah bulat, hari awal, batas waktu inklusif dan snapshot omzet periode pembanding dengan jumlah hari yang sama. Periode target dibatasi 366 hari. Nilai nihil dari periode tanpa catatan disimpan sebagai `null`. Jumlah nol dari data tercatat tampil sebagai Rp0.
- Metrik diperbarui saat membuka halaman, menyimpan target, mengarsipkan target, atau memuat ulang secara manual. Antrean offline hanya menjadi bukti setelah sinkronisasi diterima. Data target hanya dibaca dari cloud.

## Level, misi dan pencapaian

Aturan v1 untuk First Sale memberi 50 XP setelah satu penjualan tunai dengan nominal positif terverifikasi. Ledger menyimpan ID transaksi, versi aturan dan waktu penerimaan. Kunci tunggal per merchant dan aturan menjaga rekam jejak saat transaksi atau permintaan diulang. Bukti historis tetap tersedia setelah retur. Status awal Starter berasal dari bukti ini. Pentahapan Builder hingga Investment Ready masih berupa panduan pengembangan di halaman publik.

Skor 0–100, rekomendasi berdasarkan sektor, misi berbukti dokumen, aturan yang dapat diedit admin dan riwayat level resmi masih dalam rancangan. Satu dimensi penjualan belum mencukupi untuk skor kesehatan usaha. Perhitungan skor memerlukan syarat cakupan, periode, sumber terverifikasi, aturan versi dan pembuktian dampak. XP merupakan bukti aktivitas. Keputusan investasi memerlukan evaluasi manusia dan persetujuan terpisah.

## Otorisasi dan versi data

Endpoint growth menggunakan sesi pemilik merchant dan mengambil tenant dari klaim server. Sesi kasir, token platform dan OAuth integrasi tidak memperoleh akses growth. Arsip target menggunakan tenant dan ID target. Penulisan berulang memakai kunci UUID per tenant dan menolak isi berbeda dengan kunci yang telah dipakai.

Bukti First Sale dan proyeksi bersifat privat. Demo kasir berjalan di memori browser tersendiri serta tidak menggunakan endpoint POS, ledger, atau Growth. [Data Governance](DATA_GOVERNANCE.md) · [Kontrak OpenAPI](../contracts/openapi.yaml)
