# SDK merchant Rust, TypeScript dan Python

Paket internal tersedia di [Rust](../sdk/rust/README.md), [TypeScript](../sdk/typescript/README.md), dan [Python](../sdk/python/README.md). Gunakan `NEWSYSTEM_POS_BASE_URL` dan `NEWSYSTEM_POS_TOKEN` di proses server, atau atur objek konfigurasi klien. Access token pengguna aplikasi integrasi dapat diperbarui dengan metode pertukaran refresh. Simpan refresh token baru secara atomik di penyimpanan kredensial.

## API v1

| Kelompok | Operasi |
| --- | --- |
| Penjualan | Ringkasan penjualan/laba, halaman transaksi dengan kursor, detail transaksi |
| Produk | Daftar produk, buat produk dengan kunci idempotensi |
| Persediaan | Ringkasan stok, stok satu barang, mutasi terakhir |
| Keuangan | Daftar jurnal terbaru |
| Otorisasi integrasi | Tukar kode PKCE dan rotasi token refresh |

Tipe TypeScript dihasilkan dari [kontrak OpenAPI 3.1](../contracts/openapi.yaml). Rust memakai DTO Cargo workspace dan memperjelas envelope endpoint. Keduanya memakai timeout, retry dengan jitter pada operasi aman, dan meneruskan request ID serta status batas penggunaan. Retry tidak menunggu melebihi batas yang dipilih pemanggil. Pertukaran kode dan refresh memakai satu percobaan. API privat platform berada di luar kontrak merchant. Metode pembelian dan keuangan untuk izin sesi merchant mengikuti OpenAPI. [OpenAPI 3.1](https://spec.openapis.org/oas/v3.1.0)

Per 9 Desember 2026 nama persis `newsystem-pos-sdk`, `@newsystem/pos-sdk`, `newsystem-pos` dan `newsystem/pos-sdk` tidak ditemukan di indeks publik yang diperiksa. Akses publish ke scope organisasi belum diverifikasi. Rust dan TypeScript ditandai privat. Python tersedia dari repo. Paket PHP dan Studio terpisah ada di roadmap.

## Shift kasir pada API v1.1

Gunakan token sesi merchant dengan hak kasir. Metode Rust dan TypeScript mencakup daftar shift, laporan per shift, buka, setor/tarik, tutup, dan persetujuan selisih. Gunakan penunjuk halaman dari respons untuk riwayat selanjutnya dan UUID yang sama ketika mengulang perintah yang sama. Supervisor atau pengelola dapat melihat shift lain pada cabangnya dan menyetujui selisih dari kasir yang berbeda.

Kas yang diharapkan memakai saldo awal ditambah penjualan dan setoran kemudian dikurangi refund dan penarikan. Entri tunai setelah tutup tampil terpisah. Saldo fisik, perhitungan saat tutup dan persetujuan tetap tersimpan untuk audit. [Kontrak OpenAPI](../contracts/openapi.yaml)

## Growth

SDK Rust dan TypeScript menyediakan operasi profil pertumbuhan, pembuatan target dan pengarsipan target. Gunakan sesi pemilik merchant. Pertahankan kunci idempotensi beserta payload saat mengulang pembuatan target. Respons profil menyertakan periode WIB, bukti penjualan pertama dan nilai target terkonfirmasi. [OpenAPI](../contracts/openapi.yaml) · [Growth Engine](GROWTH_ENGINE.md)

## SDK Python

Python 3.11+ mendapat metode untuk setiap operasi OpenAPI merchant. Generator menjaga tipe dan parameter dalam kontrak. Klien menyediakan PKCE, parsing callback, pertukaran satu kali, refresh, revoke melalui sesi pengelola, paginasi, error terstruktur dan retry terbatas pada operasi aman. [Panduan Python](../sdk/python/README.md)
