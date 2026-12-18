# Retail, impor katalog, dan pelanggan

Operasi retail, impor katalog, penerimaan pemasok dan CRM tersedia pada versi gratis 0.12.0 di [POS New System](https://pos.newsystem.space/app). Skema produksi mencakup migrasi `0016`–`0018`. [Bukti rilis](TEST_EVIDENCE.md)

## Retail Umum dan Minimarket

Pilihan pendaftaran dan demo dipisahkan. Retail Umum menyediakan contoh toko bangunan dan mendukung satuan seperti batang, meter, atau sak. Minimarket menyediakan contoh barang eceran. Merchant retail yang sudah tersimpan tetap terbaca sebagai Retail Umum. Katalog menyimpan kategori, merek, SKU, kode barang internal, barcode, dan satuan per produk. Barang dengan merek berbeda dalam satu kategori dapat memiliki SKU dan saldo stok tersendiri.

## Impor katalog

Buka **Produk & Stok → Impor katalog, menu, atau layanan**. CSV menerima koma atau titik koma dengan kolom `sku,nama,harga,kategori,merek,kode_barang,barcode,satuan,hpp`. SKU, nama, dan harga dalam Rupiah bulat wajib diisi. Batasnya 60 baris. Produk hasil impor bersaldo awal nol sampai barang diterima atau stok disesuaikan.

Foto menu atau daftar layanan diproses dengan OCR Bahasa Indonesia di browser. Gunakan foto JPG, PNG, atau WebP hingga 12 MB. Format yang paling mudah dibaca menempatkan nama dan harga dalam satu baris. Periksa pratinjau, lengkapi SKU, unit, dan HPP, lalu simpan. Jika sebagian baris gagal, baris yang tersimpan tetap ada dan percobaan ulang memakai kunci baris yang sama.

Pilihan beberapa foto produk menggunakan nama berkas untuk mengisi nama produk. Pengguna mengisi harga sebelum menyimpan. Foto katalog dan nota diproses di perangkat. Katalog menyimpan metadata barang, sementara penerimaan menyimpan referensi nota dan rincian yang diperiksa.

### Google Drive

Buka **Impor katalog, menu, atau layanan**. Pilih hingga 60 gambar dari perangkat atau Google Drive. Untuk buku menu, sistem mencoba memisahkan baris nama dan harga. Beberapa harga pada satu baris menjadi produk terpisah per ukuran. Jika ukuran tidak jelas, periksa nama Varian 1, Varian 2, dan seterusnya. Angka pendek seperti 25 dianggap Rp25.000. Periksa kembali setiap harga dan lengkapi yang kosong. Hapus baris yang keliru atau tambah baris yang terlewat sebelum mencentang konfirmasi. Batas per kelompok adalah 300 draf. Foto satu halaman tidak dijadikan foto produk. Untuk memaksa satu kartu per gambar, centang Selalu buat satu produk per foto sebelum memilih file. Browser mengunduh gambar pilihan dengan izin `drive.file`, membaca tulisan secara lokal dan menyarankan nama. Jika tulisan tidak terbaca, periksa nama file yang diusulkan. Periksa setiap gambar dan isi harga sebelum menyimpan. Foto yang diperkecil disimpan bersama produk. Gunakan **Pilihan lain** untuk CSV atau foto daftar harga. [Privasi integrasi Google Drive](https://pos.newsystem.space/privacy#privacy-drive)

Untuk mengaktifkan pemilih langsung, siapkan Google Picker API, OAuth client web, dan browser key pada proyek Google Cloud Standard. Daftarkan origin aplikasi pada OAuth client. Batasi browser key pada origin aplikasi, `https://docs.google.com`, dan Google Picker API. Atur `DRIVE_PICKER_CLIENT_ID`, `DRIVE_PICKER_BROWSER_KEY`, dan `DRIVE_PICKER_PROJECT_NUMBER` sebagai variabel Worker. Nilai tersebut adalah setelan publik untuk browser. [Panduan Google Picker](https://developers.google.com/workspace/drive/picker/guides/web-picker)

## Pemasok dan nota

Tambahkan pemasok dari menu **Pemasok**. Pada **Pembelian**, pilih pemasok dan hubungkan kode barangnya dengan produk. Pasangan itu berlaku untuk satu pemasok pada cabang aktif. Pemilih nota mencocokkan kode barang internal, SKU, barcode, dan padanan pemasok. Jika hasilnya ganda, pilih produk yang benar.

Untuk nota bergambar, pilih **Baca foto nota pemasok**. Contoh baris yang bisa dibaca `PIPA-12 2 x 35.000`. Bandingkan daftar hasil baca terhadap nota asli dan isi manual baris yang belum terbaca. Staf yang punya hak menyetujui dapat mengisi nomor nota dan jatuh tempo lalu menekan **Konfirmasi nota dan terima stok**. Penerimaan mencatat stok, biaya rata-rata, jurnal utang dan event sinkronisasi melalui alur pembelian. Nomor nota yang sudah dikonfirmasi tidak dapat dipakai untuk menerima ulang barang dari pemasok yang sama. Staf gudang dapat menyimpan draf untuk persetujuan.

Centang **Jatuh tempo pemasok** untuk melihat penerimaan bertanggal menurut urutan tanggalnya. Tampilan ini mengikuti tanggal pada penerimaan. Pelunasan utang pemasok dengan jurnal pembayaran tersedia pada jalur pengembangan pembayaran tersendiri.

## CRM dan keanggotaan

Menu **Pelanggan** tersedia lintas sektor untuk pemilik, admin, pengelola outlet, dan staf keuangan pada cabang aktif. Simpan kontak dan catatan, lalu isi kode anggota unik untuk mengaktifkan keanggotaan. Pencarian menerima nama, nomor telepon, dan kode anggota.

Buku tagihan mencatat referensi, nominal, tanggal jatuh tempo, dan status lunas. Pengguna bisa melihat seluruh tagihan cabang atau pelanggan terpilih. Catatan tagihan dan penandaan lunas dilakukan manual. Pembayaran di kasir, jurnal kas, dan program poin memiliki alur tersendiri dari fitur ini.

## Agnes AI Vision

Aktifkan **Gunakan Agnes AI Vision** untuk mengirim foto pilihan yang sudah diperkecil ke Agnes. Hindari foto yang memuat data pribadi. Tanpa pilihan ini atau jika layanan gagal, aplikasi memakai pembacaan lokal. Untuk foto tanpa tulisan, periksa saran nama barang. Pada buku menu, cek tiap ukuran dan harga. Pada nota kulakan, cocokkan barang, jumlah, dan harga satuan sebelum mencatat penerimaan. Pemindaian saja tidak mengubah stok.

Worker memakai secret `AGNES_FREE_API_KEY` dari paket gratis dan model `agnes-2.5-flash`. Tanpa secret atau saat kuota habis, POS tidak beralih ke layanan berbayar. Mode development menonaktifkan permintaan eksternal ke Agnes.
