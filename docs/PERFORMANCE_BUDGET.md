# Anggaran performa beranda Growth

## Hasil laboratorium

Chrome headless, viewport 390 × 844, DPR 2, cache browser dingin, RTT simulasi 110 ms, 1,6 Mbps unduh dan 0,75 Mbps unggah. CPU browser diperlambat 4×. Chrome menggunakan SwiftShader untuk pengujian WebGL. Tiga ulangan dilakukan terhadap Worker lokal.

| Metrik | Target | Hasil lab |
| --- | --- | --- |
| Largest Contentful Paint | ≤ 2.500 ms | 596–816 ms |
| Cumulative Layout Shift | ≤ 0,1 | 0,001 |
| Respons interaksi | ≤ 200 ms untuk INP | Event Timing 96–128 ms untuk interaksi terlama per ulangan. INP lapangan belum tersedia. |
| Aset 3D awal | < 2 MB terkompresi | Modul dunia sekitar 149 kB gzip. Browser melaporkan sekitar 234 kB transfer untuk aset perjalanan awal, termasuk poster yang dimuat. |
| Biaya kompilasi awal | Konten tersedia selama penyiapan 3D | Task terlama 779–829 ms pada profil software renderer. Poster dan navigasi HTML tersedia lebih dulu. |

Perbaikan menunda pembaruan WebGL sejenak ketika tautan bab ditekan, sehingga browser memproses navigasi dan menampilkan teks terlebih dahulu. Hasil awal Event Timing mencapai 472 ms pada profil yang sama. Hasil lab mengukur perangkat dan kondisi simulasi ini. Perangkat Android fisik, trafik representatif, cache CDN lintas wilayah, dan INP lapangan memerlukan pengukuran setelah rilis yang disetujui.

## Pemuatan

SSR memberikan judul, poster prioritas tinggi, isi dan tautan tanpa menunggu WASM POS. Modul 3D dimuat setelah poster awal selesai diproses dan saat bagian cerita terjangkau viewport. Adegan berat dibuat ketika diperlukan. Adegan bersama melayani setiap bab. Geometri cabang yang sejenis dipakai ulang dan objek statis digabung per material. Tekstur papan nama digunakan ulang, dan poster disajikan sebagai WebP responsif.

Perender berjalan saat posisi berubah, ukuran viewport berubah atau pengaturan simulator diperbarui. Rasio render dibatasi dan diturunkan bila dibutuhkan. Mode ringan mengutamakan poster saat koneksi meminta penghematan, perangkat membatasi kemampuan, konteks WebGL hilang, atau pengunjung meminta sedikit animasi. Memori perender dilepas saat meninggalkan halaman atau menutup pratinjau editor.

Jalankan `node scripts/capture-cinematic-evidence.mjs` di checkout yang sudah dibangun, dengan Worker lokal di port 8821 atau `NEWSYSTEM_POS_BASE_URL` mengarah ke QA privat. Skrip menyimpan data Event Timing, CLS, LCP, jumlah transfer per sumber, ukuran gzip dan rekaman scroll. Lihat juga [Manifest aset](3D_ASSET_MANIFEST.md) dan [batas Cloudflare Workers](https://developers.cloudflare.com/workers/platform/limits/).
