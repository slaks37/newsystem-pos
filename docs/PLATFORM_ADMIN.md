# Pusat Kendali Platform

Masuk melalui `/admin` dengan akun platform serta autentikator. Studio menggunakan akun platform yang sama dengan pemisahan izin konten dan transaksi sesuai peran. Endpoint eksternal merchant memakai token yang berbeda.

## Navigasi pusat bisnis

**Owner / Super Admin** adalah peran tertinggi yang sudah ada (`platform_owner`). Semua menu tersedia, termasuk daftar staf dan status MFA melalui `GET /api/v1/platform/staff`, serta 100 catatan akses terakhir melalui `GET /api/v1/platform/audit-logs`. Admin platform biasa dan pemilik toko tetap memiliki cakupan terpisah. MFA, alasan pemeriksaan, penyamaran data pribadi dan persetujuan analitik tetap berlaku.

- Ringkasan menghitung data klien di seluruh basis data D1 yang terhubung. Konten terbit dihitung sekali di basis data utama. Penjualan hanya mencakup transaksi selesai yang sudah tersinkron.
- Pemilik dan admin platform dapat mencari nama atau ID di **Klien**, menyaring sektor dan memeriksa jumlah cabang dan perangkat. API `GET /api/v1/platform/clients` hanya menerima dua peran ini. Pemeriksaan transaksi mengikuti lokasi basis data klien. Pemeriksaan izin serta pencatatan audit tetap di basis data utama.
- **Tim & akses** membuat akun melalui `POST /api/v1/platform/auth/users`. Pemilik dapat membuat semua peran selain pemilik. Admin platform juga tidak dapat membuat sesama admin platform, analis keamanan, admin keuangan, atau teknisi operasional. Sampaikan kode penyiapan secara pribadi lalu hapus dari layar.
- **CMS & Blog** memisahkan artikel, beranda dan panduan skor. Penulis dapat mengajukan draf, editor dapat meninjau dan menerbitkan, penerbit dapat menerbitkan artikel yang telah disetujui.
- Hak akses berasal dari `GET /api/v1/platform/console/access`. Setiap API memeriksa peran di server. Tautan yang tidak diizinkan kembali ke modul pertama yang tersedia.

## Penyelidikan transaksi

- Daftar `GET /api/v1/platform/transactions` membutuhkan `merchant_id` dan alasan `purpose`. Filter yang didukung meliputi `outlet_id`, `from`, `to`, `reference`, `product_id`, `category`, `payment_status`, `sync_status`, `limit` dan kursor `after`. Periode memakai RFC 3339 dan `to` eksklusif. Filter kategori mencerminkan katalog saat ini.
- Detail `GET /api/v1/platform/transactions/{sale_id}` memuat barang, jumlah, harga baris, pajak transaksi, pembayaran, mutasi, referensi jurnal, temuan risiko dan event audit yang benar-benar tersimpan.
- Staf dukungan memerlukan grant aktif dan terikat pada cabangnya jika diberi batas cabang. Peran pemasaran dan riset tidak dapat membaca transaksi. View dan detail harus berhasil diaudit sebelum data dikirim.
- Status cloud hanya mewakili transaksi yang sudah tersinkronisasi. Ringkasan platform memisahkan GMV transaksi merchant dari pendapatan platform. Nilai pendapatan platform masih membutuhkan sistem langganan aktual.

Filter lanjutan dan pengelolaan izin dukungan masih melalui API. Rincian mekanisme MFA dan migrasi tercantum di [remediasi keamanan](SECURITY_REMEDIATION.md).

## Pemeriksaan sebelum rilis

Jalankan `npm run build`, `npm run test:p0` lalu `npm run test:p0 -- --admin` secara berurutan. Pengujian admin memakai dua D1 lokal sementara dengan batas dua klien di database pertama. Klien ketiga mencatat penjualan Rp50.000 di database kedua. Uji Chrome memeriksa akses Owner ke sembilan menu, nominal struk, log audit, pembuatan staf, dan penolakan akses penulis ke data klien. Pengujian ini tidak memerlukan akun produksi.
