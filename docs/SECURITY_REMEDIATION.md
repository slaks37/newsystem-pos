# Pengamanan platform dan data usaha

## Kontrol dalam revisi ini

- Bootstrap pemilik membutuhkan rahasia operator khusus. Klaim pertama dan penanda selesai tersimpan atomik di D1. Migrasi menutup bootstrap pada instalasi yang sudah memiliki akun platform. Kredensial bootstrap hanya menerbitkan undangan MFA.
- Akun platform memerlukan kata sandi dan aplikasi autentikator. TOTP enam digit memakai HMAC-SHA1 interoperabel dan interval 30 detik. Secret TOTP tersimpan dalam AES-GCM dengan identitas akun sebagai data terkait. Kode setup berlaku 24 jam, tahap konfirmasi berlaku 10 menit, dan TOTP yang sudah dipakai tidak dapat dipakai ulang.
- Kode pemulihan ditampilkan satu kali dan disimpan sebagai hash. Kata sandi dan satu kode pemulihan membuka sesi pemulihan terbatas selama 10 menit. Reset mencabut sesi lama. Sesi kerja TOTP berdurasi delapan jam. Pemeriksaan tambahan berlaku untuk operasi sensitif setelah lima menit.
- Sesi platform lama dicabut saat migrasi. Pergantian peran, status aktif, kata sandi atau faktor MFA mencabut sesi terkait. Pemeriksaan merchant mengikat sesi ke perangkat, pengguna, peran aktif, usaha dan cabang.
- Akses materi anggota membutuhkan sesi merchant aktif serta entitlement untuk kursus dan usaha. Kuis menghormati status publikasi kursus dan hak akses yang sama. Halaman anggota menggunakan cache privat tanpa penyimpanan dan dikeluarkan dari indeks.
- Studio memakai node DOM dan `textContent`, CSP nonce per respons, serta token dalam memori tab. Logout mencabut sesi di server. Operator masih perlu menerapkan kebijakan akses browser dan perangkat untuk penggunaan produksi.
- Penjelajah transaksi hanya mengeluarkan data setelah pencatatan audit berhasil. Linimasa memakai `audit_events` yang tercatat. Baris audit baru memakai HMAC untuk mendeteksi perubahan isi, dan SQLite menolak UPDATE/DELETE melalui skema normal. Audit lama ditandai tanpa tanda tangan. Hak operator database tetap perlu dikontrol dan dipantau.
- Penjualan online dengan kebijakan blok memakai pengaman saldo dalam transaksi D1 yang sama dengan jurnal dan outbox. Penjualan yang telah tersimpan offline tetap memakai jalur rekonsiliasi. Flag offline masih berasal dari klien. Dokumen dan bukti pengujian membedakan kedua kasus itu.

## Persiapan operator sebelum rilis

Sediakan `AUTH_TOKEN_SECRET` dan `PLATFORM_MFA_SECRET` yang berbeda, dengan nilai acak minimal 32 karakter dari secret store. `PLATFORM_BOOTSTRAP_SECRET` hanya diperlukan saat instalasi benar-benar kosong. Kirim ke endpoint bootstrap sebagai `Authorization: Bearer …` melalui saluran operator dan hapus dari lingkungan setelah setup selesai. Jangan menaruh secret dalam `vars`, bundle atau Git. Setelah aktivasi, simpan kode pemulihan dalam penyimpanan yang disetujui. [Pengelolaan secret Cloudflare](https://developers.cloudflare.com/workers/configuration/secrets/)

Pada instalasi yang sudah mempunyai akun platform, periksa pemilik dan staf sebelum migrasi. Setiap akun lama memerlukan undangan MFA dari operator karena flag sebelumnya tidak membuktikan enrollment. Untuk akun yang aktif dan belum memiliki TOTP, operator yang berwenang dapat memperbarui `enrollment_hash` dengan SHA-256 dari kode acak (base64url tanpa padding), `enrollment_expires_at` dengan Unix epoch UTC saat kedaluwarsa, serta mengosongkan `pending_totp` dan `pending_totp_expires_at`. Cocokkan satu ID akun dan kirim kode secara privat, terpisah dari kata sandi. Lakukan prosedur pertama kali pada salinan D1 terisolasi dan verifikasi login, backup dan restore sebelum perubahan produksi.

## Rotasi dan retensi

`PLATFORM_MFA_KEYS` dan `PLATFORM_AUDIT_KEYS` menggunakan JSON dengan `active` dan `keys`. Setiap nilai di `keys` adalah 32 byte acak dengan Base64 URL-safe tanpa padding. Kunci berbeda per tujuan dan per lingkungan. Simpan key ID lama selama masih ada rekening MFA atau log yang menunjuknya.

Autentikator lama tetap dapat dibuka dengan `PLATFORM_MFA_SECRET`. Login TOTP yang berhasil membungkus ulang sekret ke kunci aktif dan mencabut sesi lama akun tersebut sebelum memasukkan sesi baru. Rotasi aktif membutuhkan versi rollback yang memahami envelope `v2`. Pertahankan rahasia MFA legacy hingga konfirmasi migrasi faktor aktif dan pending enrollment serta rencana pemulihan akun yang belum masuk.

HMAC audit baru menggunakan key ID. Tetapkan `PLATFORM_AUDIT_LEGACY_SECRET` ke nilai signing sebelumnya sebelum mengubah `AUTH_TOKEN_SECRET`, sehingga tanda tangan lama tetap dapat diverifikasi. Riwayat audit tersimpan append-only. Penyimpanan eksternal, kebijakan retensi, dan deteksi penghapusan operator masih membutuhkan tujuan arsip yang disetujui.

Login, bootstrap dan enrollment menggunakan rate limit Cloudflare per alamat sumber atau prefiks IPv6 /64 dan pembatas D1 atomik per akun. Counter Cloudflare bersifat perkiraan per lokasi edge. Verifikasi prakiraan kapasitas dan pola penggunaan bersama pemilik operasional sebelum rilis.
