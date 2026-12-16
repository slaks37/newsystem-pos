# Roadmap implementasi master prompt

Versi gratis New System POS dirancang untuk Cloudflare Free dan memprioritaskan kasir tunai, stok, pemasok, penerimaan barang, dan pembukuan. Kandidat lokal berangkat dari PR #6, yang sudah mencakup pencatatan biaya dan laporan per periode. [PR #6](https://github.com/slaks37/newsystem-pos/pull/6) · [Model kapasitas](FREE_TIER_LIMITS.md)

Langganan, tagihan, paket infrastruktur berbayar, QRIS dinamis, pembayaran parsial, uang muka, dan pelunasan utang/piutang ditunda. Implementasi pelunasan pemasok serta pembayaran gabungan tunai dan transfer disimpan sebagai draf. [PR #7](https://github.com/slaks37/newsystem-pos/pull/7) · [PR #10](https://github.com/slaks37/newsystem-pos/pull/10)

| Prioritas | Cakupan dan status |
| --- | --- |
| P0 fondasi | CI PR, hardening keamanan dan integrasi, staging, sandbox, migrasi/restore QA dan tes hosted sudah dikerjakan. Review, persetujuan produksi, retensi eksternal dan verifikasi pada head terkini ada di [pelacak](MASTER_IMPLEMENTATION_TRACKER.md). |
| P0 operasional | Shift kasir dan stok opname lulus sandbox. Master pemasok lulus sandbox. PO, persetujuan, penerimaan penuh, jurnal utang dan biaya rata-rata lulus sandbox 0.7.0. Beban bank/utang, pembalik dan ringkasan periode lulus sandbox 0.8.0. Pencatatan transfer parsial/penuh dan pembalik per penerimaan lulus sandbox 0.9.0. Keranjang tertahan, checkout dan audit lulus sandbox 0.10.0. Pembayaran gabungan tunai dan transfer bank lulus sandbox 0.11.0. Retry 0.11.1 lulus probe sandbox tiga kasir dan 36 penjualan. Pekerjaan berikutnya mencakup pembayaran sebagian/deposit pelanggan, piutang, pelunasan biaya terutang, arus kas terklasifikasi, varian, BOM, penerimaan parsial, retur pembelian dan transfer. Penerimaan provider pembayaran menunggu merchant sandbox resmi. |
| P1 | SDK Python lulus uji Worker lokal dan sandbox. Selesaikan SDK PHP dan Studio, alur lima sektor, Developer Portal, MCP eksternal, editorial/marketing automation, administrasi dan SEO Center. |
| P2 | Aplikasi native, hardware, Local Hub, AI dan market intelligence, kemampuan integrasi lanjutan, uji kapasitas dan batas Cloudflare Free. |

SDK Python, keranjang tersimpan, dan perbaikan konkurensi tersedia di rangkaian PR sebelumnya. Bawa perubahan yang berdiri sendiri ke jalur gratis saat fitur tersebut dikerjakan. [PR #8](https://github.com/slaks37/newsystem-pos/pull/8) · [PR #9](https://github.com/slaks37/newsystem-pos/pull/9) · [PR #11](https://github.com/slaks37/newsystem-pos/pull/11)

Rilis produksi mengikuti [prosedur Cloudflare](CLOUDFLARE_DEPLOYMENT.md), termasuk verifikasi SHA, backup, kompatibilitas data dan antrean offline, kriteria rollback, persetujuan serta pengukuran penggunaan yang representatif.


## Checkpoint 10 Desember 2026 WIB

| Lingkungan | Build dan skema | Bukti |
| --- | --- | --- |
| Staging fondasi | 0.3.0, `c8d4da15daf84c0f8a56203ac8e9a783612edf54`, D1 0005 | MFA, offline, konkurensi, SSR, OAuth, webhook staging ke sandbox, restore dan rollback. |
| Integration sandbox | 0.11.1, `f3c46b945021a6fce3f3624ddf4207714fbe6afe`, D1 0013 | Shift, opname, pemasok, PO, biaya, utang, keranjang offline, split tunai/transfer, retry serentak, tiga SDK dan legacy. |
| Produksi | 0.2.0, `main` di `c853c4b36ab877fe24d56dd6af62ab78921f85a0` | Health dan referensi default branch dibaca. Persetujuan untuk merge, deploy dan migrasi produksi masih diperlukan. |

PR bertumpuk berurutan dari [fondasi #1](https://github.com/slaks37/newsystem-pos/pull/1), [shift #2](https://github.com/slaks37/newsystem-pos/pull/2), [opname #3](https://github.com/slaks37/newsystem-pos/pull/3), [pemasok #4](https://github.com/slaks37/newsystem-pos/pull/4), [pembelian #5](https://github.com/slaks37/newsystem-pos/pull/5), [biaya #6](https://github.com/slaks37/newsystem-pos/pull/6), [utang pemasok #7](https://github.com/slaks37/newsystem-pos/pull/7), [Python #8](https://github.com/slaks37/newsystem-pos/pull/8), [keranjang #9](https://github.com/slaks37/newsystem-pos/pull/9), [pembayaran gabungan #10](https://github.com/slaks37/newsystem-pos/pull/10) hingga [konkurensi #11](https://github.com/slaks37/newsystem-pos/pull/11). Status review dan CI mengikuti masing-masing PR.

Prioritas implementasi berikutnya adalah pembayaran sebagian dan uang muka pelanggan dengan saldo piutang serta jurnal yang dapat direkonsiliasi. QRIS dinamis memerlukan merchant sandbox PJP yang aktif, kredensial, kunci, serta bukti notifikasi dan settlement. Pengujian 1.000 pengguna perlu workload representatif, batas pemakaian dan pengukuran terjadwal 12 jam. [Pelacak master](MASTER_IMPLEMENTATION_TRACKER.md), [bukti pengujian](TEST_EVIDENCE.md), [penyiapan pembayaran](PAYMENT_INTEGRATION.md)
