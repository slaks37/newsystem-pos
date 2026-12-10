# Roadmap implementasi master prompt

Versi gratis New System POS dirancang untuk Cloudflare Free dan memprioritaskan kasir tunai, stok, pemasok, penerimaan barang, dan pembukuan. Kandidat lokal berangkat dari PR #6, yang sudah mencakup pencatatan biaya dan laporan per periode. [PR #6](https://github.com/slaks37/newsystem-pos/pull/6) · [Model kapasitas](FREE_TIER_LIMITS.md)

Langganan, tagihan, paket infrastruktur berbayar, QRIS dinamis, pembayaran parsial, uang muka, dan pelunasan utang/piutang ditunda. Implementasi pelunasan pemasok serta pembayaran gabungan tunai dan transfer disimpan sebagai draf. [PR #7](https://github.com/slaks37/newsystem-pos/pull/7) · [PR #10](https://github.com/slaks37/newsystem-pos/pull/10)

| Prioritas | Cakupan dan status |
| --- | --- |
| P0 fondasi | CI PR, hardening keamanan dan integrasi, staging, sandbox, migrasi/restore QA dan tes hosted sudah dikerjakan. Review, persetujuan produksi, retensi eksternal dan verifikasi pada head terkini ada di [pelacak](MASTER_IMPLEMENTATION_TRACKER.md). |
| P0 operasional | Shift kasir dan stok opname lulus sandbox. Master pemasok lulus sandbox. PO, persetujuan, penerimaan penuh, jurnal utang dan biaya rata-rata lulus sandbox 0.7.0. Pencatatan biaya, pembalik dan ringkasan periode lulus sandbox 0.8.0. Pekerjaan berikutnya mencakup varian, BOM, penerimaan parsial, retur pembelian, transfer stok, dan arus kas terklasifikasi. |
| P1 | Selesaikan alur lima sektor, Python/PHP dan SDK Studio, Developer Portal, MCP independen, editorial/marketing automation, administrasi dan SEO Center. |
| P2 | Aplikasi native, hardware, Local Hub, AI dan market intelligence, kemampuan integrasi lanjutan, uji kapasitas dan batas Cloudflare Free. |

SDK Python, keranjang tersimpan, dan perbaikan konkurensi tersedia di rangkaian PR sebelumnya. Bawa perubahan yang berdiri sendiri ke jalur gratis saat fitur tersebut dikerjakan. [PR #8](https://github.com/slaks37/newsystem-pos/pull/8) · [PR #9](https://github.com/slaks37/newsystem-pos/pull/9) · [PR #11](https://github.com/slaks37/newsystem-pos/pull/11)

Rilis produksi mengikuti [prosedur Cloudflare](CLOUDFLARE_DEPLOYMENT.md), termasuk verifikasi SHA, backup, kompatibilitas data dan antrean offline, kriteria rollback, persetujuan serta pengukuran penggunaan yang representatif.
