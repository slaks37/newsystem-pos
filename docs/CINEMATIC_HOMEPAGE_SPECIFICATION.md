# Beranda Growth sinematik

Beranda mengikuti satu kedai fiktif, Kopi Mula, sejak transaksi pertama sampai cabang dan komunitas usahanya terbentuk. Tujuan pengunjung tersedia sejak layar pertama. **Mulai Gratis** membuka pendaftaran POS dan **Jelajahi Perjalanan** menuju bab Starter. Navigasi bab menyediakan tautan HTML, indikator kemajuan, dan tombol **Kurangi Animasi**.

| Model | Penggunaan |
| --- | --- |
| Cerita | Sepuluh bab server-rendered. Satu adegan WebGL bergerak maju dan mundur mengikuti scroll. HTML menyediakan judul, narasi, CTA, angka contoh dan teks alternatif. |
| Mode ringan | Poster responsif dari sudut yang sama. Mode ini dipakai ketika WebGL gagal, perangkat atau koneksi terbatas, preferensi reduced motion aktif, atau JavaScript dimatikan. |
| Simulator | Lima koleksi aset industri dengan pilihan Retail Umum dan Minimarket terpisah, omzet awal dan target, 1–20 outlet, dan enam tujuan usaha. Adegan memperbarui jumlah outlet dan indikator omzet. Mode ringan menampilkan poster industri, jumlah outlet dan hasil perhitungan dalam HTML. |
| Handoff | Simulator menyimpan draf di browser ketika pengunjung memilih CTA. Setelah masuk sebagai pemilik, konfirmasi dan periode yang dipilih menulis target omzet serta opsi ekspansi melalui API Growth yang ada. Target ekspansi menyimpan selisih jumlah outlet. |
| Data usaha | Angka publik merupakan ilustrasi. Kemajuan di akun diukur dari data POS terverifikasi. Standar penilaian Growth, aturan staf dan sinkronisasi kasir mengikuti alur yang sudah ada. |
| Publikasi | Content Studio mengelola isi, kamera, preset adegan, transisi, urutan yang valid, aset, poster, jadwal, tinjauan dan sejarah revisi. |
| Biaya | POS dan level bisnis gratis. Pengajuan kemitraan sukarela dan dinilai oleh tim. |

## Jalur teknis

`crates/website-ssr` menghasilkan HTML dan metadata. `apps/web/cinematic` menghasilkan bundle JavaScript terpisah dari WASM aplikasi. Cloudflare menyajikan poster WebP lokal dan D1 menyimpan revisi serta penghitung harian. Pratinjau membutuhkan akun Content Studio dan dimuat dalam dokumen dengan CSP khusus. Halaman industri, Academy dan beberapa halaman produk memakai gambar adegan statis. Galeri pencapaian memakai sepuluh render lencana.

Canonical, sitemap, robots, RSS dan skema `SoftwareApplication` tetap tersedia. Beranda menerbitkan gambar Open Graph dan metadata yang bisa disunting. Halaman industri Retail Umum dan Minimarket memiliki jalur serta teks masing-masing. Kasir, checkout dan pelaporan memakai aplikasi operasional Leptos.

## Pengukuran

Peristiwa publik dicatat sebagai hitungan harian WIB. Detail yang diterima hanya bab atau industri yang disetujui. Ringkasan Content Studio mengambil jumlah pendaftaran, produk pertama dan transaksi diterima pertama dari tabel operasional. Hitungan publik dan data POS tidak dihubungkan ke kunjungan orang tertentu. Transaksi demo sepenuhnya lokal di browser.

Rujukan implementasi dan penerimaan tersedia di [Storyboard](STORYBOARD.md), [Timeline animasi](ANIMATION_TIMELINE.md), [CMS](CMS_SPECIFICATION.md), [Anggaran performa](PERFORMANCE_BUDGET.md), dan [Bukti pengujian](TEST_EVIDENCE.md#beranda-growth-sinematik).
