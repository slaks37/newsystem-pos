# Editor Beranda Sinematik

Buka Content Studio di `/studio` dan masuk dengan akun platform. Panel kiri memilih bab. Panel tengah menampilkan pratinjau HTML dan WebGL. Panel kanan mengubah label navigasi, judul, subjudul, salinan, CTA, contoh, aset, kamera, pencahayaan, transisi, lencana dan poster. Pilihan Desktop, Tablet, Ponsel menggunakan viewport 1440, 768 dan 390 CSS piksel. Pengaturan SEO berada di bawah editor. Pengaturan beranda dan FAQ dari versi sebelumnya tetap tersedia.

## Alur editorial

1. Simpan draf dan gunakan **Pratinjau** untuk meninjau versi yang sedang disunting.
2. Ajukan tinjauan. Editor atau admin pemasaran menyetujui atau meminta revisi.
3. Penerbit dapat menerbitkan versi yang disetujui sekarang atau menjadwalkannya. Waktu dipilih dalam zona browser dan dikirim sebagai ISO UTC. Jadwal dapat dibatalkan sebelum berjalan.
4. Revisi publik lama tetap digunakan sampai kandidat terbit. Pemeriksaan jadwal dilakukan saat beranda atau Studio dibuka, serta di handler terjadwal jika lingkungan sudah menyediakan pemicu. Perubahan status dan penunjuk revisi publik terjadi dalam satu pembaruan bersyarat pada D1.
5. **Pulihkan sebagai draf** menyalin revisi dari riwayat ke draf baru. Alur tinjauan dan penerbitan tetap berlaku. **Tarik beranda kustom** mengembalikan beranda standar.

Rust memvalidasi seluruh dokumen sebelum pratinjau, simpan dan penerbitan. Aset, kamera, pencahayaan, panjang teks, dan tujuan CTA mengikuti daftar yang disetujui. Pembuka dan penutup wajib tampil. Pembuka, Starter, Builder, Grower, Scaler dan Expander mempertahankan urutan pertumbuhan. Bab opsional dapat disembunyikan dan tiga bab setelah Expander dapat diurutkan ulang.

Konten draf berasal dari API privat dengan `no-store`. Pratinjau memakai dokumen ber-CSP, tidak mengikuti tautan eksternal dan tidak menghitung analitik. Admin pemasaran serta pemilik platform dapat melihat statistik publik dan aktivasi agregat 30 hari. Peran penulis dan dukungan tidak mendapatkan ringkasan tersebut.
