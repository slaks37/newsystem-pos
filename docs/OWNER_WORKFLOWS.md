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

Hanya label pesanan, ringkasan barang, tahap dan waktu berbagi yang ditampilkan di papan. Jangan sertakan informasi pribadi pada label. Papan memerlukan koneksi dan diperbarui setiap 15 detik saat dibuka di tab aktif, maksimal 100 tugas aktif per outlet. Keranjang tetap lokal. Kasir dapat menagih sebelum atau setelah pengerjaan. Pembayaran tidak menutup pekerjaan dan pengarsipan tidak menagih pelanggan. Pembuat bisa mengarsipkan lebih awal. Staf lain bisa mengarsipkan pada tahap terakhir. Arsip menghapus catatan dan rincian item dari papan serta menyimpan penanda untuk mencegah pengiriman ulang. Gunakan Titip lintas HP untuk menyerahkan keranjang. Papan belum menyediakan riwayat lengkap perubahan.

Uji lokal dengan `node tests/integration/order_board.mjs` dan `node tests/e2e/owner_sectors.mjs` pada server pengembangan port 8797.

## Kandidat lokal 0030

Jalankan migrasi 0029 dan 0030 berurutan sebelum mengaktifkan Worker baru. Uji pemulihan cadangan dan kompatibilitas klien lama lebih dahulu. Jalankan build web sebelum menyalakan server lokal agar Wrangler tidak memantau WASM sementara. Konfigurasi lokal dibuat ulang oleh `npm run dev` tanpa koneksi AI jarak jauh.

### Dari Kasir

- **Titip lintas HP** memindahkan keranjang tersimpan lewat outlet. HP kedua memilih **Ambil titipan**, **Simpan di HP ini**, lalu **Pindah ke kasir**. Satu perangkat dapat mengambilnya. Gunakan satu tab. Jika koneksi putus, ulangi pada perangkat yang sama. Jika perangkat hilang setelah klaim, belum ada pemulihan otomatis. Harga diperbarui dari katalog saat dibuka. Diskon, pajak dan pembayaran diisi kemudian.
- **Thermal Android** memerlukan aplikasi RawBT yang sudah dipasangkan ke printer. Struk dikirim dalam format ESC/POS 32 kolom dengan penyaringan karakter kontrol. Periksa hasil di perangkat asli. Gunakan Cetak untuk dialog sistem di perangkat lain.

### Dari Beranda pemilik

- **AI Coach** menyediakan model lokal dan pilihan online terpisah. Mode online menggunakan binding AI Cloudflare dengan batas empat permintaan per menit per usaha. Pertanyaan dan ringkasan opsional dikirim atas tindakan pemilik. Periksa kuota, biaya dan hasil jawaban nyata di lingkungan terhubung. Pengujian lokal tidak memanggil model.
- **Kalender** khusus salon memakai waktu WIB dan slot per stylist. Bagikan tautan publik. Setiap slot hanya menerima satu permintaan. Pembatalan menghapus kontak dari slot. Belum ada verifikasi nomor pelanggan atau aturan otomatis untuk menghapus kontak lama. Batasi akses dan tetapkan masa simpan sebelum peluncuran.
- **WhatsApp** hanya untuk konfirmasi booking yang diizinkan pelanggan. Konfigurasikan rahasia Worker `NS_WA_PHONE_ID`, `NS_WA_TOKEN` dan `NS_WA_TEMPLATE` untuk satu pengirim terpusat. Template bahasa Indonesia yang disetujui harus memiliki dua parameter isi berurutan, layanan dan waktu. Status diterima penyedia belum membuktikan pesan sampai. Jika tidak pasti, periksa manual agar tidak mengirim ganda. Belum ada pengingat berkala, webhook status terkirim atau percobaan ulang otomatis.
- **Resep** menghubungkan menu bertipe jasa dengan stok barang. Gunakan unit yang menghasilkan jumlah bahan dalam kelipatan 0,001. Server menghitung pengurangan dan HPP saat sinkronisasi memakai resep yang berlaku saat itu. Refund memakai mutasi asli. Estimasi saat offline belum menyertakan bahan. Barang jadi tetap memakai stok sendiri.
- **Komisi** memakai akun kasir transaksi, tarif ketika server menerima penjualan dan nilai setelah diskon sebelum pajak. Total mengecualikan transaksi yang direfund. Pembayaran gaji dan pembagian antarpetugas terpisah.
- **DP & cicilan** menerima transfer yang sudah diperiksa pemilik. Setiap transfer mendebit bank 1100 dan mengkredit uang muka 2200. Ketika saldo penuh, salin kode NS dari tagihan dan masukkan pada referensi Transfer penuh untuk satu transaksi senilai tagihan. Server mendebit 2200 dan mengkredit 1100 untuk mengimbangi debit bank di jurnal penjualan. Tunggu struk server. Jika respons terputus, cek riwayat sebelum mencoba lagi. Belum ada pembatalan DP sebelum penjualan atau kredit setelah penjualan. Perubahan cicilan tunai dijelaskan di bagian 0031.

