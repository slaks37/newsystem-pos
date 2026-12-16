# Bukti penerimaan New System POS

## Rilis produksi Growth 3D pada 11 Desember 2026 WIB

Versi gratis 0.12.0 di `pos.newsystem.space` melayani 100% trafik melalui Worker `80073e2a-5f8b-4f97-b473-c1fca0fa3cb9` sejak pukul 21.32 WIB. Endpoint health produksi mengonfirmasi commit kandidat yang lulus staging, `796e5800dddd70f399508d59b39786e20b5aa58d`, dan D1 terhubung. Paket Cloudflare Free dan redirect `/pricing` ke `/why-free` terverifikasi.

| Pemeriksaan | Hasil |
| --- | --- |
| Cadangan dan migrasi D1 | PASS · Bookmark Time Travel dan ekspor privat dibuat sebelum migrasi. Checksum, uji pulih, integritas, dan saldo jurnal lulus. Simulasi mempertahankan isi 79 tabel lama dan menambahkan satu tabel serta dua indeks. Produksi melaporkan skema `0024_cinematic_journey.sql`. |
| Beranda dan simulator | PASS produksi · Chrome menjalankan 10 bab dalam satu dunia 3D dengan perubahan outlet 1 → 4 → 1, merender 14 outlet pada simulator, serta membuka mode ringan ponsel dan meneruskan skenario minimarket sampai layar pendaftaran. Simpan target setelah pendaftaran diuji di staging. |
| Content Studio, 12 Desember pukul 06.17 WIB | PASS produksi · Akun pemilik berhasil login dengan MFA dan membuka editor 10 bab. Judul uji tampil hanya di pratinjau privat. Pemeriksaan beranda publik mengonfirmasi judul rilis tetap tampil. API CMS menolak permintaan tanpa login. |
| Draf, publikasi, dan rollback CMS, 12 Desember pukul 08.46 WIB | PASS produksi · Draf revisi 2 tersimpan dan hanya muncul pada pratinjau privat. Publikasi menampilkan perubahan satu tanda titik di bab Kenapa gratis. Riwayat memulihkan isi awal sebagai revisi 3 dan publikasi uji ditarik. Hash HTML beranda sebelum dan sesudah uji identik. D1 menunjukkan beranda standar aktif dan tiga revisi tersimpan. Paket Cloudflare Free dan pengalihan ke halaman gratis terverifikasi setelah rollback. |
| HTTPS publik, 12 Desember pukul 06.06 WIB | Probe BrainStorm Network di Jakarta dan xTom di Singapura menjawab HTTP 200 dengan Worker rilis yang tepat dan D1 terhubung. Wow Internet Indonesia dan Netciti Persada di Jakarta, serta Jaringanku Sarana Nusantara di Pati, mengalami timeout sebelum HTTP. [Hasil pengukuran regional](https://api.globalping.io/v1/measurements/2s7ThLz0wSY1dk6oK00021fUg) |

## Uji ulang akses Jakarta dan Pati pada 12 Desember 2026 WIB

Pengukuran pukul 08.53–08.56 WIB menguji langsung beranda produksi di `pos.newsystem.space` dari jaringan yang sebelumnya gagal. [Uji beranda](https://api.globalping.io/v1/measurements/2rWsbsbdUUmgM161c00021fXN) · [Uji jaringan tambahan](https://api.globalping.io/v1/measurements/2n5TQuTGpVamF7Pv200021fXP)

| Lokasi | Hasil |
| --- | --- |
| Jakarta | Tiga probe Wow Internet Indonesia dan dua probe Netciti Persada timeout sebelum TLS. Deneva juga timeout, BrainStorm Network melaporkan `EHOSTUNREACH`, dan dua probe XL Axiata tetap timeout setelah memakai resolver publik. Telekomunikasi Indonesia membuka beranda dengan HTTP 200 pada satu pengukuran, lalu koneksinya terputus pada pemeriksaan lanjutan. Telkomsel membuka beranda dan `/why-free` dengan HTTP 200. |
| Pati | Dua probe Jaringanku Sarana Nusantara dan satu probe Star Nusantara Network timeout sebelum TLS. |
| Singapura | Beranda dan health menjawab HTTP 200. Service melaporkan rilis 0.12.0, Worker produksi `80073e2a-5f8b-4f97-b473-c1fca0fa3cb9`, dan D1 terhubung. [Hasil health](https://api.globalping.io/v1/measurements/2pMufVntLRH6ziekA00021fXN) |

Semua probe pembanding HTTPS berhasil mencapai Cloudflare. Resolver bawaan Wow, Netciti, dan Jaringanku mengembalikan dua alamat IPv4 Cloudflare yang sah. Koneksi langsung ke masing-masing alamat pada port 443 tetap timeout. Hostname staging yang berbagi alamat publik itu mengalami timeout yang sama. Salah satu probe XL mendapat `0.0.0.0` dari resolver bawaan. Resolver `1.1.1.1` mengembalikan alamat yang sah, tetapi TCP masih timeout. Probe IPv6 untuk tiga jaringan utama sedang tidak tersedia. [Pembanding Cloudflare](https://api.globalping.io/v1/measurements/2SYmQses9WUv88rcO00021fXN) · [Uji staging](https://api.globalping.io/v1/measurements/21WXeExVVBkhxpUHD00021fXP) · [Uji XL dengan resolver publik](https://api.globalping.io/v1/measurements/20Rt6KQARcCGRzZt600021fXQ)

Traceroute TCP dari Wow, Netciti, dan Jaringanku mencapai alamat pembanding. Kedua alamat POS tidak tercapai pada pengukuran yang sama. Hasil menunjukkan gangguan pada jalur ke alamat edge Cloudflare. Lokasi pasti gangguan memerlukan pemeriksaan operator jaringan atau Cloudflare. Cloudflare mengonfirmasi domain terikat pada Worker produksi dengan paket Free Website seharga USD 0. Telkomsel dan xTom mengonfirmasi `/pricing` mengarah ke `/why-free`. [Traceroute IPv4 pertama](https://api.globalping.io/v1/measurements/2Iy8k8jrDDMShwNPb00021fXO) · [Traceroute IPv4 kedua](https://api.globalping.io/v1/measurements/2JPRfd1nsDf9MbOea00021fXO) · [Traceroute pembanding](https://api.globalping.io/v1/measurements/2WGBDG8N77SqUwg7900021fXO) · [Uji paket gratis](https://api.globalping.io/v1/measurements/2jDnXuVfkbWDuf9bT00021fXQ)

### Eskalasi dan pemeriksaan lanjutan pada 12 Desember 2026 WIB

Uji pukul 09.42 WIB menemukan kegagalan di delapan jaringan Indonesia. Seluruh sembilan probe pembanding Cloudflare menjawab HTTP 200. Beranda dan health produksi menjawab HTTP 200 di 11 kota luar Indonesia, dengan D1 terhubung di semua probe health. [Uji Jakarta dan Pati](https://api.globalping.io/v1/measurements/2Vpuujt6hs7WBX7NM00021fYA) · [Uji health lintas wilayah](https://api.globalping.io/v1/measurements/2I8ZHesSPOcyfHowV00021fYA)

Laporan terkirim ke Wowrack, Netciti, Jaringanku, Star Nusantara, XLSMART, Deneva, OneProvider, Telin, dan Cloudflare NOC. Wowrack memberikan referensi `WOWSUP-75049`, dan XLSMART mengonfirmasi penerimaan. Email Cloudflare dengan referensi awal `3608175` mengarahkan laporan ke formulir NOC. Formulir menerima laporan P2 untuk gangguan akses regional. Akun Cloudflare terverifikasi memakai Free Plan. [Formulir Cloudflare NOC](https://www.cloudflare.com/noc/)

Uji ulang pukul 09.48 WIB membuka beranda melalui BrainStorm dan Telkomsel. Tujuh jaringan Indonesia lainnya masih gagal dan 11 probe luar Indonesia tetap menjawab HTTP 200. Pada pukul 09.55 WIB, BrainStorm dan Telkom masing-masing berhasil melalui satu IPv4. Probe XL berhasil melalui IPv6 dan mengalami timeout pada kedua IPv4. Kedua ISP di Pati tetap timeout pada kedua IPv4. [Uji ulang Jakarta dan Pati](https://api.globalping.io/v1/measurements/2f1wbSr8sQfR4Njdq00021fYG) · [Uji ulang lintas wilayah](https://api.globalping.io/v1/measurements/2bLQXigo0UIBShhZT00021fYG) · [Uji IPv6 Jakarta](https://api.globalping.io/v1/measurements/2S6MIhKfxWjbe4QzK00021fYN)

Uji pukul 09.59 WIB kembali menemukan delapan jaringan yang gagal di Jakarta dan Pati. Beranda tetap menjawab HTTP 200 di 11 titik luar Indonesia pada uji IPv4 dan IPv6 terpisah. Hasil terbaru dikirim ke Cloudflare lewat balasan pada referensi `3608175` dengan permintaan untuk mengaitkannya dengan laporan formulir NOC. XL dikirimi temuan tambahan bahwa satu probe IPv6 berhasil saat kedua IPv4 masih timeout. [Uji ulang regional](https://api.globalping.io/v1/measurements/2np2ksXKIVtLHb5nM00021fYR) · [Uji IPv4 lintas wilayah](https://api.globalping.io/v1/measurements/2bVwFO7Fsn5j5UTYg00021fYR) · [Uji IPv6 lintas wilayah](https://api.globalping.io/v1/measurements/2PEM2VLqIUiAmFkok00021fYP)

Uji lintas kota pukul 10.11 WIB menemukan Wowrack AS58381 timeout di Surabaya serta berhasil di Medan dan Denpasar. Jaringanku AS64300 juga timeout di Semarang. Pembanding Cloudflare berhasil di kelima probe. Temuan dikirim ke tiket Wowrack dan ke NOC Jaringanku. Pukul 10.16 WIB, enam jaringan masih gagal pada uji beranda di Jakarta dan Pati. BrainStorm, Telkom, dan Telkomsel berhasil pada pengukuran itu. [Perbandingan ISP antarkota](https://api.globalping.io/v1/measurements/2zldP57y37YW92JD900021fYd) · [Kontrol antarkota](https://api.globalping.io/v1/measurements/2OWyhMWnle3MYsyZ900021fYf) · [Uji regional pukul 10.16 WIB](https://api.globalping.io/v1/measurements/2qx36A6BHzGDrVtjD00021fYi)

Pukul 10.33 WIB, petugas Wowrack mengonfirmasi bahwa laporan dan hasil pengujian pada `WOWSUP-75049` diteruskan ke tim pemeriksa. Wowrack menyampaikan pembaruan dapat lebih lambat saat akhir pekan. Uji pukul 10.34 WIB masih menemukan kegagalan di delapan jaringan Jakarta dan Pati, sementara 11 probe luar Indonesia menjawab HTTP 200. [Uji regional](https://api.globalping.io/v1/measurements/2ZBQC8hWHoIzHZL1600021fZ0) · [Uji lintas wilayah](https://api.globalping.io/v1/measurements/2aSBJ22TB9ONdYU2D00021fZ0)

XLSMART meneruskan laporan kepada tim terkait dan meminta ID sambungan. Balasan memberikan ASN, alamat tujuan, hasil DNS, dan waktu kejadian yang tersedia dari pengukuran probe publik. Uji pukul 12.08 WIB masih menemukan enam jaringan gagal di Jakarta dan Pati. Satu probe Dubai timeout saat TLS pukul 12.09 WIB, lalu lima probe Dubai membuka beranda dan kedua IPv4 lulus TLS pada dua probe AS9009. [Uji Indonesia](https://api.globalping.io/v1/measurements/2RyLNfAVUMTZj65kh00021faW) · [Uji ulang Dubai](https://api.globalping.io/v1/measurements/2VluiH21wqM5G9Z8e00021faY) · [Pemeriksaan IP pertama](https://api.globalping.io/v1/measurements/2vbcOq8E5ZJCshJEl00021faZ) · [Pemeriksaan IP kedua](https://api.globalping.io/v1/measurements/2Dcs5ZbgpcytTfhrk00021faZ)

Pukul 12.13 WIB, sembilan probe yang sama menjalankan ulang permintaan beranda dan pembanding. Tujuh probe gagal membuka POS dan semua probe mencapai host pembanding. [Uji POS](https://api.globalping.io/v1/measurements/2DPIILUiIpGQ5J05300021fab) · [Uji pembanding dengan probe yang sama](https://api.globalping.io/v1/measurements/2OZAtDmZiq7ydCdB400021fab)

Pukul 12.27 WIB, tujuh dari sembilan probe Jakarta dan Pati masih gagal membuka beranda. Sembilan probe yang sama mencapai host pembanding dan 11 probe luar Indonesia membuka beranda dengan HTTP 200. XLSMART meminta data traceroute. Balasan menyertakan traceroute TCP port 443 dari kedua probe XL ke masing-masing IPv4 POS serta traceroute pembanding yang mencapai tujuan. [Uji regional](https://api.globalping.io/v1/measurements/2chB0qmirrAQppHWt00021fap) · [Uji lintas wilayah](https://api.globalping.io/v1/measurements/2CcvlCHxrH9zbvsHD00021fap) · [Traceroute pembanding XL](https://api.globalping.io/v1/measurements/23suU4xaWm3CweCCO00021fap)

Pukul 13.02 WIB, tujuh dari sembilan probe Jakarta dan Pati masih gagal dan 11 probe luar Indonesia membuka beranda. Sekitar pukul 13.06 WIB, Looking Glass resmi Jaringanku melaporkan `i/o timeout` pada TCP 443 ke kedua IPv4 POS. Alamat pembanding `104.16.123.96` berhasil. Hasil dikirim dalam rangkaian laporan Pati dan Semarang ke NOC Jaringanku. Akun Cloudflare terverifikasi kembali memakai Free Plan. [Uji regional](https://api.globalping.io/v1/measurements/29fURRxlDQGCVv5fr00021fbO) · [Uji lintas wilayah](https://api.globalping.io/v1/measurements/2SxJnYvg9c0eo12K500021fbO) · [Looking Glass Jaringanku](https://lg.jsn.net.id/)

## Beranda Growth sinematik

| Pemeriksaan | Bukti |
| --- | --- |
| Perjalanan 3D | Chrome mengamati satu adegan yang sama sepanjang 10 bab. Outlet terhitung 1 pada pembuka dan 4 pada Expander, lalu kembali menjadi 1 saat scroll dibalik. |
| Viewport dan akses | Semua bab ditangkap di 1440 dan 390 piksel. Pembuka juga diuji di 768 dan 1920 piksel. Tautan bab dapat diaktifkan lewat keyboard. Mode ringan diuji dengan preferensi gerak, WebGL tidak tersedia, konteks hilang, dan JavaScript dimatikan. |
| Simulator dan konfirmasi | Chrome mengubah industri, merender 14 bangunan, dan menghitung pertumbuhan yang dituju. Pendaftaran dari simulator membawa sektor pilihan, menunggu konfirmasi dan menyimpan target omzet serta selisih outlet. Data dibaca kembali melalui API dan seusai reload. |
| Regresi visual | Empat tangkapan checkout dasar di `.wrangler/cinematic-evidence/before`. Tangkapan kandidat dan simulator di `.wrangler/cinematic-evidence/screenshots`. Rekaman asli Chrome ada pada `scroll-desktop.webm` dan `scroll-mobile.webm`. |
| Regresi dan performa | 51 tes unit Rust dan 25 grup P0 lulus. Regresi mencakup CMS, perangkat ganda, kasir offline, stok, pembelian, biaya, webhook dan pemulihan D1. [Anggaran performa](PERFORMANCE_BUDGET.md) |
| Staging privat | Cloudflare Browser Run mengonfirmasi akses anonim ditutup, adegan WebGL yang sama berpindah 1 → 4 → 1 outlet, dan browser 390 piksel memakai mode ringan. Pendaftaran minimarket dan simpan target dari simulator lulus setelah konfirmasi eksplisit. |

Staging privat menguji commit `796e5800dddd70f399508d59b39786e20b5aa58d`, Worker `998ebbdc-478d-4751-939f-fc8a8035cd73` dan skema `0024_cinematic_journey.sql` dengan akun sintetis pada 11 Desember 2026 WIB. Commit yang sama diterapkan ke produksi pada 11 Desember 2026 WIB.

Artefak visual disimpan secara lokal karena merekam viewport aktual. Uji lengkap dijalankan melalui `npm run test:p0`. `tests/e2e/cinematic_journey.mjs` menghasilkan bukti bila `NEWSYSTEM_POS_CINEMATIC_EVIDENCE` diatur. Set `NEWSYSTEM_POS_SCREENSHOTS` untuk menghasilkan gambar mode tanpa JavaScript dari uji situs publik.

## Verifikasi HTTPS dan target operasional produksi pada 11 Desember 2026 WIB

Chrome melalui Cloudflare membuka `pos.newsystem.space` dengan Worker produksi `e236cf9d-91af-42e7-ae73-23a1f320c58d`. HTTP 200 dan TLS tervalidasi dari jaringan di Jakarta, Singapura, dan Buffalo. Health produksi mengonfirmasi D1 terhubung, versi 0.12.0, dan skema 0023. [Pengukuran HTTPS publik](https://api.globalping.io/v1/measurements/2yBOYPny0cYv9ZpY900021fL4)

| Pemeriksaan | Hasil |
| --- | --- |
| Ekspansi outlet | PASS produksi · Satu outlet tambahan dan akun manajer dibuat dalam usaha uji. Penjualan tunai simulasi menghasilkan bukti satu outlet baru. Pembacaan transaksi dan D1 mengonfirmasi retur serta nol penjualan uji tersisa dengan status selesai. |
| Akurasi stok dan pelatihan tim | PASS produksi · Stok opname terposting menghasilkan 100% pada satu produk uji. Staf lulus kuis Academy dari Chrome. D1 mencatat bukti akurasi 10.000 basis points dan satu staf lulus. |
| Formulir pemilik | PASS produksi · Chrome 390 piksel menyimpan masing-masing target ekspansi, akurasi stok dengan nilai 75,25%, dan pelatihan. D1 mengonfirmasi tiga target dan satu target ekspansi terarsip. Uji formulir memakai usaha sintetis terpisah dengan nol transaksi. |
| Versi gratis | PASS · `/pricing` mengarah ke `/why-free`. Chrome membuka materi gratis dan layar masuk Pelatihan. Pemeriksaan memakai akun Cloudflare Free dan kuota Browser Run yang tersedia. |
| Jalur Jakarta | Probe XL Axiata dan Deneva mengalami timeout pada koneksi TCP ke alamat edge domain POS sebelum TLS. Host kontrol Cloudflare menjawab HTTP 200 dengan TLS valid dari kedua jaringan. Rute custom domain POS terikat pada Worker produksi yang tepat. Gangguan pada kedua jalur tersebut masih teramati saat pengujian. [Uji jalur POS](https://api.globalping.io/v1/measurements/235JaH9qbPApUOsZ000021fLE) · [Uji host kontrol](https://api.globalping.io/v1/measurements/2vUuD9MaE3ZyRu8CR00021fLE) |

Pengujian mengonfirmasi retur melalui detail transaksi dan D1 karena respons POST retur berisi referensi transaksi dan jurnal. Pemeriksaan arsip memakai hasil simpan D1 setelah kartu berpindah ke bagian arsip yang tertutup. Bukti terperinci tersimpan privat pada direktori operator `.wrangler/production/growth-operations-308f73a`.

## Produksi target operasional pada 11 Desember 2026 WIB

Worker `e236cf9d-91af-42e7-ae73-23a1f320c58d` aktif untuk 100% trafik domain `pos.newsystem.space` di Cloudflare. Rilis memakai versi gratis 0.12.0, commit staging `308f73a008b7dfa6f4023f39cce3195bb0b74ede`, dan skema D1 `0023_growth_operations.sql`.

| Pemeriksaan | Hasil |
| --- | --- |
| Cadangan dan migrasi D1 | PASS · Bookmark dan ekspor privat diambil sebelum migrasi. Checksum cocok. Pemulihan dan simulasi mempertahankan isi 77 tabel lama. Produksi mencatat 79 tabel, kolom penempatan outlet, dan dua pelajaran Academy terbit. |
| Aktivasi di Cloudflare | PASS · Worker, tag commit, rute domain, binding produksi, dan nama rahasia diperiksa. Paket WASM dry run cocok dengan kandidat staging. |
| Login, materi dan versi gratis | PASS pada salinan produksi terisolasi · Chrome 390 piksel membuka login Naik Kelas dan Pelatihan. Dua pelajaran terbaca. Tujuh operasi baru menolak akses anonim, lima aset cocok dengan build, dan halaman harga dialihkan ke penjelasan versi gratis. |
| HTTPS publik | Pemeriksaan dari lingkungan operator timeout sebelum dan sesudah rilis. Status aktivasi Worker dan skema diverifikasi lewat Cloudflare. Alur lengkap dengan data sintetis lulus di staging. |

Worker sebelumnya adalah `b917229b-9cb5-46b8-8c2f-a20806503f59`. Cadangan dan laporan operator tersimpan privat. [Naik Kelas](https://pos.newsystem.space/app/growth) · [Panduan target operasional](GROWTH_ENGINE.md#target-ekspansi-outlet-akurasi-stok-dan-pelatihan-tim)

## Staging target operasional pada 11 Desember 2026 WIB

Staging privat `staging-pos.newsystem.space` menjalankan versi gratis 0.12.0 pada commit `308f73a008b7dfa6f4023f39cce3195bb0b74ede`, Worker `e4762fd3-8018-4c1f-967f-e7247f599226`, dan skema D1 `0023_growth_operations.sql`. Bookmark Time Travel diambil sebelum migrasi staging.

| Pemeriksaan | Hasil |
| --- | --- |
| Ekspansi outlet | PASS · Pembuatan outlet dan penempatan manajer lewat Chrome, pengulangan pembuatan tanpa duplikasi, pembatasan akses antar-usaha, serta penjualan pertama dan retur. Arsip mempertahankan capaian awal setelah retur. |
| Akurasi stok | PASS · Draf dan pemeriksaan dengan cakupan rendah belum menghasilkan nilai. Opname terposting memakai satu hitungan terakhir per produk. Koreksi dan hitung ulang memperbarui hasil. |
| Pelatihan tim | PASS · Dua pelajaran Academy tersedia di staging. Staf cabang mengirim kuis dari POS dan kelulusan masuk ke target. Pengulangan kuis dan kelulusan beberapa modul tetap dihitung satu kali per staf. Migrasi mempertahankan kelulusan lama yang masih tercatat. |
| Chrome 390 piksel | PASS · Buat outlet, pilih penempatan staf, masukkan target persentase berdesimal koma, selesaikan kuis, dan buka bukti di arsip. Regresi target omzet dan sinkronisasi offline lulus dengan label formulir yang berbeda. |
| Build dan regresi | PASS · 14 tes Rust pada domain dan SSR, 24 grup P0 lokal, 10 grup staging, dan 106 operasi OpenAPI. |
| Status rilis | Kandidat lulus staging. Produksi terverifikasi masih sehat pada versi gratis 0.12.0 dengan skema `0022_growth_business_baseline.sql`. Rilis kandidat tercatat pada bagian produksi di atas. |

Laporan operator tersedia di `.wrangler/growth-operations-final-p0.log`, `.wrangler/qa/staging/growth-operations-final-acceptance.log`, dan `.wrangler/qa/staging/growth-operations-final-regression.log`. [Panduan target operasional](GROWTH_ENGINE.md#target-ekspansi-outlet-akurasi-stok-dan-pelatihan-tim)

## Produksi baseline kondisi usaha, laba, dan retensi pada 11 Desember 2026 WIB

Versi gratis 0.12.0 di `pos.newsystem.space` melayani seluruh trafik melalui Worker `b917229b-9cb5-46b8-8c2f-a20806503f59`. Produksi memakai commit yang lulus staging `ab909d7ab1d627db69406fee54438f04e16a0f1f` dan skema D1 `0022_growth_business_baseline.sql`.

| Pemeriksaan | Hasil |
| --- | --- |
| Cadangan dan migrasi D1 | PASS · Bookmark dan ekspor privat diambil sebelum migrasi. Checksum cocok. Pemulihan di memori dan simulasi migrasi mempertahankan skema serta isi seluruh 74 tabel lama. Integritas dan foreign key lulus. Produksi mencatat 77 tabel serta empat trigger imutabilitas baru. |
| Kesehatan, aset, dan akses | PASS · HTTPS dan D1 sehat. Enam operasi Growth baru sesuai OpenAPI dan menolak akses anonim. Lima aset POS dan OCR cocok dengan staging. Chrome 390 piksel membuka panduan Growth dan layar masuk Naik Kelas. |
| Versi gratis dan konfigurasi | PASS · `/pricing` mengarah ke `/why-free`. Konfigurasi Picker, metode Growth Score, pengaturan pengajuan kemitraan, binding Worker dan nama rahasia cocok dengan versi sebelumnya. |
| Alur pemilik usaha | PASS di staging · Penyimpanan baseline, pengukuran laba dan retensi, serta arsip bukti diuji dengan data sintetis. Smoke produksi memeriksa rute publik, akses API, aset dan skema aktif. |

Worker sebelum rilis adalah `06179f5b-96a6-4835-916a-f2cee052aa2c`. Cadangan dan laporan operator tersimpan privat. [Naik Kelas](https://pos.newsystem.space/app/growth) · [Panduan Growth](GROWTH_ENGINE.md)

## Staging baseline kondisi usaha, laba, dan retensi pada 11 Desember 2026 WIB

Staging privat `staging-pos.newsystem.space` menjalankan versi gratis 0.12.0 pada commit `ab909d7ab1d627db69406fee54438f04e16a0f1f`, Worker `47dda4dc-bf67-4c50-ab24-3b390fc48961`, dan skema D1 `0022_growth_business_baseline.sql`. Backup Time Travel staging diambil sebelum migrasi.

| Pemeriksaan | Hasil |
| --- | --- |
| Baseline kondisi usaha | PASS · Rentang 30 hari lengkap WIB, batas 10 transaksi pada sedikitnya 5 hari, penyimpanan serentak, akses pemilik, dan isolasi usaha. Snapshot awal dan catatan pemilik tersimpan saat retur serta pembalikan biaya mengubah kondisi terkini. |
| Target laba operasional | PASS · HPP atau biaya yang belum cukup membuat hasil belum bisa dihitung. Laba negatif tetap tercatat sebagai angka. Retur dan pembalikan biaya memperbarui hasil, sedangkan arsip mempertahankan bukti pencapaian pertama. |
| Target retensi pelanggan | PASS · Pelanggan yang kembali dihitung satu kali per profil. Periode pembanding, batas kecukupan, 0% terverifikasi, dan pengecualian penjualan yang diretur penuh diuji. |
| Chrome 390 piksel | PASS lokal dan staging · Simpan baseline, masukkan target persentase dengan desimal koma, buka arsip bukti laba, dan lihat retensi di menu Pelanggan. |
| Build, migrasi, dan regresi | PASS · 13 tes Rust pada domain dan SSR, 23 grup P0 lokal, serta 10 grup staging. Regresi mencakup Naik Kelas, POS multi-perangkat, CMS, offline, retail, biaya dan stok opname. OpenAPI memuat 99 operasi. |
| Status rilis | Kandidat lulus staging. Saat verifikasi, produksi sehat pada versi gratis 0.12.0 dengan skema `0021_growth_progression.sql`. Rilis kandidat tercatat pada bagian produksi di atas. |

Laporan operator tersedia di `.wrangler/growth-business-exact-p0.log`, `.wrangler/qa/staging/growth-business-acceptance.log`, dan `.wrangler/qa/staging/growth-business-regression.log`. [Cara kerja Naik Kelas](GROWTH_ENGINE.md)

## Produksi Naik Kelas pada 11 Desember 2026 WIB

Versi gratis 0.12.0 di `pos.newsystem.space` melayani seluruh trafik melalui Worker `06179f5b-96a6-4835-916a-f2cee052aa2c`. Aplikasi memakai build staging `70e061151a36e69ffd355fe55c6d27a6e3de957b` dengan skema `0021_growth_progression.sql`.

| Pemeriksaan | Hasil |
| --- | --- |
| Cadangan dan migrasi D1 | PASS · Bookmark dan ekspor privat dibuat sebelum migrasi. Checksum dan uji pulih di memori memverifikasi jumlah baris 70 tabel lama, integritas, dan tanggal pencapaian Starter. Pemeriksaan produksi menemukan keempat tabel baru dan riwayat Starter yang cocok dengan ledger First Sale. |
| Halaman produksi | PASS · Chrome 390 piksel membuka panduan level dan misi lalu menuju login Naik Kelas. Empat operasi API baru tersedia di OpenAPI dan akses anonim ditolak. Lima aset POS dan OCR cocok dengan staging. |
| Versi gratis | PASS · Harga dialihkan ke halaman gratis. Konfigurasi Google Picker, metode Growth Score, serta pengaturan pengajuan kemitraan cocok dengan produksi sebelum rilis. |
| Alur pemilik usaha | PASS di staging · Uji ulang mencakup pembanding margin, perubahan saldo kas, retur, arsip, level, dan deduplikasi XP. Smoke produksi memeriksa halaman dan akses anonim serta membaca skema. |

Worker sebelum rilis adalah `e321f799-8bdd-4094-99ed-65a11a88f2b0`. Cadangan dan bukti terperinci tersimpan privat. [Naik Kelas](https://pos.newsystem.space/app/growth) · [Panduan Growth](GROWTH_ENGINE.md)

## Kandidat Naik Kelas pada 11 Desember 2026 WIB

Staging privat `staging-pos.newsystem.space` menjalankan commit `70e061151a36e69ffd355fe55c6d27a6e3de957b`, Worker `0cc1b63d-9f72-407d-88f9-dbfdd134cfb1`, dan skema D1 `0021_growth_progression.sql`. Backup Time Travel diambil sebelum migrasi staging. Kandidat menggunakan versi gratis 0.12.0.

| Pemeriksaan | Hasil |
| --- | --- |
| Target margin dan kas | PASS · Periode pembanding terverifikasi, HPP belum lengkap, koreksi retur, saldo akun jurnal setelah biaya, arsip dengan pencapaian tersimpan, dan isolasi tenant. |
| Level dan misi | PASS · Tes Rust menguji keenam tahap dan kriteria sektor. Tes API memverifikasi kenaikan ke Builder, penurunan hasil saat ini ke Starter setelah retur, riwayat yang tetap tersimpan, serta XP tunggal saat verifikasi berjalan bersamaan. |
| Chrome seluler | PASS · Pemilik membuka level dan misi, memasukkan margin berdesimal koma, melihat bukti pencapaian, dan membuka arsip target. |
| Regresi | PASS · 22 grup P0 lokal dan 9 grup staging, termasuk profil lama, omzet, offline, stok opname, biaya, CMS, Growth Score serta izin kemitraan. OpenAPI memuat 93 operasi. |
| Rilis | Saat penerimaan, kandidat berada di staging privat dan produksi memakai skema 0020. Rilis kandidat dicatat pada bagian produksi di atas. |

Laporan operator tersedia di `.wrangler/growth-progression-exact-p0.log`, `.wrangler/qa/staging/growth-progression-acceptance.log` dan `.wrangler/qa/staging/growth-progression-regression.log`. [Cara kerja Naik Kelas](GROWTH_ENGINE.md)

## Produksi Growth Score dan kemitraan pada 11 Desember 2026 WIB

Versi gratis 0.12.0 di `pos.newsystem.space` melayani 100% trafik melalui Worker `e321f799-8bdd-4094-99ed-65a11a88f2b0`. Aplikasi memakai commit yang diuji di staging `f0bb10e2108d56e1850a540d9763bb7859890842`, dengan skema D1 `0020_partnership_intake.sql`.

| Pemeriksaan | Hasil |
| --- | --- |
| Cadangan dan migrasi | PASS · Bookmark Time Travel dan ekspor privat dibuat sebelum migrasi. Checksum diverifikasi. Simulasi pemulihan di memori menjaga jumlah baris 62 tabel yang ada, integritas SQLite, dan foreign key. Migrasi 0019–0020 terpasang. |
| Growth Score | PASS · Metode publik versi 1 menampilkan enam dimensi. Chrome 390 px membuka metodologi dan tautan ke Naik Kelas. Konsol Admin dan Studio menyajikan halaman login platform. |
| Pengajuan kemitraan | PASS · Variabel Worker aktif pada versi yang menerima seluruh trafik. Tautan pengajuan membuka login POS. Akses anonim ke API pemilik, admin, Studio, dan peninjau ditolak. Konsol platform mengirim noindex dan no-store. |
| Versi gratis dan Google Drive | PASS · Redirect harga menuju penjelasan model gratis. Setelan Google Picker cocok dengan versi sebelumnya. Lima aset POS dan OCR cocok dengan kandidat di staging. |
| Uji alur masuk dan penelaahan | Skenario pengajuan, peninjauan, pencabutan, snapshot, dan persetujuan editorial menggunakan akun sintetis di staging. Smoke produksi mencakup rute publik, halaman login, pengaturan Worker, kesehatan D1, dan penjagaan akses anonim. |

Versi Worker sebelum rilis adalah `8ee69df7-24dd-4c04-a1ed-7dbf4dfdc9af`. Laporan verifikasi dan cadangan berada pada penyimpanan privat operator. [Metode Growth Score](https://pos.newsystem.space/growth/score) · [Pengajuan kemitraan](https://pos.newsystem.space/partnership) · [Alur Kemitraan](INVESTMENT_WORKFLOW.md)

## Google Picker produksi pada 10 Desember 2026 WIB

Versi gratis 0.12.0 di `pos.newsystem.space` memakai Worker `8ee69df7-24dd-4c04-a1ed-7dbf4dfdc9af`, commit `198f1785d6ac02496df55a6dfc881d68c1ac5284` dan skema `0018_customers_receivables.sql`.

- Google Picker API aktif. OAuth eksternal berstatus produksi dan memakai cakupan `drive.file`. Browser key dibatasi ke Google Picker API, origin POS, dan iframe Google Picker. Proyek Google Cloud memakai akses standar tanpa akun penagihan tertaut.
- Smoke produksi memverifikasi respons HTTPS, D1, setelan Picker yang disajikan ke browser serta layar masuk Google dari tombol impor. Produksi juga melayani pemberitahuan privasi dan redirect harga ke halaman gratis. [Pemberitahuan privasi](https://pos.newsystem.space/privacy#privacy-drive)
- Chrome QA memakai simulasi Picker untuk memilih dan menyimpan dua nama foto setelah harga dilengkapi. File PDF pada hasil simulasi dilewati. Sesi file pengguna pada Google Drive asli berada di luar skenario uji tersebut. [Alur katalog](RETAIL_OPERATIONS.md)

## Kandidat Growth Score dan kemitraan pada 10 Desember 2026 WIB

Staging privat memakai Worker `61b8539e-07a2-4622-a396-83e77c008a76` dan sandbox memakai Worker `04ce61cf-4bfc-4287-85f3-b1655b5376b5`. Keduanya menjalankan commit `f0bb10e2108d56e1850a540d9763bb7859890842` dan skema `0020_partnership_intake.sql`. Checkpoint D1 terpisah diambil sebelum migrasi.

| Pemeriksaan | Hasil |
| --- | --- |
| Build dan kontrak | PASS · Build pada SHA bersih, 21 grup P0 lokal, 9 tes Rust pada domain dan SSR, serta 89 operasi OpenAPI. Migrasi legacy mempertahankan penjualan, jurnal, persediaan, audit dan outbox. |
| Growth Score | PASS lokal dan staging · Data kosong menghasilkan skor kosong. Fixture enam dimensi mencapai cakupan 100%. Retur, biaya yang dibalik, perubahan skor dan penyimpanan snapshot bersamaan diuji. Kode anggota tertaut ke penjualan dan penjualan tenant lain ditolak. |
| CMS dan aturan skor | PASS lokal dan staging · Draf panduan privat, revisi terbit bertahan selama penyuntingan, persetujuan aturan memerlukan akun lain dan hanya pemilik platform dapat menerbitkan. Chrome staging membuka enam dimensi, menjalankan dua simulasi, membuka formulir CMS, dan memeriksa versi metode publik. |
| Kemitraan | PASS lokal dan staging · Dua merchant dan dua kasus terisolasi. Peninjau membaca agregat setelah izin per kategori. Pencabutan dan penarikan menghentikan akses dan menyimpan jejak audit. Chrome menguji navigasi POS, indikator pelanggan dan konsol peninjau. |
| Legacy dan pengaturan intake | PASS pada sandbox · Akun lama masuk dengan MFA, saldo dan stok cocok, audit lama tetap terbaca. Permintaan draf baru menghasilkan 403 dengan toggle default. |
| Status publik | Saat uji kandidat, produksi memakai rilis Google Picker. Rilis Growth Score dan pembukaan pengajuan kemudian dicatat pada bagian produksi di atas. |

Seluruh 19 grup staging lulus, termasuk Chrome POS, dua perangkat, antrean offline, kontrak SDK, dan retry webhook staging ke sandbox. Laporan operator tersimpan di `.wrangler/growth-p0-f0bb10e.log` dan `.wrangler/qa/staging/growth-acceptance.log`. [Growth Engine](GROWTH_ENGINE.md) · [Alur Kemitraan](INVESTMENT_WORKFLOW.md)

## Produksi Retail & Pelanggan 0.12.0 pada 10 Desember 2026 WIB

Rilis gratis di [POS New System](https://pos.newsystem.space) melayani 100% trafik melalui Worker `bac2ca8f-6289-498e-a7c5-2c890bb9a966`. Build produksi memakai commit `c5b03708d91b454ca6f5a393129d8745751615d7` yang lulus 21 grup P0 lokal dan 7 grup staging. Skema produksi kini `0018_customers_receivables.sql`.

| Pemeriksaan | Hasil |
| --- | --- |
| Backup dan migrasi | PASS · Bookmark D1 dan checksum ekspor diverifikasi. Uji pemulihan dalam memori dan penerapan migrasi mempertahankan isi 59 tabel lama, tanpa pelanggaran foreign key. Migrasi 0016–0018 berhasil diterapkan ke D1 produksi. |
| HTTPS, versi, dan aset | PASS · Domain menyajikan build yang disetujui, D1 terhubung, dan checksum aset aplikasi serta OCR cocok dengan build staging. |
| Chrome seluler | PASS · Halaman solusi membuka demo Retail Umum dan Minimarket yang sesuai. Demo tunai menghasilkan struk. Pilihan sektor di formulir daftar terpisah. OCR pada domain produksi membaca data gambar contoh daftar menu dan nota pemasok di browser. |
| Model gratis dan hak akses | PASS · URL harga lama mengarah ke halaman gratis. API katalog, pembelian dan CRM menolak permintaan anonim. OpenAPI 1.7 memuat operasi CRM dan padanan pemasok. |
| Uji transaksi merchant | Alur impor, penerimaan stok dan CRM diuji dengan akun sintetis di staging. Smoke produksi memakai demo dan OCR lokal tanpa penulisan data merchant. |
| Google Drive | Impor langsung masih membutuhkan konfigurasi Google Picker. Berkas unduhan Drive dapat dipilih dari perangkat. |

Versi Worker sebelum rilis adalah `61469f8e-311d-45ad-b868-6b25a1cceaad`. Bukti rollback, cadangan dan log rilis disimpan pada direktori privat operator. [Panduan Retail & Pelanggan](RETAIL_OPERATIONS.md)

## Kandidat Retail & Pelanggan pada 10 Desember 2026 WIB

Staging privat melayani commit `c5b03708d91b454ca6f5a393129d8745751615d7`, Worker `db9943e3-45ad-4ffc-81a2-4da01e9e1793`, dan skema `0018_customers_receivables.sql`. Commit yang sama diterbitkan ke produksi setelah penerimaan staging.

| Pemeriksaan | Hasil |
| --- | --- |
| Build, Rust, dan migrasi | PASS · Build head bersih, 45 tes Rust, dan 21 grup P0 lokal. Data transaksi dan saldo dari fixture legacy tetap cocok. |
| API retail | PASS · Pendaftaran dan login Retail Umum serta Minimarket, merek, kode barang unik, padanan pemasok, isolasi cabang, dan hasil pencocokan ganda. |
| Penerimaan dan tagihan | PASS · Tanggal invalid ditolak, nota yang diulang tidak menambah stok, saldo bertambah sekali saat penerimaan serentak, kode anggota unik, dan tagihan lunas tersimpan satu kali. |
| Chrome 390 px | PASS lokal dan staging · CSV, OCR dari piksel foto, nama file, nota dengan harga satuan, konfirmasi stok, anggota, dan jatuh tempo pelanggan. Google Picker memakai simulasi sebagai bagian dari uji browser. |
| Staging | PASS · 7 grup pada SHA di atas. Situs publik, API retail, Chrome retail, multi-perangkat, pemasok, pembelian dan kontrak OpenAPI 1.7. Permintaan QA anonim tetap 404. |
| Google Drive langsung | Lingkungan QA belum memiliki konfigurasi Google Picker. Impor foto dari perangkat atau berkas unduhan berjalan. |

Laporan lokal `.wrangler/retail-exact-p0.log`. Laporan staging `.wrangler/retail-staging-acceptance.log`. Metadata dan hasil per grup berada di `.wrangler/qa/staging/acceptance/c5b03708d91b454ca6f5a393129d8745751615d7/2026-12-10T10-40-54.283Z/`. [Panduan Retail & Pelanggan](RETAIL_OPERATIONS.md)

## Produksi versi gratis 0.12.0 pada 10 Desember 2026 WIB

Rilis disetujui dan tayang di [POS New System](https://pos.newsystem.space) pada commit `c3af5681da4cb5fabf819f880abd42c21f1a68ed`, Worker `61469f8e-311d-45ad-b868-6b25a1cceaad`, dan skema `0015_merchant_growth.sql`. Sebelum migrasi, bookmark D1 dan ekspor SQL diambil. Impor snapshot lokal, checksum, integritas, foreign key, dan rekonsiliasi mempertahankan hasil pada salinan uji.

| Pemeriksaan produksi | Hasil |
| --- | --- |
| HTTPS dan basis data | PASS · Health melaporkan 0.12.0, environment production, SHA dan skema yang disetujui, serta D1 terhubung. |
| URL lama dan model gratis | PASS · `/pricing` mengalihkan ke `/why-free`. |
| Chrome seluler | PASS · Demo menambah barang, menyelesaikan pembayaran simulasi dan membuka struk. Tautan menuju formulir pendaftaran yang tampil. |
| Perlindungan API | PASS · Profil Growth menolak permintaan anonim dengan HTTP 401. |
| Penerimaan dengan akun produksi | Belum diuji · Smoke publik memakai simulasi. Uji transaksi merchant dan volume dijalankan pada lingkungan QA. |

## Kandidat Business Growth 0.12.0 pada 10 Desember 2026 WIB

Commit aplikasi `c3af5681da4cb5fabf819f880abd42c21f1a68ed`. Staging `newsystem-pos-staging` memakai Worker version `58dc9275-beb0-4844-ae30-5d32050a2902` dan skema `0015_merchant_growth.sql`. Sebelum rilis di atas, produksi menjalankan `0.8.0` pada `656e8ec` dan skema `0010_operating_expenses.sql`.

| Pemeriksaan | Hasil |
| --- | --- |
| Baseline lokal | PASS · `npm run test:p0` terhadap versi gratis 0.8.0, 18 grup. |
| Build dan aset kandidat | PASS · `npm run build` dan staging dry-run. WASM web 1.824.124 byte. Bundle Worker dan aset masuk ke rute staging yang sudah ada. |
| Rust, formatter, kontrak | PASS · `npm run test:rust` melaporkan 45 tes. Clippy correctness native dan WASM, format, OpenAPI 68 operasi dan build SDK TypeScript lulus. |
| Penerimaan kandidat lokal | PASS · `npm run test:p0`, 19 grup, termasuk migrasi fixture lama, pemulihan D1, SSR, enam kalkulator baru, editor beranda dan aktivitas Growth. |
| Penerimaan kandidat staging | PASS · 10 grup melalui `scripts/test-hosted-qa.mjs`, meliputi situs dan demo, kalkulator, keamanan platform, dua perangkat, offline, shift, stok opname, pembelian, biaya dan transaksi konkuren. |
| Akses dan rilis | PASS · Metadata staging cocok dengan commit dan skema. Akses anonim QA tetap 404. Pengujian browser mencakup 390, 768 dan 1440 piksel, keyboard serta reduced motion. |
| Audit dependensi | PASS dengan dua peringatan pemeliharaan yang dikenal pada `chrono` dan `paste`. `npm audit --audit-level high` melaporkan nol kerentanan. |
| Uji volume representatif | Belum diuji · Smoke produksi tercatat di bagian rilis. |

Pemeriksaan awal kalkulator di staging menemukan permintaan browser tanpa cookie akses QA. Penggunaan kredensial same-origin memperbaiki alur, dan seluruh suite kemudian lulus pada kandidat di atas. Uji publikasi beranda dengan akun editorial berjalan pada D1 disposable lokal, dengan versi aktif tetap stabil selama suntingan. Screenshot Naik Kelas berasal dari merchant uji sintetis di staging.

Laporan lokal berada di `.wrangler/growth-candidate-local.log`. Laporan staging berada di `.wrangler/growth-final-staging-acceptance.log`. Metadata dan hasil per grup tersimpan pada `.wrangler/qa/staging/acceptance/c3af5681da4cb5fabf819f880abd42c21f1a68ed/2026-12-10T09-20-19.408Z/`. [Master Implementation Plan](MASTER_IMPLEMENTATION_PLAN.md) · [Growth Engine](GROWTH_ENGINE.md)
## Konkurensi kasir 0.11.1

Probe sandbox awal pada 0.11.0 menghentikan rangkaian setelah respons 409 saat tiga kasir menulis penjualan tunai serentak. Kandidat 0.11.1 mengulang konflik urutan D1 dengan jeda acak, memberi 503 dan `Retry-After` ketika outlet masih sibuk, dan membedakan referensi pembayaran atau refund yang sudah digunakan dari antrean sementara. Pengukuran ulang menyiapkan tiga sesi kasir dan 36 penjualan sintetis dalam satu cabang. Durasi terbatas dan CPU, baris D1 per transaksi maupun profil 1.000 pengguna selama 12 jam belum terukur.

Build lokal lulus 26 pemeriksaan P0. Trigger fixture lokal memaksa konflik sampai API memberi 503 dan `Retry-After: 1`. Sesudah trigger dilepas, permintaan yang sama menulis sekali dan retry mengembalikan penjualan yang sama.

Cloudflare integration sandbox pada 10 Desember 2026 WIB menjalankan v0.11.1, SHA `f3c46b945021a6fce3f3624ddf4207714fbe6afe`, Worker `57e4f06b-42e5-4d61-8518-0858bbe8c8b0` dan skema 0013. Tujuh kelompok penerimaan lulus, termasuk fixture lama, konkurensi, pembayaran gabungan, Chrome offline dua perangkat, serta kontrak Python, Rust dan TypeScript.

Pada satu cabang dan satu SKU, 36 dari 36 penjualan sintetis tercatat dengan 36 struk unik, saldo akhir 64 unit dan trial balance seimbang. Probe menghitung 45 request API. Satu respons 503 berhasil diulang dengan kunci yang sama. Latensi end-to-end tercatat p50 484 ms, p95 2.974 ms, maksimum 5.800 ms dan 2,31 penjualan/detik selama 15,59 detik. Hasil berasal dari Mac penguji melalui HTTPS. [PR #11](https://github.com/slaks37/newsystem-pos/pull/11)

Audit dependensi terbaru menemukan nol kerentanan npm dan dua peringatan pemeliharaan RustSec untuk `chrono` dan `paste`. [RustSec chrono](https://rustsec.org/advisories/RUSTSEC-2026-0543), [RustSec paste](https://rustsec.org/advisories/RUSTSEC-2024-0436)

## Pembayaran gabungan 0.11.0

Suite memeriksa kas dan transfer di satu struk, petugas yang diizinkan, referensi unik, dua permintaan serentak, kembalian per porsi tunai dan refund berpasangan. Pengujian mencocokkan saldo stok, kas shift dan dua akun jurnal. Status transfer dicatat sebagai `MANUALLY_CONFIRMED`. Fixture memakai uang uji. Suite P0 lokal lulus 25 pemeriksaan, termasuk restore D1 lokal dan antrean offline. Clippy native/WASM serta tes Rust lulus pada batas pemeriksaan CI.

Cloudflare sandbox menjalankan v0.11.0, SHA `a2821c26ceadcdb162e8b623cfe5a91d7dbba860`, Worker `d0ac7d8a-c49e-441e-8358-17902e52ee9c` dan migrasi `0013_split_bank_payments.sql`. Enam kelompok lulus, meliputi legacy, pembayaran gabungan, Chrome 390 px untuk pembayaran dan keranjang, Python, serta OpenAPI dan kedua SDK. Fixture Rp11.100 memisah Rp5.100 ke kas dan Rp6.000 ke bank. Refund membalik kedua porsi dan stok tepat sekali.

Rollback Worker sandbox ke v0.10.0 berjalan di skema 0013. Percobaan refund gabungan lama menghasilkan HTTP 500 pada penjaga D1. Status penjualan, dua pembayaran, mutasi persediaan serta debit dan kredit sebelum percobaan tetap cocok. Setelah Worker v0.11.0 yang sama kembali aktif, satu refund terotorisasi berhasil dan jurnal seimbang. [PR #10](https://github.com/slaks37/newsystem-pos/pull/10)

## Keranjang tertahan 0.10.0

Chrome menguji penyimpanan tanpa jaringan, reload, pemulihan PPN, simpan ulang, checkout serentak pada dua tab, sinkronisasi dan isolasi setelah ganti akun. P0 juga menguji antrean lama melalui pembaruan Service Worker v3 ke v5. Fixture D1 mencocokkan satu penjualan, pembayaran, mutasi stok, jurnal dan audit untuk ID keranjang yang sama. OpenAPI 1.7 mempertahankan 69 operasi dan kompatibilitas payload tanpa atribut `held_cart_id`. Suite P0 lokal lulus 23 pemeriksaan.

Sandbox menjalankan v0.10.0, SHA `211943789531dc422057f480645489d4648102af`, Worker `7d4e7b18-d325-44fc-9c4f-2589958401ba` dan D1 `0012_held_cart_reference.sql`. Legacy MFA/data, referensi dan ledger penjualan, Chrome viewport 390 px, Python dan kontrak Rust/TypeScript lulus. Dua tab membayar draf yang sama saat offline. Setelah koneksi kembali tepat satu penjualan dengan dua unit dan PPN Rp2.200 tersimpan. [PR #9](https://github.com/slaks37/newsystem-pos/pull/9)

## SDK merchant Python 0.1.0

69 metode dan model Python dibuat dari kontrak OpenAPI 1.6. Sembilan tes unit memeriksa konfigurasi origin, redirection, metadata, retry aman, kunci idempotensi, PKCE, OAuth state dan progres kursor. Build menghasilkan wheel serta distribusi sumber.

Fixture Python lulus pada Worker loopback dan melalui HTTPS menuju Cloudflare sandbox v0.9.0, Worker `407b195f-6b93-4115-9c48-63cb6c46fd02` serta SHA aplikasi `ac7bacecc5f326894c04c2d9f97cf5163409b486`. Alur fixture mencakup produk idempoten, kode PKCE satu kali, rotasi refresh, dua halaman transaksi, pembacaan stok/jurnal, penolakan hak tulis dan cabut koneksi. Persetujuan fixture memakai REST merchant. Consent browser diuji pada suite OpenAPI. Wheel belum dipublikasikan.

## Pembayaran pemasok 0.9.0

Suite mencatat pembayaran bank parsial, dua upaya pelunasan serentak, referensi aktif ganda, pembalik dan pencatatan koreksi. Pengujian membandingkan saldo utang, jurnal akun bank/utang, audit dan isolasi cabang. Chrome menjalankan pembayaran parsial dan pembalik dari daftar penerimaan. OpenAPI 1.6 berisi 69 operasi. Suite P0 lokal lulus ke-20 pemeriksaan dan dry run binding sandbox.

Sandbox menjalankan v0.9.0, SHA `ac7bacecc5f326894c04c2d9f97cf5163409b486`, Worker `407b195f-6b93-4115-9c48-63cb6c46fd02` dan D1 `0011_supplier_payments.sql`. Keempat kelompok legacy, pembayaran pemasok, Chrome 390 px, dan OpenAPI serta SDK lulus. Pembayaran uji Rp6.000 dari Rp15.000 menyisakan Rp9.000. Dua upaya bayar Rp9.000 serentak menghasilkan satu penerimaan. Jurnal pembalik membuka kembali Rp9.000 dengan riwayat dan audit lengkap. [PR #7](https://github.com/slaks37/newsystem-pos/pull/7)

## Biaya operasional 0.8.0

Suite API menyiapkan penjualan, biaya bank dan biaya terutang. Pengujian mencocokkan saldo akun, laba setelah biaya, laporan WIB, pencatatan ulang dan jurnal pembalik yang dikirim serentak. Kasir tidak punya akses dan ID milik tenant lain tidak ditemukan. Flow Chrome memeriksa biaya terutang, ringkasan periode dan koreksi beralasan. Kontrak OpenAPI 1.5 berisi 65 operasi. Seluruh 18 pemeriksaan lokal lulus.

Sandbox menjalankan v0.8.0, Worker `dcbe562e-fd3d-45d3-b500-f164f340b331`, build `513b78bd5ad780c4b340120fedd516585a0346a5` dan D1 `0010_operating_expenses.sql`. Purchases, biaya operasional, laporan, Chrome 390 px, OpenAPI dan kedua SDK lulus. Validasi legacy MFA dan data awal memperoleh versi Worker sebelumnya selama propagasi, lalu lulus pada pengulangan dengan SHA 0.8.0 yang tepat. Fixture biaya pembayaran bank Rp3.000 dan utang Rp2.500 menghasilkan biaya Rp5.500 sebelum pembalik. Setelah pembalik, biaya menjadi Rp2.500 dan perubahan akun bank kembali Rp0. [PR #6](https://github.com/slaks37/newsystem-pos/pull/6)

## Pembelian dan penerimaan 0.7.0

Suite penerimaan mencakup akses cabang, pemasok dan produk aktif, hak persetujuan, pengulangan penerimaan, biaya rata-rata, satu jurnal utang usaha dan audit. Chrome menjalankan kuantitas desimal dan referensi penerimaan. Kontrak OpenAPI 1.4 mencakup 60 operasi. Suite P0 lokal lulus seluruh 16 kelompok pemeriksaan, termasuk migrasi data lama dan pemulihan D1. Dry run menggunakan binding D1 sandbox.

Cloudflare integration sandbox menjalankan v0.7.0, Worker `24323ecd-c24b-48fb-b16a-589c9cb4922b`, SHA `7b7632fb9723a69293afc1c24c3f88a5c5d24ef1` dan skema `0009_purchases.sql`. Legacy MFA dan snapshot lama, API/D1, Chrome 390 px dan kontrak kedua SDK lulus. Dua penerimaan serentak menambah 5.000 milli-unit tepat satu kali, memperbarui biaya unit menjadi Rp2.000 dan menghasilkan satu jurnal dengan debit persediaan dan kredit utang masing-masing Rp15.000. [PR #5](https://github.com/slaks37/newsystem-pos/pull/5), [CI kandidat](https://github.com/slaks37/newsystem-pos/actions/runs/48330791087)

## Master pemasok 0.6.0

Tes API memverifikasi kode unik pada cabang, pencarian, isolasi tenant, hak akses, revisi optimistis, pengulangan idempoten, arsip, pemulihan dan log audit empat tindakan. Kontrak OpenAPI 1.3 berisi 54 operasi. Rust dan TypeScript membaca pemasok yang sama dari Worker. Kontak sintetis hanya tersedia pada merchant yang berwenang.

Sandbox menjalankan Worker `7d9daba4-3f30-4241-a3a4-83342ecc8ce1`, build `50eaaf28966377a7e3f5f4990f6a14df101b6ba0`, migrasi `0008_suppliers.sql`. Legacy MFA dan data, API, Chrome viewport seluler dan kedua SDK lulus. [PR #4](https://github.com/slaks37/newsystem-pos/pull/4), [GitHub Actions](https://github.com/slaks37/newsystem-pos/actions/runs/48327741304)

## Stok opname 0.5.0

Suite stok opname menguji saldo pembuka dua produk, simpan parsial dan revisi, pemisahan tenant, hak akses, stok yang berubah setelah snapshot, pembatalan dan pengulangan posting serentak. Posting mengubah dua produk hanya sekali, menghasilkan satu event sinkronisasi dan Rp28.500 pada sisi debit serta kredit. Chrome viewport seluler menguji jumlah desimal, simpan parsial, posting, dan saldo baru di layar kasir.

OpenAPI 1.2 mendefinisikan 50 operasi. SDK Rust dan TypeScript membaca laporan yang sama. Verifikasi lokal mencakup migrasi 0007 pada fixture lama serta suite POS, pembayaran tunai, shift, OAuth, webhook dan pemulihan D1.

Sandbox menjalankan Worker `3e21ed12-58bb-4fa9-8f73-0ac5926a59fd` dari SHA `d7207d2c0bb10042f0e2cca0841979d344222981`, aplikasi `0.5.0`, setelah migrasi `0007_stocktake.sql`. Tes stok opname dan Chrome seluler lulus di Cloudflare. Snapshot transaksi, pembayaran, jurnal, persediaan dan event legacy tetap cocok sesudah migrasi.

## Shift kasir 0.4.0

D1 lokal menerapkan 0006 pada skema baru dan fixture lama. Uji shift memverifikasi retry buka, setoran dan tutup, penarikan melebihi saldo, persetujuan antarpengguna, penutupan bersamaan dengan penjualan, refund pada shift kasir yang mengembalikan kas, dan registrasi transaksi offline lama. Perhitungan kas yang dibekukan saat penutupan tetap stabil ketika penjualan offline yang sudah tersimpan masuk belakangan. Setor dan tarik memindahkan uang antara laci dan kas cadangan dengan jumlah yang sama. Jurnal usaha, saldo persediaan dan log audit direkonsiliasi.

Chrome menjalankan alur setoran dan penarikan serta checkout offline setelah reload IndexedDB. Setelah sinkronisasi, kasir menutup shift dengan selisih dan pengguna berbeda menyetujuinya pada viewport seluler. Kontrak OpenAPI bertambah dari 38 menjadi 44 operasi. Fixture Rust dan TypeScript membaca laporan shift dari Worker.

Sandbox menjalankan Worker `c25de04f-a62b-4cbb-a6f8-70b6c7c1a1ae` dari SHA `977258e5ce18d10461294d7c157054668232138c` dengan 0006. Keempat kelompok uji hosted lulus pada 9 Desember 2026 WIB. Migrasi mempertahankan saldo, pembayaran, jurnal, persediaan dan event fixture lama. Akun platform lama dan akun kasir tetap berfungsi, serta dua log bertanda tangan sebelum rotasi tetap terverifikasi.

## Penerimaan Cloudflare 0.3.0 pada 9 Desember 2026 WIB

| Target | SHA build historis | Worker version | Skema |
| --- | --- | --- | --- |
| Staging | `98bd04d22cf44be474bed16843a2f84fe28b309d` | `b29b028b-ec70-4ca7-91b6-8728c688fdb0` | `0005_webhook_outbox.sql` |
| Sandbox integrasi | `98bd04d22cf44be474bed16843a2f84fe28b309d` | `b788fab7-5b11-40d3-ae42-b10bb121ac7a` | `0005_webhook_outbox.sql` |

Staging pada head fondasi `c8d4da15daf84c0f8a56203ac8e9a783612edf54` menjalankan Worker `36520c21-48c5-4a86-9a2d-fbaafe656a24` dengan migrasi 0005. Enam kelompok penerimaan lulus pada SHA tersebut. Rollback Worker staging ke build `01be07c` lulus 12 skenario POS dengan skema 0005. Kandidat terbaru kemudian dipasang kembali. Kedua job CI fondasi lulus. [PR #1](https://github.com/slaks37/newsystem-pos/pull/1), [GitHub Actions](https://github.com/slaks37/newsystem-pos/actions/runs/48206613507)

Staging lulus 12 skenario multi-device dan 7 skenario Chrome, pengecekan stok terakhir dan deduplikasi konkuren, serta 8 skenario hosted untuk autentikasi, MFA, recovery, Academy, Studio, audit dan SSR. Staging memvalidasi 38 operasi OpenAPI, consent OAuth pada Chrome, pertukaran kode tunggal, PKCE, refresh dan revoke, serta SDK Rust dan TypeScript. Browser Chrome mendemonstrasikan antrian offline, reload, penundaan saat batas layanan, dan sinkronisasi ke perangkat kedua. Penolakan tanpa kredensial berlaku juga untuk static assets. Halaman QA menggunakan noindex dan robots tertutup.

Webhook dari staging dikirim melalui HTTPS ke receiver terisolasi di sandbox. Challenge dan tanda tangan diverifikasi. Respons 503 menghasilkan percobaan ulang terjadwal pada D1. Percobaan sebelum jatuh tempo tidak dikirim. Fixture memajukan waktu jatuh tempo untuk memverifikasi retry dengan ID yang sama dan status delivered. Pemicu uji memanggil handler pengiriman yang sama dengan scheduler.

Ekspor D1 dari sandbox pra-migrasi dipulihkan ke `newsystem-pos-qa-restore-db`. Kedua D1 menjalankan 0003–0005 dan mengembalikan snapshot identik. Fixture berisi penjualan Rp6.000, satu item, pembayaran Rp6.000, debit dan kredit Rp8.000, saldo/ledger 3.000 milli-unit, dan event urutan 1. Sesi platform lama dicabut. Akun platform lama enroll dengan autentikator yang valid. Owner dan kasir merchant lama masuk ke sandbox dan membaca katalog dan event yang dipertahankan.

Lokal lulus 33 tes Rust termasuk pemeriksaan native dan WASM, tujuh kelompok pada `npm run test:p0`, contract checker, lint dan dry run QA. Uji Chrome membuktikan Service Worker v3 ke v4 mempertahankan transaksi IndexedDB yang menunggu sinkronisasi. Audit npm kosong. RustSec melaporkan dua advisori pemeliharaan pada `chrono` dan `paste` dengan nol advisori kerentanan yang terdeteksi.

Tanggal 9 Desember 2026. Baseline default branch `c853c4b36ab877fe24d56dd6af62ab78921f85a0` diuji sebelum perubahan source. Rust 32 tes unit, POS API multi-perangkat 12/12, ekosistem 10/10, serta Chrome desktop 7/7 lulus di Worker lokal. Revisi P0 memakai salinan D1 sementara dan data uji.

## Catatan audit awal sebelum staging

1. **Fitur**. Pengamanan pemilik/staf platform, akses Akademi, Studio, penjelajah transaksi, persediaan serentak dan antrean offline. Gateway integrasi cabang, SDK Rust/TypeScript, empat event webhook, portal pengembang serta halaman kasir dan offline.
2. **File**. Worker Rust di [apps/cloud-api](../apps/cloud-api/src), penyimpanan browser di [storage-indexeddb](../crates/storage-indexeddb/src/lib.rs) dan [aplikasi WASM](../apps/web/src/app.rs), SSR di [website-ssr](../crates/website-ssr/src/lib.rs), [kontrak API](../contracts/openapi.yaml), [SDK](../sdk), [tes](../tests) dan dokumen repo. Daftar persis tersedia di diff Git.
3. **Pengamanan**. Bootstrap operator satu kali, MFA TOTP dan pemulihan, step-up, pencabutan sesi saat identitas berubah, pengamanan rendering dan cache, entitlement Akademi, audit detail transaksi yang gagal tertutup, serta HMAC baris audit baru.
4. **Migrasi**. [0003](../infrastructure/migrations/0003_security_foundation.sql) mengamankan platform, entitlement, audit dan konsistensi POS. [0004](../infrastructure/migrations/0004_integration_gateway.sql) menambah aplikasi dan koneksi integrasi. [0005](../infrastructure/migrations/0005_webhook_outbox.sql) menambah langganan dan pengiriman webhook. Migrasi tidak diterapkan pada D1 produksi.
5. **API**. OpenAPI 3.1 mendefinisikan 38 operasi REST merchant, integrasi dan publik. Perubahan antara lain lookup detail transaksi dan stok, kursor penjualan, persetujuan browser, pertukaran PKCE serta pengelolaan webhook. Rute admin tetap privat.
6. **SDK**. Rust native dan TypeScript menguji operasi pada fixture API yang sama. Kontrak menghasilkan tipe TypeScript dan wrapper Rust memakai DTO workspace. Paket belum dipublikasikan.
7. **Pengujian**. Hasil lokal dirinci di bawah. Jalankan `npm run build && npm run test:p0` untuk mengulang pengujian penerimaan.
8. **Hosted**. HTTPS beranda, health, fitur, status, metadata sitemap/robots/RSS, Developers, Akademi, Studio, Admin, serta 404 diuji dengan permintaan baca pada deployment sebelumnya. Health melaporkan v0.2.0 dan `d1_connected: true`. Permintaan ini mengukur versi publik lama. Hasil staging untuk fondasi tercatat pada bagian penerimaan Cloudflare.
9. **Infrastruktur**. Wrangler 4.171.1 dry run memproses 7 aset, Worker 1955,47 KiB mentah / 580,82 KiB gzip. WASM web 1.088.384 byte. Tidak ada aktivasi layanan berbayar. Trigger QA kemudian dikonfigurasi untuk staging. Belum ada pengukuran amplifikasi penulisan D1 di hosted atau kapasitas 1.000 pengguna aktif selama 12 jam.
10. **Keterbatasan**. [Status produk dan dependensi](KNOWN_LIMITATIONS.md) mencakup QRIS, stok/keuangan lanjutan, desain website dan P1/P2. Audit eksternal, retensi, provider nyata, perangkat fisik dan interoperabilitas MCP pihak ketiga masih terbuka.
11. **Tahap rilis berikutnya**. Ukur trafik representatif di QA dan selesaikan persetujuan serta backup sebelum produksi. [Remediasi keamanan](SECURITY_REMEDIATION.md), [roadmap](UPDATED_ROADMAP.md)

## LOCAL PASS

| Pemeriksaan | Bukti |
| --- | --- |
| Kompilasi | Build release Leptos WASM dan Rust Worker, TypeScript strict serta tipe OpenAPI sinkron. |
| Rust | 32 uji unit portable. Uji Rust SDK dengan API sungguhan dipanggil melalui suite kontrak. |
| Migrasi | Semua lima migrasi lulus di D1 kosong. Fixture upgrade mempertahankan usaha dan audit lama, mencabut sesi lama, menutup bootstrap serta mencegah perubahan dan penghapusan audit. |
| POS API | 12/12. Dua perangkat, kontrol peran, retur, ledger stok, jurnal seimbang, event outbox dan isolasi usaha. |
| Ekosistem | 10/10. Bootstrap hanya satu berhasil saat diminta serentak, MFA dan recovery, step-up, role-change, forged/revoked/expired lesson access, header privat, browser Studio CSP dan judul literal, transaksi/detail/grant, audit wajib dan HMAC terverifikasi. Uji MCP tetap internal. |
| Chrome | 7/7. Penjualan offline bertahan saat reload, antrean bertahan ketika respons 429 disimulasikan, lalu diterima cloud tepat sekali dan muncul di perangkat kedua saat layanan pulih. |
| Konkurensi | Dua kasir berebut stok terakhir di dua kebijakan stok online, replay serentak, urutan dan struk unik, offline negatif masuk rekonsiliasi, ledger seimbang. |
| REST dan SDK | 38 ID operasi unik dan respons terpilih sesuai kontrak. Consent browser, single-use PKCE, callback, refresh, revoke, pembatasan scope dan akses lintas merchant diperiksa di Worker lokal. |
| Webhook | Server HTTP loopback memverifikasi tanda tangan, filtering, ID stabil, rotasi, retry dan pengiriman ulang. Target di luar daftar dan respons redirect ditolak. |
| Pemulihan | Salinan SQLite D1 lokal mempertahankan data lama. Penjualan baru lolos commit dan dapat ditarik dari outbox ketika binding broadcast ditiadakan di Worker uji. |

## HOSTED PASS

Pemeriksaan baca deployment lama di [pos.newsystem.space](https://pos.newsystem.space) berhasil. Bukti hosted sebelumnya dicatat di [EXTENDED_TEST_EVIDENCE](EXTENDED_TEST_EVIDENCE.md). Hasil tersebut tidak mencakup rilis P0.

## Catatan Phase 1 historis


Recorded: **2026-12-09** · Environments:
- **Local**: macOS ARM64 (`rustc 1.98.1`, `wasm-bindgen 0.2.130`, `worker-build 0.9.0`, `wrangler 4.171.1`, `workerd 1.20261203.1`, Google Chrome headless via `playwright-core`).
- **Hosted Cloudflare Free (`$0/month`)**: Account `3944342a0882bdb5e02808d587dafa56` · Custom Domain **`https://pos.newsystem.space`** (Cloudflare Zone `newsystem.space`, `workers_dev: false`, Worker produksi, Version `bb771a97-7b83-4559-95a2-9f3b6f7534a8`, `APP_ENV="production"`, `AUTH_TOKEN_SECRET` secret bound) · Remote D1 APAC `DB` (`91708990-3dec-43bd-85f4-b841c7d27211`) · SQLite Durable Object `OutletCoordinator`.

> **Honesty Classification**: All Phase 1 multi-device API, D1 atomic batch, SQLite Durable Objects WebSocket Hibernation, idempotency, RBAC, double-entry reconciliation, cross-tenant isolation, and dual-device Google Chrome E2E offline-reload suites have executed and passed directly against **`https://pos.newsystem.space`** under the **New System POS** brand, earning **HOSTED PASS**.

## 1. Automated Verification Summary

| Feature | Test Suite | Environment | Result | Evidence |
|---|---|---|---|---|
| Fixed-point IDR money, BPS tax rounding, milli-unit quantities, RBAC, UUIDv7, WIB formatting | `cargo test -p newsystem-pos-shared-types` | Native Rust | **LOCAL PASS** | 4/4 passed (`0.00s`) |
| Deterministic POS pricing, HPP/COGS snapshot, RBAC discount/price override rejection | `cargo test -p newsystem-pos-domain` | Native Rust | **LOCAL PASS** | 2/2 passed (`0.00s`) |
| Double-entry balanced journal invariants & refund reversal zero-net proof | `cargo test -p newsystem-pos-finance` | Native Rust | **LOCAL PASS** | 3/3 passed (`0.00s`) |
| Append-only inventory sign invariants, offline negative-stock policy, reconciliation check | `cargo test -p newsystem-pos-inventory` | Native Rust | **LOCAL PASS** | 3/3 passed (`0.00s`) |
| Outbox state machine, sequence gap detector, deduplication, retry backoff | `cargo test -p newsystem-pos-sync-engine` | Native Rust | **LOCAL PASS** | 3/3 passed (`0.00s`) |
| PBKDF2-HMAC-SHA256, constant-time HMAC-SHA256 session tokens, expiry/tamper, tenant guards | `cargo test -p newsystem-pos-security` | Native Rust | **LOCAL PASS** | 3/3 passed (`0.28s`) |
| D1 schema migrations (`0001` + `0002`) | `wrangler d1 migrations apply DB --remote` | **Cloudflare Free D1 (APAC)** | **HOSTED PASS** | `0001` (39 cmds in `2.96ms`) + `0002` (31 cmds in `4.40ms`); 39 tables created |
| Live Worker + Static Assets + Secret deployment | `wrangler deploy` + `wrangler secret put AUTH_TOKEN_SECRET` | **Cloudflare Free Edge** | **HOSTED PASS** | 6 static assets uploaded (`2.87s`); Worker `1,576.07 KiB` (`488.19 KiB` gzip); Worker startup **`8 ms`**; `AUTH_TOKEN_SECRET` uploaded; `/api/v1/health` HTTP `200` (`d1_connected: true`) |
| Multi-device API, D1 atomic batch, DO WebSocket Hibernation, idempotency, RBAC, refunds, reconciliation, cross-tenant isolation | `NEWSYSTEM_POS_BASE_URL=https://pos.newsystem.space node tests/integration/phase1_multidevice.mjs` | **Cloudflare Free Custom Domain (`pos.newsystem.space`) + D1 APAC + SQLite DO** | **HOSTED PASS** | **12/12 passed**: DO WS Hibernation peers=2 + `ping/pong` (`1243ms`), online cash sale `NSP-000001` + live Device B WS update (`114ms`), duplicate replay `deduplicated=true` (`163ms`), offline sale `NSP-000002` + cursor pull (`254ms`), refund reversal (`230ms`), trial balance `Debit=Credit=Rp306.840` + `0` stock discrepancies (`153ms`), cross-tenant WS hijack `403` + forged token `401` (`795ms`) |
| Full Dual-Device Chrome E2E (Leptos WASM + IndexedDB + HTTPS SW offline reload + auto-sync + live UI update) | `NEWSYSTEM_POS_BASE_URL=https://pos.newsystem.space node tests/e2e/phase1_browser_e2e.mjs` | **Real Headless Chrome (2 contexts) -> `https://pos.newsystem.space`** | **HOSTED PASS** | **7/7 passed**: Snapshot-before-subscribe WS `onopen` catch-up verified; Device A online sale `NSP-000001` -> Device B live UI `Stok: 8` via real DO WSS; Device A offline sale -> browser reload while offline -> persisted in IndexedDB via HTTPS SW (`v3`) -> reconnect auto-sync -> Device B live UI `Stok: 7`; Owner Report verified `Rp75.000` revenue, `Rp30.000` COGS, `Rp45.000` gross profit, `SEIMBANG`, `TERREKONSILIASI`, `0` page errors |
| Post-Test Production DB Hygiene | `wrangler d1 execute DB --remote` | **Cloudflare Free D1 (APAC)** | **HOSTED PASS** | All synthetic `.test` fixtures purged in FK-safe order (`38` statements in `2.21ms`); `d1_migrations` preserved (`No migrations to apply!`); `/sitemap.xml` clean (`23` canonical URLs) |
