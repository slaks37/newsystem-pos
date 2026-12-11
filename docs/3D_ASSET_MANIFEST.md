# Manifest aset 3D Growth

Semua bangunan, orang, kendaraan, peralatan, jalan, lencana dan poster dibuat untuk repositori ini. Sumber geometri dan bahan ada di `apps/web/cinematic/models.js`, komposisi dan kamera di `apps/web/cinematic/world.js`. Lisensi pustaka Three.js adalah MIT dan ikut dalam build. Poster dan tekstur berasal dari model yang sama, tanpa unduhan eksternal ketika situs dibuka.

| Koleksi | Elemen dan pemakaian |
| --- | --- |
| Kopi Mula | Toko, pintu, kasir, persediaan, area duduk, staf, pelanggan, perluasan dan cabang. Beranda dan solusi F&B. |
| Toko Rapi | Etalase toko, rak produk, kasir, alat pindai dan kotak stok. Simulator, retail dan minimarket. |
| Putar | Mesin, bin, rak, pakaian dan meja terima. Simulator dan solusi laundry. |
| Bilas | Area cuci, kendaraan, alat, dan area tunggu. Simulator dan solusi carwash. |
| Rapi Rambut | Kursi, cermin, rak, alat dan area tunggu. Simulator dan solusi salon. |
| Kawasan | Jalan, pelat penanda, Academy, pusat kemitraan, dan toko penutup. Beranda, Growth, Academy, dan kemitraan. |
| Lencana | Logam dan enamel hijau dengan tanda tiap pencapaian. Beranda, pratinjau editor dan galeri Pencapaian. |

Tekstur papan nama dibuat dari canvas 576 × 168, dibagikan per isi, dengan bahan dan geometri yang digunakan ulang. Geometri statis digabung per bahan. Bangunan jauh simulator memakai bentuk sederhana untuk 7–20 outlet. Tidak ada file GLB yang perlu diunduh karena adegan berasal dari geometri prosedural. Viewport kecil mendapat poster 600 × 630. Poster lebar berukuran 1080 × 810. Lencana persegi berukuran 360 × 360.

## Ukuran berkas dan kompleksitas adegan

Angka segitiga berasal dari laporan perender pada bingkai poster yang tercantum, termasuk objek yang ikut terlihat. Sumber semua baris adalah render asli Chrome dari proyek. Reproduksi menjalankan `node scripts/render-cinematic-posters.mjs` dengan Chrome dan `cwebp`.

| WebP di `apps/web/static/site/journey` | Bita | Segitiga |
| --- | ---: | ---: |
| `beginning-wide.webp` | 45.190 | 69.358 |
| `starter-wide.webp` | 40.160 | 43.210 |
| `builder-wide.webp` | 36.080 | 50.242 |
| `grower-wide.webp` | 27.672 | 48.910 |
| `scaler-wide.webp` | 46.692 | 83.618 |
| `expander-wide.webp` | 63.544 | 274.938 |
| `academy-wide.webp` | 61.016 | 246.382 |
| `investment-wide.webp` | 37.216 | 183.978 |
| `purpose-wide.webp` | 78.350 | 300.730 |
| `future-wide.webp` | 83.026 | 482.402 |
| `food_beverage-wide.webp` | 42.710 | 63.062 |
| `retail-wide.webp` | 35.690 | 39.134 |
| `laundry-wide.webp` | 35.582 | 42.878 |
| `carwash-wide.webp` | 38.132 | 40.378 |
| `salon-wide.webp` | 37.034 | 45.702 |
| `beginning-portrait.webp` | 29.910 | 69.358 |
| `starter-portrait.webp` | 23.932 | 43.210 |
| `builder-portrait.webp` | 24.456 | 50.242 |
| `grower-portrait.webp` | 18.348 | 48.806 |
| `scaler-portrait.webp` | 30.334 | 83.450 |
| `expander-portrait.webp` | 35.530 | 274.324 |
| `academy-portrait.webp` | 33.792 | 227.314 |
| `investment-portrait.webp` | 22.296 | 165.054 |
| `purpose-portrait.webp` | 41.770 | 300.466 |
| `future-portrait.webp` | 47.198 | 465.590 |
| `food_beverage-portrait.webp` | 28.422 | 63.062 |
| `retail-portrait.webp` | 23.400 | 39.134 |
| `laundry-portrait.webp` | 23.154 | 42.878 |
| `carwash-portrait.webp` | 24.288 | 40.378 |
| `salon-portrait.webp` | 23.664 | 45.702 |
| `badge-first-sale-square.webp` | 6.992 | 1.254 |
| `badge-thirty-days-square.webp` | 7.156 | 1.254 |
| `badge-profit-master-square.webp` | 6.922 | 1.254 |
| `badge-customer-champion-square.webp` | 7.196 | 1.254 |
| `badge-team-builder-square.webp` | 6.778 | 1.254 |
| `badge-hundred-million-square.webp` | 6.942 | 1.254 |
| `badge-second-store-square.webp` | 7.186 | 1.254 |
| `badge-multi-outlet-square.webp` | 7.100 | 1.254 |
| `badge-expansion-ready-square.webp` | 7.332 | 1.254 |
| `badge-investment-ready-square.webp` | 6.842 | 1.254 |
