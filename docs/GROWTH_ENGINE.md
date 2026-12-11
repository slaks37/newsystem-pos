# Growth Engine

## Pengalaman yang tersedia

Ruang **Naik Kelas** di `/app/growth` tersedia untuk pemilik merchant. Halaman menampilkan ringkasan 30 hari WIB, bukti penjualan pertama, target aktif dan nilai pembanding setiap target. Pemilik dapat membuat dan mengarsipkan hingga 20 target aktif. Akses POS tetap gratis ketika target berubah atau tercapai.

## Sumber dan periode

- Metrik harian berasal dari penjualan tunai yang telah diterima server dengan status pembayaran terverifikasi dan tanpa penanda rekonsiliasi. Omzet bersih mengurangi pajak. Retur penuh mengurangi omzet pada hari penjualan asal sehingga target lama mencerminkan retur yang diterima kemudian.
- Data diproyeksikan dari transaksi otoritatif di dalam transaksi D1. Entri harian memiliki kunci `(merchant_id, sale_day)`. Migrasi 0015 mengisi proyeksi dari data lama satu kali. Dasbor membaca proyeksi harian melalui rentang indeks. Pembukaan dasbor tidak memindai tabel penjualan.
- Target menyimpan jumlah Rupiah bulat, hari awal, batas waktu inklusif dan snapshot omzet periode pembanding dengan jumlah hari yang sama. Periode target dibatasi 366 hari. Nilai nihil dari periode tanpa catatan disimpan sebagai `null`. Jumlah nol dari data tercatat tampil sebagai Rp0.
- Metrik diperbarui saat membuka halaman, menyimpan target, mengarsipkan target, atau memuat ulang secara manual. Antrean offline hanya menjadi bukti setelah sinkronisasi diterima. Data target hanya dibaca dari cloud.

## Baseline kondisi usaha

Buka **Naik Kelas → Baseline usaha**. Kondisi awal dan terkini memakai 30 hari lengkap dalam WIB. Pemilik bisa menyimpan baseline pertama setelah 10 transaksi terkonfirmasi pada paling sedikit 5 hari berbeda. Snapshot menyimpan periode, versi metode, waktu penilaian, dan kategori target yang sedang berlaku. Kondisi terkini mengikuti data yang dikoreksi. Snapshot awal tersedia sebagai pembanding.

- Penjualan bersih setelah pajak dan retur, HPP transaksi, biaya operasional, dan jurnal kas serta bank menjadi sumber ukuran keuangan.
- Kondisi operasional mencakup outlet tercatat, staf aktif di POS, rekonsiliasi transaksi, dan hasil stok opname. Jumlah outlet dan staf menggambarkan keadaan saat pemeriksaan.
- Retensi memakai profil pelanggan yang ditautkan ke penjualan. Bukti dan kecukupan data terlihat pada rincian retensi.
- Prioritas dan catatan yang diisi pemilik ditampilkan sebagai keterangan pemilik. Angka POS disajikan terpisah.

## Target laba operasional dan retensi

Buka **Naik Kelas → Target laba dan retensi**. Pemilik dapat mengatur sasaran dan tenggat dalam WIB, melihat pembanding yang sama panjang, dan mengarsipkan target beserta bukti pencapaian. Tersedia 12 sasaran laba dan retensi aktif per usaha.

- **Laba operasional** menggunakan omzet bersih tunai setelah retur, dikurangi HPP dan biaya operasional yang tercatat. Angka tersedia saat seluruh transaksi yang dihitung memiliki HPP dan ada catatan biaya yang masih berlaku. Nilai negatif tampil saat hasilnya rugi.
- **Retensi pelanggan** membandingkan kelompok pelanggan yang tercatat membeli pada periode sebelum target dengan kelompok yang kembali membeli pada periode sasaran. Setiap profil dihitung sekali, sekalipun membeli beberapa kali. Retur penuh dan penjualan dengan omzet nol dikeluarkan. Sebelum tenggat, pengamatan berlangsung sampai tanggal saat ini dengan periode pembanding tetap.
- **Kecukupan retensi** membutuhkan sedikitnya 3 pelanggan pada periode pembanding serta 35% transaksi tertaut ke pelanggan di masing-masing periode. Bila cukup bukti dan belum ada yang kembali, hasilnya 0%. Pemilik juga dapat melihat retensi 30 hari lengkap di **Pelanggan & Keanggotaan**.
- **Riwayat** menyimpan pencapaian terverifikasi pertama beserta sumber dan tanggal pengamatan. Retur, rangkaian transaksi baru, serta pembalikan biaya memperbarui hasil saat ini.

## Target margin dan cadangan kas

Buat target di **Naik Kelas → Target margin dan kas**. Tanggal berlaku inklusif dalam WIB. Target dapat dimulai pada tanggal yang akan datang. Margin memakai basis points dalam API dan menerima desimal persen di formulir. Target kas memakai Rupiah utuh.

