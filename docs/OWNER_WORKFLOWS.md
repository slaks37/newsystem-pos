# Beranda owner dan operasional enam usaha

## Produksi d8eea43

Owner membuka Beranda untuk melihat level, XP, misi yang direkomendasikan sistem, kelas berikutnya, status kemitraan dan ringkasan outlet. Tombol Kasir membuka area transaksi. Kasir biasa tetap masuk ke transaksi. Kelulusan pertama pada misi Academy memberi XP sekali per usaha. Hari berjalan dihitung untuk kelulusan kuis. Penilaian level keuangan memakai hari yang sudah ditutup.

AI Coach menyediakan pertanyaan sesuai sektor, pilihan menyertakan ringkasan keuangan, dan akses pengaturan asisten eksternal lewat MCP. Tombol Minta saran hanya memakai model lokal yang sudah ada di browser. Jika browser tidak mendukungnya, pengguna bisa menyalin pertanyaan. Latihan, kalkulator dan tanda stok atau harga adalah aturan lokal. Tidak ada model yang mengeksekusi transaksi, mengirim pesan atau mengajukan kemitraan otomatis.

| Usaha | Praktik dan kalkulator | Alur pesanan lokal | Pengembangan tersisa |
|---|---|---|---|
| Kuliner | Biaya per porsi dan selisih per batch | Diterima, dimasak, siap disajikan, disajikan | Varian, tambahan per baris, resep yang mengurangi bahan, layar dapur lintas perangkat, pisah tagihan per orang, meja interaktif |
| Retail | Konversi dus dan satuan | Penawaran, penyiapan, pengiriman, penerimaan | Harga bertingkat, konversi otomatis di katalog, surat jalan, pengiriman parsial dan piutang langsung dari kasir |
| Minimarket | Ambang pemesanan ulang | Tahan keranjang dan lanjutkan | Batch, kedaluwarsa, promosi, label dan pemesanan ulang berbasis riwayat |
| Laundry | Tagihan, berat minimum dan DP ilustratif | Terima, cuci, keringkan, setrika, kemas, siap diambil | Tag cetak, bukti serah terima, saldo pelanggan, antar jemput, pengingat dan pencatatan DP |
| Carwash | Kapasitas dan bagi komisi tim | Antre, cuci, pemeriksaan, siap diserahkan | Identitas kendaraan terstruktur, foto, jalur dan penugasan, komisi otomatis serta riwayat durasi |
| Salon | Jadwal dan komisi produk serta jasa | Dipesan, hadir, dilayani, selesai | Kalender, cek benturan, booking publik, pengingat, paket sesi dan pembayaran komisi |

## Batas penggunaan

- Pesanan ditahan per browser, merchant, outlet dan akun. Isi label ringkas tanpa data pribadi. Gunakan satu tab. Saat dipindah ke kasir, pesanan keluar dari daftar dan harga terbaru digunakan. Simpan lagi sebelum menutup browser. Pesanan ini belum mendukung sinkronisasi, audit perubahan, atau pemulihan di perangkat lain.
- Barang lama tidak berubah. Jasa baru dapat dipilih lewat formulir satuan. Jasa tidak mengurangi persediaan, HPP persediaannya nol. Masukkan pengeluaran terpisah. Impor massal masih membuat barang.
- Online, peran berwenang dapat mencatat QRIS statis, transfer, kartu dan dompet digital setelah memeriksa bukti dana masuk. Pembayaran campuran hanya untuk tunai dan transfer. Refund penuh memerlukan alasan dan referensi pengembalian untuk bagian nontunai. POS tidak memindahkan dana. Transaksi nontunai manual tidak memenuhi syarat bukti kas terverifikasi pada metrik pertumbuhan yang hanya menerima tunai. Perlu aturan rekonsiliasi sebelum memperluas syarat.
- QRIS memakai kode milik merchant. Integrasi penyedia di luar lingkup. Belum tersedia refund sebagian, pencatatan tempo langsung di checkout, verifikasi otomatis, penguncian PIN cepat, printer termal native, laporan berkala via WhatsApp atau pengiriman otomatis. Bagikan struk memakai menu berbagi perangkat atau clipboard.
- Migrasi 0025–0028 telah diterapkan di produksi setelah uji pemulihan salinan database. Segarkan klien lama sebelum mencatat metode pembayaran baru. Pengujian perangkat fisik masih diperlukan.

## Kandidat lokal setelah rilis • Antrean tim

Migrasi 0029 menambah papan kerja untuk staf berakses kasir di outlet yang sama. Di Kasir, buka bagian pesanan sesuai sektor, simpan keranjang dan pilih **Bagikan ke tim**. HP kedua membuka bagian yang sama dan mengetuk **Muat ulang**. Tekan panah untuk melanjutkan satu tahap. Jika dua pengguna menekan bersamaan, muat ulang untuk mendapatkan tahap terkini.

Hanya label pesanan, ringkasan barang, tahap dan waktu berbagi yang ditampilkan di papan. Jangan sertakan informasi pribadi pada label. Papan memerlukan koneksi dan penyegaran manual, maksimal 100 tugas aktif per outlet. Keranjang tetap lokal. Kasir dapat menagih sebelum atau setelah pengerjaan. Pembayaran tidak menutup pekerjaan dan pengarsipan tidak menagih pelanggan. Pembuat bisa mengarsipkan lebih awal. Staf lain bisa mengarsipkan pada tahap terakhir. Arsip menghapus catatan dan rincian item dari papan serta menyimpan penanda untuk mencegah pengiriman ulang. Tidak ada pemulihan keranjang lintas HP atau riwayat lengkap perubahan.

Uji lokal dengan `node tests/integration/order_board.mjs` dan `node tests/e2e/owner_sectors.mjs` pada server pengembangan port 8797.
