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
