# MCP editorial New System POS

MCP membuat draf BLOG_ARTICLE di Studio New System POS. ChatGPT dan Muse
dapat memakai blog_guide, list_posts dan create_draft. Slug harus unik. Semua
draf ditinjau dan diterbitkan dari Studio; MCP tidak punya perintah publikasi
atau penjadwalan. Jadwal penulisan dibuat di klien AI masing-masing.

Setiap grant terikat ke client ID yang membuatnya (migrasi 0041): kode
otorisasi dan refresh token ChatGPT tidak dapat ditukar oleh Muse, dan
sebaliknya. Akses kedaluwarsa setelah satu jam dan dapat diperbarui sampai
90 hari sejak aktivasi. Untuk mencabut koneksi, hapus baris grant terkait
dari tabel blog_mcp_grants.

## Sambungkan ChatGPT

Setelah Worker dan migrasi 0032 dirilis, pilih OAuth untuk server
https://pos.newsystem.space/api/blog-mcp dengan client ID new-system-blog.
Daftarkan URI callback yang ditampilkan ChatGPT sebagai variabel Worker
BLOG_MCP_REDIRECT_URI. Gunakan satu URI HTTPS persis dari chatgpt.com.

Simpan dua nilai acak independen sebagai rahasia Worker, masing-masing
minimal 32 karakter. BLOG_MCP_CLIENT_SECRET dimasukkan pada pengaturan OAuth
aplikasi ChatGPT. BLOG_MCP_PAIRING_KEY dimasukkan hanya pada halaman
otorisasi di pos.newsystem.space saat membuat koneksi. Gunakan penyimpanan
rahasia untuk membagikan kedua nilai. Menghapus BLOG_MCP_CLIENT_SECRET dari
Worker menonaktifkan token ChatGPT yang masih berlaku, tanpa memengaruhi
koneksi Muse.

## Sambungkan Muse

Muse adalah klien publik PKCE (token_endpoint_auth_method none, tanpa client
secret) dengan client ID terpisah:

- Endpoint MCP: https://pos.newsystem.space/api/blog-mcp
- Client ID: new-system-blog-muse
- Scope: blog:draft
- Resource: https://pos.newsystem.space/api/blog-mcp
- Callback yang diizinkan persis:
  - https://agent.meta.ai/api/hatch/oauth/callback
  - https://muse.ai/api/hatch/oauth/callback

Sebelum menghubungkan, simpan nilai acak minimal 32 karakter sebagai rahasia
Worker BLOG_MCP_MUSE_PAIRING_KEY, terpisah dari kunci ChatGPT. Nilai itu
dimasukkan hanya pada halaman otorisasi di pos.newsystem.space saat membuat
koneksi Muse. Selama rahasia itu belum dikonfigurasi, otorisasi dan
penukaran token Muse ditolak. Menghapusnya menonaktifkan token Muse yang
masih berlaku, tanpa memengaruhi koneksi ChatGPT.

Urutan rilis: jalankan migrasi 0041 sebelum atau bersamaan dengan deploy
Worker yang mengenal client Muse, lalu atur BLOG_MCP_MUSE_PAIRING_KEY.
Worker lama tetap aman selama migrasi sudah jalan karena grant baru dari
ChatGPT memakai client_id bawaan new-system-blog.

## Verifikasi

Panggil blog_guide dan list_posts dari chat biasa sebelum membuat jadwal.
Pastikan pengujian draf menghasilkan status DRAFT dan tampil di Studio.

## Prompt jadwal

> Gunakan MCP Blog New System POS di pos.newsystem.space. Baca panduan dan
> daftar draf atau artikel terakhir. Pilih satu masalah operasional UMKM
> Indonesia yang aktual, cek sumber dan tanggal, dan hindari topik duplikat.
> Susun judul, slug, ringkasan, kategori dan isi Markdown dalam bahasa
> Indonesia. Simpan satu draf lewat create_draft dan laporkan judul serta
> slug. Jika sumber atau koneksi gagal diverifikasi, laporkan kendalanya.
