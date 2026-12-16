# Peta Website New System POS

| Halaman | Rute saat audit | Status |
| --- | --- | --- |
| Aplikasi kasir dan penjualan offline | `/aplikasi-kasir`, `/kasir-tanpa-internet` | Rute SSR dengan canonical masing-masing pada revisi P0 |
| Beranda, fitur, jenis usaha, harga | `/`, `/features`, `/solutions`, `/pricing` | SSR tersedia |
| Restoran, minimarket, laundry, carwash, salon | `/solutions/restoran`, `/solutions/minimarket`, `/solutions/laundry`, `/solutions/carwash`, `/solutions/barbershop` | SSR tersedia. Status alur sektor di matriks EPOS |
| Publikasi dan Akademi | `/blog`, `/news`, `/learn`, `/learn/{kursus}/{pelajaran}` | Hanya publikasi terbit dan materi publik yang dapat masuk sitemap |
| Alat dan templat | `/tools`, `/tools/kalkulator-hpp`, `/tools/kalkulator-margin`, `/tools/kalkulator-bep`, `/tools/kalkulator-restock`, `/templates` | SSR tersedia, kalkulasi server saat ini |
| Pengembang dan penemuan | `/developers`, `/integrations`, `/api/v1/openapi.json` | Portal pengembang dan integrasi memiliki canonical serta metadata masing-masing |
| Bantuan, status, keamanan dan privasi | `/help`, `/status`, `/security`, `/privacy`, `/terms` | Halaman dasar |
| Mesin pencari | `/sitemap.xml`, `/robots.txt`, `/rss.xml` | Publik SSR |
| Kasir & merchant | `pos.newsystem.space/app` | Akun merchant dan staf outlet |
| Portal staf platform | `admin.newsystem.space` | Satu sesi MFA untuk Platform, CMS & Blog, dan Kemitraan sesuai peran. Akses cadangan melalui `pos.newsystem.space/admin`. Tautan lama `/studio` dan `/capital` membuka modul yang sesuai di portal. |

Rencana informasi website memperluas halaman produk untuk kasir HP, QRIS, cabang, layar dapur, pesan QR, kasir mandiri, toko online, stok, gudang, HPP, keuangan, pelanggan, loyalitas, keamanan dan asisten AI. Katalog perangkat, permintaan demo dan changelog publik memerlukan rute serta alur yang dapat diuji. Gunakan tautan internal yang relevan, pertahankan canonical rute aktif, dan terbitkan klaim fitur setelah dukungan pengguna terbukti. [Referensi pengelompokan fitur EPOS](https://www.epos.com.sg/features/)

## Kandidat Business Growth

`/pricing` dan `/pricing/` mengarah permanen ke `/why-free`. Situs memakai rute `/growth`, level, skor, misi, pencapaian, `/demo`, enam penjelas fitur, `/partnership`, `/investment`, dan Developer Hub. Daftar URL publik berasal dari registri SSR dan teruji melalui sitemap. `/app/growth` berada di aplikasi privat dan tidak masuk sitemap. Program kemitraan publik masih berupa informasi persiapan.
