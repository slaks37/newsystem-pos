# Pusat Kendali Platform

Masuk melalui `/admin` dengan akun platform serta autentikator. Studio menggunakan akun platform yang sama dengan pemisahan izin konten dan transaksi sesuai peran. Endpoint eksternal merchant memakai token yang berbeda.

## Penyelidikan transaksi

- Daftar `GET /api/v1/platform/transactions` membutuhkan `merchant_id` dan alasan `purpose`. Filter yang didukung meliputi `outlet_id`, `from`, `to`, `reference`, `product_id`, `category`, `payment_status`, `sync_status`, `limit` dan kursor `after`. Periode memakai RFC 3339 dan `to` eksklusif. Filter kategori mencerminkan katalog saat ini.
- Detail `GET /api/v1/platform/transactions/{sale_id}` memuat barang, jumlah, harga baris, pajak transaksi, pembayaran, mutasi, referensi jurnal, temuan risiko dan event audit yang benar-benar tersimpan.
- Staf dukungan memerlukan grant aktif dan terikat pada cabangnya jika diberi batas cabang. Peran pemasaran dan riset tidak dapat membaca transaksi. View dan detail harus berhasil diaudit sebelum data dikirim.
- Status cloud hanya mewakili transaksi yang sudah tersinkronisasi. Ringkasan platform memisahkan GMV transaksi merchant dari pendapatan platform. Nilai pendapatan platform masih membutuhkan sistem langganan aktual.

Daftar navigasi operasional, filter berbasis formulir dan manajemen grant lengkap masih perlu dikembangkan. Rincian mekanisme MFA dan migrasi tercantum di [remediasi keamanan](SECURITY_REMEDIATION.md).