### Verifikasi

- `node tests/integration/operations.mjs` memeriksa mutasi, refund, tarif, jurnal bank, pembayaran ganda, klaim antarperangkat, isolasi dan benturan booking.
- `node tests/e2e/operations.mjs`, `node tests/e2e/handoff.mjs` dan `node tests/e2e/owner_sectors.mjs` memakai Chrome dengan data buatan di port 8797.
- Uji perangkat masih memerlukan HP Android, printer yang dipasangkan dan akun WhatsApp Business dengan template.

## Kandidat 0031 · 15 Desember 2026

Terapkan berurutan setelah 0029 dan 0030. Belum diterapkan ke produksi.

### Cicilan dan komisi

- **Beranda → Operasional usaha → DP & cicilan**. Pemilik yang sudah membuka shift memilih Tunai atau Transfer per pembayaran. Uang tunai menambah setoran laci dan mendebit akun 1000. Transfer mendebit akun 1100. Keduanya mengkredit 2200. Tutup shift setelah memeriksa uang aktual. Jika respons jaringan terputus, muat ulang dan periksa riwayat sebelum mencatat lagi.
- **Kasir → Pelunasan DP**. Gunakan kode tagihan lunas untuk total yang sesuai. Satu kode berlaku satu kali. Implementasi memakai jalur transfer dengan jurnal pengimbang yang sudah ada. Laporan berbasis metode pembayaran masih dapat menampilkan pelunasan sebagai transfer meskipun saldo bank bersih benar. Refund setelah pelunasan mengikuti pengembalian nontunai dengan bukti bank. Belum ada refund tunai DP.
- **Beranda → Komisi → Bagi komisi per struk**. Tarif akun kasir menentukan nilai awal. Pilih dari 100 struk berkomisi terakhir lalu tetapkan porsi 2–20 pegawai aktif di outlet. Persentase harus berjumlah 100. Pembulatan kumulatif sesuai urutan tampilan menjaga jumlah rupiah. Periksa pratinjau sebelum konfirmasi final. Refund mengeluarkan seluruh porsi struk dari total aktif. Pembayaran upah tetap terpisah.

### Verifikasi

- Uji Chrome 360 piksel dengan Worker QA dan D1 lokal serta binding AI jarak jauh mengembalikan HTTP 200 dua kali. Model lama mengembalikan kesalahan 5028. Pengganti memakai Llama 3.2 3B dan mendukung respons choices maupun response. Gunakan `node tests/e2e/coach_online.mjs` hanya saat QA terisolasi dengan APP_ENV=qa dan AI remote aktif di 127.0.0.1 port 8806. Pengujian mengirim pertanyaan contoh tanpa ringkasan.
- Jalankan `node tests/integration/cash_commission.mjs` dan `node tests/e2e/cash_commission.mjs` pada server lokal 8797. Uji mencakup penolakan shift tidak valid, pembayaran campuran, pembagian senilai rupiah utuh, isolasi outlet dan refund.
- `node tests/integration/thermal_payload.mjs` mensimulasikan perintah RawBT 32 kolom dan pembatalan. Belum ada bukti kertas tercetak. Uji fisik dengan struk contoh dan periksa nomor, jumlah, total, karakter dan panjang cetakan.
- Draf WhatsApp di `infrastructure/whatsapp-booking.id.json` belum diajukan. Setelah akun tersedia, periksa status template dan pengirim dengan `node scripts/check-whatsapp.mjs` memakai empat variabel dari penyimpanan rahasia. NS_WA_WABA_ID hanya untuk pemeriksaan. Worker memakai NS_WA_PHONE_ID, NS_WA_TOKEN dan NS_WA_TEMPLATE. Jangan simpan token di Git. Opsi `--offline` hanya menguji urutan parameter. Skrip tidak mengirim pesan dan tidak memasang rahasia.
