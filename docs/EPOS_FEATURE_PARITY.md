# Peta kemampuan New System POS dan EPOS

Audit fitur New System POS menggunakan default branch `c853c4b`. Referensi EPOS menggambarkan alur fungsi untuk restoran, ritel, stok, pembayaran, loyalitas, perangkat dan pelaporan. Produk Indonesia yang memakai QRIS, penyedia lokal, laundry, carwash dan salon dinilai terhadap kebutuhan master prompt. [Fitur EPOS](https://www.epos.com.sg/features/), [Pusat Bantuan EPOS](https://www.epos.com.sg/knowledge-base/), [EPOS360](https://www.epos.com.sg/epos360/)

Referensi pembanding mencakup checkout, laporan tutup kasir, bahan baku, transfer dan pesanan pemasok. [Katalog fitur EPOS](https://www.epos.com.sg/features/)

## Kasir dan operasional universal

| Kemampuan yang diminta | Status | Bukti atau pekerjaan tersisa |
| --- | --- | --- |
| Kasir tunai, barcode katalog, struk, pajak penjualan | STAGING PASS | Desktop Chrome, Cloudflare D1, perangkat kedua, struk dan jurnal. Pengaturan pajak per cabang dan biaya layanan masih PARTIAL. |
| QRIS dinamis terverifikasi | BLOCKED | Perlu merchant sandbox, kredensial, tanda tangan callback, pengecekan status serta rekonsiliasi penyedia pembayaran. Tidak ada bukti dana masuk. |
| Pembayaran terpisah, pembayaran sebagian dan uang muka | PARTIAL | 0.11.0 mencatat tunai dan transfer manual sebagai dua pembayaran. Saldo sebagian, uang muka dan gateway digital belum menjadi bagian alur ini. |
| Tahan dan lanjutkan transaksi | PARTIAL | 0.10.0 menyimpan draf pada browser dan identitas kasir yang sama. Keranjang lintas perangkat masih terbuka. |
| Buka/tutup kasir dan rekonsiliasi shift | STAGING PASS | Saldo awal, pergerakan kas, kas fisik, persetujuan independen, laporan dan audit teruji di Chrome dan Cloudflare D1 sandbox. |
| Retur penuh tunai | LOCAL PASS | Stok dan jurnal dikompensasi, aksi dibatasi peran. |
| Retur per item, tukar barang dan persetujuan refund | NOT IMPLEMENTED | Retur penuh tidak memenuhi ketiga alur ini. |
| Varian, modifier, komposit, resep/BOM | NOT IMPLEMENTED | Kategori, SKU dan satuan produk tunggal tersedia. |
| Biaya historis | PARTIAL | Biaya tercatat pada baris transaksi; riwayat penilaian stok belum lengkap. |
| HPP rata-rata tertimbang, konversi multi-satuan | PARTIAL | Penerimaan penuh di kandidat 0.7.0 memperbarui biaya rata-rata. Satuan pesanan mengikuti produk. |
| Serial/IMEI, batch dan kedaluwarsa | NOT IMPLEMENTED | Belum ada model pelacakan dan alokasi item yang dapat dijalankan. |
| Master pemasok | STAGING PASS | Kode cabang, kontak, pencarian dan arsip lulus sandbox 0.6.0. |
| Purchase order, penerimaan barang dan retur pembelian | PARTIAL | Kandidat 0.7.0 mencakup PO, persetujuan, penerimaan penuh, stok dan jurnal utang. Pembayaran utang dicatat per penerimaan pada kandidat 0.9.0. Penerimaan parsial dan retur pemasok masih terbuka. |
| Stok opname cabang | STAGING PASS | Saldo awal, draf hitung fisik, simpan parsial, posting idempoten dengan jurnal dan audit, serta proteksi konflik stok. |
| Gudang dan transfer antar cabang | NOT IMPLEMENTED | Saldo cabang tersedia. Alur transfer dua sisi masih terbuka. |
| Impor/ekspor produk, cetak label barcode | NOT IMPLEMENTED | Templat publik tidak mengimpor data dan scanner/label fisik belum diuji. |
| Pengeluaran, utang, piutang, laba-rugi lengkap, arus kas dan rekonsiliasi pembayaran | PARTIAL | Kandidat 0.8.0 menambah input biaya, pembalik, laba setelah biaya dan perubahan buku kas/bank per periode. Buku pembantu utang 0.9.0 mencakup penerimaan pembelian. Piutang, laba-rugi lengkap, klasifikasi arus kas serta rekonsiliasi penyedia masih terbuka. |
| Kelola pelanggan, keanggotaan, loyalitas, keanggotaan berbayar | NOT IMPLEMENTED | Tidak tersedia sebagai alur POS dengan penyimpanan dan tes. |
| Voucher, gift card dan referral | NOT IMPLEMENTED | Belum ada aturan penukaran, saldo atau jurnal kewajiban yang diuji. |
| Daftar harga fleksibel dan promo terjadwal | NOT IMPLEMENTED | Harga dasar, diskon per transaksi dan otorisasi manual tersedia. |
| Komisi karyawan | NOT IMPLEMENTED | Kalkulator berdiri sendiri. Pencatatan berbasis penjualan dan penyelesaian komisi belum tersedia. |
| Laporan konsolidasi multi-cabang | PARTIAL | Identitas cabang dan isolasi cabang ada. Operasi laporan merchant saat ini mengikat satu cabang per sesi. |

## Alur per sektor

| Sektor | Status | Kesenjangan operasional |
| --- | --- | --- |
| Restoran dan kafe | PARTIAL | Kasir tunai generik tersedia. Meja, denah, pesanan meja terbuka, split bill, KDS, pesanan pelayan, QR order, kios, printer dapur, layar antrean, modifier, dapur pusat, bahan baku, resep, batch produksi, bahan terbuang dan pengiriman memerlukan alur khusus. |
| Ritel dan minimarket | PARTIAL | Katalog SKU/barcode dan kasir tersedia. Varian, harga grosir, batch, kedaluwarsa, serial/IMEI, timbangan, transfer, layar pelanggan, kios mandiri dan permintaan bantuan belum divalidasi. |
| Laundry | PARTIAL | Profil sektor tersedia. Siklus order, harga berat/satuan, label QR, foto, DP, tahapan cuci sampai kemas, jemput-antar, notifikasi, bukti selesai dan penanganan insiden belum tersedia sebagai alur. |
| Carwash dan detailing | PARTIAL | Profil sektor dan kalkulator komisi tersedia. Profil kendaraan, pelat, antrean, bay, paket, penugasan, foto, daftar periksa, komisi tercatat dan keanggotaan belum tersedia sebagai alur. |
| Barbershop dan salon | PARTIAL | Profil sektor tersedia. Booking, shift staf, walk-in, histori layanan, penugasan, komisi, membership, preferensi, pengingat dan no-show belum tersedia sebagai alur. |

Bukti hosted historis hanya berlaku untuk suite dan deployment pada [bukti awal](EXTENDED_TEST_EVIDENCE.md). Hasil revisi keamanan dan POS tercantum di [bukti pengujian terbaru](TEST_EVIDENCE.md).
