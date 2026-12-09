# Roadmap implementasi master prompt

| Prioritas | Cakupan | Status |
| --- | --- | --- |
| P0 fondasi | Audit default branch, hardening platform/Academy/Studio, audit transaksi, persaingan stok, OpenAPI REST, gateway, SDK Rust/TypeScript, fondasi webhook dan empat halaman publik | Revisi ini. Bukti lokal ada di TEST_EVIDENCE. |
| P0 lanjutan | Pengujian hosted terisolasi, backup/restore, retensi dan ekspor audit eksternal, pengujian webhook hosted, sandbox integrasi, verifikasi QRIS, shift kasir, penyelesaian stok/keuangan dan desain website lanjutan | PARTIAL atau BLOCKED sesuai dependensi. Gunakan [keterbatasan](KNOWN_LIMITATIONS.md). |
| P1 | Industri, Studio/Academy modern, mesin workflow node, Python/PHP, MCP independen, loyalty, procurement, laporan multi-cabang, SEO Center, adapter provider | Belum lengkap. Pertahankan fungsi lokal yang sudah terbukti. |
| P2 | Ecommerce, marketplace, kios, hardware, Tauri, Local Hub, forecasting, OCR, market basket dan analisis lanjut | Belum lengkap. Mulai setelah kontrak operasional, akses mitra, perangkat dan pengujian tersedia. |

## Kriteria tahap rilis

Jalankan migrasi ke salinan D1 terisolasi, ujikan ulang jalur auth perangkat dan transaksi, pulihkan dari backup, ukur Worker dan D1 per operasi, lalu jalankan pengujian hosted terhadap versi teridentifikasi. Ukur beban kasir, admin, webhook dan analitik secara terpisah. Perkirakan penggunaan harian dari data beban riil sebelum memutuskan kelayakan Cloudflare Free untuk 1.000 pengguna aktif hingga 12 jam. Perubahan paket berbayar memerlukan persetujuan.
