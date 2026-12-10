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

Level resmi setelah Starter, kriteria per sektor, misi dengan bukti aktivitas, dan target selain omzet masih menjadi pekerjaan lanjutan. Ledger XP aktivitas dan penilaian kesiapan kemitraan memiliki fungsi masing-masing.

## Growth Score

Pemilik melihat Growth Score di `/app/growth` dan indikator pelanggan di `/app/customers`. Rentang awal mengambil 30 hari lengkap terakhir dalam WIB serta periode pembanding yang sama panjang. Penjualan pada hari berjalan menjadi bukti setelah hari itu berakhir. Setiap dimensi menampilkan bobot, indikator sumber, kecukupan bukti dan saran tindakan.

| Dimensi | Bobot awal | Bukti POS |
| --- | --- | --- |
| Kesehatan keuangan | 30% | Margin dari omzet bersih, HPP lengkap per transaksi dan biaya operasional yang masih berlaku |
| Pertumbuhan penjualan | 20% | Perbandingan omzet tunai terkonfirmasi pada dua periode |
| Keunggulan operasional | 20% | Persentase baris stok opname terposting yang cocok sebelum koreksi |
| Tata kelola | 15% | Persentase transaksi tunai dengan status terverifikasi dan rekonsiliasi yang sesuai |
| Pertumbuhan pelanggan | 10% | Persentase pelanggan teridentifikasi dengan pembelian berulang |
| Pembelajaran | 5% | Persentase hasil kuis Academy yang lulus |

Kasir dapat menghubungkan penjualan dengan pelanggan lewat kode anggota tepat di cabangnya. Pencarian mengembalikan kode dan ID saja. Pembayaran dari perangkat offline, retur, dan rekonsiliasi mengikuti status di server. Cakupan menggunakan total bobot dimensi dengan bukti cukup. Versi awal mensyaratkan 85%. Di bawah ambang, skor keseluruhan kosong. Ambang ini adalah konfigurasi operasional yang dapat ditelaah.

Pemilik dapat menyimpan snapshot dari hasil saat ini. Penyimpanan ulang hasil terakhir dengan bukti dan versi yang sama bersifat idempoten, termasuk dua permintaan bersamaan. Perubahan yang mengembalikan hasil ke kondisi lama tetap tercatat sebagai snapshot baru. Riwayat menunjukkan periode, cakupan, dan versi, serta menjelaskan perbedaan dari snapshot terakhir. Snapshot menyimpan agregat dan perhitungan pada saat dinilai.

Halaman publik `/growth/score` menjelaskan metode terbit. `/studio` mengelola judul dan panduan editorial melalui draf, tinjauan, persetujuan dan publikasi. Versi publik tetap tersedia selama pengerjaan draf baru. `/admin` menyediakan konfigurasi bertipe, pratinjau dengan data simulasi, peninjau terpisah, dan publikasi oleh pemilik platform. Perubahan metode tercatat menurut revisi beserta pembuat perubahan dan alasannya. [Kemitraan](INVESTMENT_WORKFLOW.md)

## Otorisasi dan versi data

Endpoint growth menggunakan sesi pemilik merchant dan mengambil tenant dari klaim server. Sesi kasir, token platform dan OAuth integrasi tidak memperoleh akses growth. Arsip target menggunakan tenant dan ID target. Penulisan berulang memakai kunci UUID per tenant dan menolak isi berbeda dengan kunci yang telah dipakai.

Bukti First Sale dan proyeksi bersifat privat. Demo kasir berjalan di memori browser tersendiri serta tidak menggunakan endpoint POS, ledger, atau Growth. [Data Governance](DATA_GOVERNANCE.md) · [Kontrak OpenAPI](../contracts/openapi.yaml)
