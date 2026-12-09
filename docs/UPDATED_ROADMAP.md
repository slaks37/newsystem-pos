# Roadmap implementasi master prompt

| Prioritas | Cakupan dan status |
| --- | --- |
| P0 fondasi | CI PR, hardening keamanan dan integrasi, staging, sandbox, migrasi/restore QA dan tes hosted sudah dikerjakan. Review, persetujuan produksi, retensi eksternal dan verifikasi pada head terkini ada di [pelacak](MASTER_IMPLEMENTATION_TRACKER.md). |
| P0 operasional | Shift kasir dan stok opname lulus sandbox. Master pemasok lulus sandbox. PO, persetujuan, penerimaan penuh, jurnal utang dan biaya rata-rata lulus sandbox 0.7.0. Beban bank/utang, pembalik dan ringkasan periode lulus sandbox 0.8.0. Pencatatan transfer parsial/penuh dan pembalik per penerimaan lulus sandbox 0.9.0. Keranjang tertahan, checkout dan audit lulus sandbox 0.10.0. Pembayaran gabungan tunai dan transfer bank lulus sandbox 0.11.0. Kandidat 0.11.1 memperbaiki retry saat tiga kasir bertransaksi serentak. Pekerjaan berikutnya mencakup pembayaran sebagian/deposit pelanggan, piutang, pelunasan biaya terutang, arus kas terklasifikasi, varian, BOM, penerimaan parsial, retur pembelian dan transfer. Penerimaan provider pembayaran menunggu merchant sandbox resmi. |
| P1 | SDK Python lulus uji Worker lokal dan sandbox. Selesaikan SDK PHP dan Studio, alur lima sektor, Developer Portal, MCP eksternal, editorial/marketing automation, administrasi dan SEO Center. |
| P2 | Aplikasi native, hardware, Local Hub, AI dan market intelligence, kemampuan integrasi lanjutan, uji kapasitas dan batas Cloudflare Free. |

Rilis produksi mengikuti [prosedur Cloudflare](CLOUDFLARE_DEPLOYMENT.md), termasuk verifikasi SHA, backup, kompatibilitas data dan antrean offline, kriteria rollback, persetujuan serta pengukuran penggunaan yang representatif.
