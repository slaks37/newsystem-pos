# SDK merchant Rust dan TypeScript

Paket internal tersedia di [Rust](../sdk/rust/README.md) dan [TypeScript](../sdk/typescript/README.md). Gunakan `NEWSYSTEM_POS_BASE_URL` dan `NEWSYSTEM_POS_TOKEN` di proses server, atau atur objek konfigurasi klien. Access token pengguna aplikasi integrasi dapat diperbarui dengan metode pertukaran refresh. Simpan refresh token baru secara atomik di penyimpanan kredensial.

## API v1

| Kelompok | Operasi |
| --- | --- |
| Penjualan | Ringkasan penjualan/laba, halaman transaksi dengan kursor, detail transaksi |
| Produk | Daftar produk, buat produk dengan kunci idempotensi |
| Persediaan | Ringkasan stok, stok satu barang, mutasi terakhir |
| Keuangan | Daftar jurnal terbaru |
| Otorisasi integrasi | Tukar kode PKCE dan rotasi token refresh |

Tipe TypeScript dihasilkan dari [kontrak OpenAPI 3.1](../contracts/openapi.yaml). Rust memakai DTO Cargo workspace dan memperjelas envelope endpoint. Keduanya memakai timeout, retry dengan jitter pada operasi aman, dan meneruskan request ID serta status batas penggunaan. Retry tidak menunggu melebihi batas yang dipilih pemanggil. Pertukaran kode dan refresh memakai satu percobaan. API privat platform dan keuangan mutatif tidak diekspos lewat SDK ini. [OpenAPI 3.1](https://spec.openapis.org/oas/v3.1.0)

Per 9 Desember 2026 nama persis `newsystem-pos-sdk`, `@newsystem/pos-sdk`, `newsystem-pos` dan `newsystem/pos-sdk` tidak ditemukan di indeks publik yang diperiksa. Akses publish ke scope organisasi belum diverifikasi. Rust dan TypeScript ditandai privat. Paket Python, PHP dan Studio terpisah ada di roadmap.