- **Margin kotor** menggunakan omzet tunai terkonfirmasi di luar pajak setelah retur, dikurangi HPP dari transaksi pada periode yang sama. Setiap penjualan harus memiliki HPP pada semua baris agar margin dapat dinilai. Periode pembanding berakhir sehari sebelum target mulai dan memiliki panjang yang sama.
- **Cadangan kas tercatat** menggunakan saldo jurnal Kas Outlet dan Bank & Settlement hingga tanggal pengukuran. Pembanding memakai saldo sampai sehari sebelum target mulai. Saldo mencakup pergerakan yang sudah dicatat di POS.
- **Pengukuran** tersedia dari hari pertama hingga tenggat. Data kosong atau HPP yang belum lengkap tampil sebagai belum cukup. Pencapaian pertama disimpan dengan nilai, periode bukti dan waktu verifikasi. Koreksi laporan memperbarui hasil saat ini dan riwayat pencapaian tetap dapat dibaca dari arsip.

Tersedia 12 target margin dan kas aktif per usaha, selain target omzet yang sudah ada. Seluruh cabang usaha termasuk dalam pengukuran. Periode pembanding diselesaikan dalam WIB sebelum digunakan.

## Target ekspansi outlet, akurasi stok, dan pelatihan tim

Buka **Naik Kelas → Target outlet, stok, dan tim**. Pemilik dapat membuat hingga 12 target operasional aktif dengan tenggat dan periode pembanding sama panjang dalam WIB. Halaman menampilkan hasil terkini, cakupan bukti, dan pencapaian pertama yang tetap tersedia dalam arsip.

- **Ekspansi outlet** menghitung outlet tambahan yang pertama kali menerima penjualan bersih terverifikasi dalam periode target. Outlet pertama usaha menjadi bagian dari jumlah outlet operasional. Retur penuh menghapus penjualan dari pengukuran terkini. Buat outlet dan tempatkan staf melalui **Perangkat & Tim**. Manajer outlet masuk dengan akunnya sendiri untuk menyiapkan katalog dan menjalankan POS di outlet tersebut.
- **Akurasi stok** memakai hitungan fisik yang sama dengan stok buku sebelum koreksi. Hanya opname yang diposting yang dihitung. Jika produk dihitung ulang, hasil terakhir per produk dalam periode berlaku. Target dapat dinilai setelah mencakup sedikitnya 30% produk aktif dan tiga produk jika tersedia. Katalog yang punya kurang dari tiga produk memakai seluruh produk aktif sebagai minimum.
- **Pelatihan tim** menghitung staf aktif yang mencatat kelulusan pertama pada setidaknya satu kuis Academy dalam periode tersebut. Satu staf dihitung sekali. Staf dapat membuka materi dan mengirim jawaban dari menu **Pelatihan**. Kuis dasar tutup shift dan stok opname tersedia gratis. Kelulusan yang tercatat bertahan saat kuis diulang.

Migrasi 0023 memakai waktu hasil lulus terakhir yang masih tercatat untuk riwayat Academy lama. Kelulusan baru mencatat percobaan berhasil pertama per staf dan pelajaran. Pengukuran historis persediaan dan tim memakai produk serta staf yang aktif saat evaluasi dan sudah terdaftar hingga akhir periode. Bukti capaian menyimpan angka pada saat verifikasi.

## Level bisnis

Aturan v1 mempertahankan enam tahap Starter, Builder, Grower, Scaler, Expander dan Investment Ready. Starter mempertahankan waktu transaksi pertama yang terverifikasi, termasuk untuk penjualan yang kemudian diretur. Builder memakai hari aktif, jumlah transaksi, kelengkapan HPP dan rekonsiliasi. Grower ke atas memerlukan bukti dari dua periode 30 hari lengkap, margin menurut sektor, dan kriteria operasional. Untuk usaha barang, bukti operasi berasal dari kecocokan stok opname. Untuk usaha jasa, bukti berasal dari pembelian berulang. Tahap lanjut mempertimbangkan biaya tercatat, laba dan Academy.

Dasbor memperlihatkan hasil terkini, level tertinggi yang tercatat, serta angka dan bukti yang dibutuhkan untuk tahap berikutnya. Riwayat menyimpan versi dan kriteria pada saat verifikasi. Level Investment Ready menunjukkan kesiapan untuk evaluasi usaha. Keputusan kemitraan dan investasi mengikuti alur peninjauan manusia serta persetujuan terpisah. [Panduan enam level](https://pos.newsystem.space/growth/levels)

## Misi dan XP

Misi disarankan berdasarkan sektor, level yang dicapai, target margin atau kas, dan kondisi catatan usaha. Bukti awal mencakup lima hari penjualan, HPP katalog, stok opname, catatan biaya, pelanggan berulang, kuis Academy, rekonsiliasi kasir, 30 hari aktif serta pencapaian target margin dan kas.

Sistem memeriksa bukti saat pemilik membuka Naik Kelas atau memilih **Verifikasi progres**. Catatan misi menyimpan jumlah bukti, periode, jenis verifikasi, aturan dan waktu. Rekaman XP dibuat sekali untuk setiap misi per usaha. First Sale tetap memberi 50 XP. Level memakai kriteria operasional dan finansial yang terverifikasi.

Pemilik menggunakan satu alur gratis untuk level, target dan misi. Operasi memakai D1 dan aset POS yang sudah ada.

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
