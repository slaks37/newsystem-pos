# MCP editorial New System POS

MCP membuat draf BLOG_ARTICLE di Studio New System POS. ChatGPT dapat memakai
blog_guide, list_posts dan create_draft. Slug harus unik. Semua draf ditinjau
dan diterbitkan dari Studio. Jadwal penulisan dibuat di ChatGPT.

## Sambungkan ChatGPT

Setelah Worker dan migrasi 0032 dirilis, pilih OAuth untuk server
https://pos.newsystem.space/api/blog-mcp dengan client ID new-system-blog.
Daftarkan URI callback yang ditampilkan ChatGPT sebagai variabel Worker
BLOG_MCP_REDIRECT_URI. Gunakan satu URI HTTPS persis dari chatgpt.com.

Simpan dua nilai acak independen sebagai rahasia Worker, masing-masing
minimal 32 karakter. BLOG_MCP_CLIENT_SECRET dimasukkan pada pengaturan OAuth
aplikasi ChatGPT. BLOG_MCP_PAIRING_KEY dimasukkan hanya pada halaman
otorisasi di pos.newsystem.space saat membuat koneksi. Gunakan penyimpanan
rahasia untuk membagikan kedua nilai. Akses kedaluwarsa setelah satu jam
dan dapat diperbarui sampai 90 hari sejak aktivasi. Untuk mencabut koneksi,
hapus baris grant terkait dari tabel blog_mcp_grants. Untuk menghentikan MCP
editorial sepenuhnya, hapus rahasia BLOG_MCP_CLIENT_SECRET dari Worker.

Panggil blog_guide dan list_posts dari chat biasa sebelum membuat jadwal.
Pastikan pengujian draf menghasilkan status DRAFT dan tampil di Studio.

## Prompt jadwal

> Gunakan MCP Blog New System POS di pos.newsystem.space. Baca panduan dan
> daftar draf atau artikel terakhir. Pilih satu masalah operasional UMKM
> Indonesia yang aktual, cek sumber dan tanggal, dan hindari topik duplikat.
> Susun judul, slug, ringkasan, kategori dan isi Markdown dalam bahasa
> Indonesia. Simpan satu draf lewat create_draft dan laporkan judul serta
> slug. Jika sumber atau koneksi gagal diverifikasi, laporkan kendalanya.

## Autopost dengan persetujuan editorial

URL callback stabil ChatGPT di konfigurasi produksi adalah https://chatgpt.com/connector_platform_oauth_redirect. Pastikan sama persis dengan yang ditampilkan saat menghubungkan klien. MCP hanya mendapat lingkup blog:draft. Gunakan koneksi khusus New System POS.

1. Di ChatGPT yang sudah terhubung, gunakan prompt jadwal di atas. Sertakan seo_title, seo_description dan tautan Markdown ke sumber serta materi terkait. Gunakan ## untuk subjudul dan tanda minus untuk daftar. Buat paling banyak satu draf per eksekusi. Jika judul atau slug sudah ada, hentikan pengiriman.
2. Di CMS, buka Baca isi dan metadata. Periksa contoh, angka, sumber dan tautan. Ajukan tinjauan lalu setujui versi yang benar.
3. Penerbit memilih tanggal dan waktu WIB lalu Jadwalkan WIB. Batalkan jadwal untuk kembali ke status disetujui. Terbitkan akan menayangkan langsung.
4. Worker memeriksa setiap lima menit. Hanya BLOG_ARTICLE berstatus SCHEDULED dengan waktu jatuh tempo dan revisi sesuai yang akan terbit. Cek halaman artikel, /blog, /sitemap.xml dan /rss.xml setelah cache diperbarui. Jika salah, pilih Tarik dari publikasi.

## Rencana pencarian

Hipotesis untuk pemilik UMKM Indonesia. Prioritaskan pertanyaan yang memberi jawaban operasional dan contoh terukur. Volume pencarian belum diukur.

| Pertanyaan | Halaman utama | Bukti dan langkah berikutnya |
| --- | --- | --- |
| Bagaimana menjual tanpa internet? | /kasir-tanpa-internet | Persiapan katalog, struk lokal dan sinkronisasi. Buka kasir. |
| Bagaimana membuat paket hemat? | /features/bundling | Bandingkan dua harga dan cek margin di /tools/kalkulator-margin. |
| Bagaimana menghitung HPP bila ada barang rusak? | /learn/operasional-pos-dasar/umkm-hpp | Biaya per unit layak jual. Coba /tools/kalkulator-hpp. |
| Kapan memesan stok lagi? | /learn/operasional-pos-dasar/umkm-stok | Kebutuhan selama waktu kirim dan stok cadangan. Coba /tools/kalkulator-restock. |
| Berapa target penjualan agar impas? | /tools/kalkulator-bep | Uji biaya tetap dan margin kontribusi. Baca /learn/operasional-pos-dasar/umkm-impas. |
| Apa biaya aplikasi kasir? | /why-free | Periksa cakupan fitur dan buka /demo. |

Sebelum perubahan, sitemap produksi menunjuk host origin, halaman kursus mengulang indeks, dan tidak ada artikel blog terbit. Pantau URL kanonis di Google Search Console dan Bing Webmaster Tools. Bandingkan impresi, klik, kunjungan rujukan AI dan pendaftaran per halaman dalam periode 28 hari yang setara. Pisahkan rujukan dari bukti kutipan jawaban AI.

## Pengaturan MCP & Autopost di CMS

Pemilik platform dan admin pemasaran membuka CMS & Blog → Pengaturan MCP & Autopost. Pilih Buat kode penghubung, salin kode dan buka plugin privat New System POS Blog. Tempel kode hanya pada halaman izin pos.newsystem.space. Kode hanya dapat digunakan sekali dalam 10 menit. Izin dapat dicabut dari CMS dan perlu disambungkan kembali setelah 90 hari. Klien plugin new-system-blog-chatgpt memakai PKCE tanpa client secret. Klien lama new-system-blog tetap terpisah dan memakai kedua rahasia Worker di atas.

Jadwal harian dijalankan Worker setiap lima menit. Workers AI hanya menerima skenario generik. Artikel disiapkan sebelum 08.00 WIB dengan status SCHEDULED. Slug praktik-YYYY-MM-DD membatasi satu artikel otomatis per hari. Jeda autopost menghentikan persiapan dan penerbitan otomatis seri ini. Jadwal manual dan izin draf ChatGPT berjalan terpisah. Jika AI gagal, lihat pesan di CMS. Sistem mencoba kembali pada pemeriksaan berikutnya.
