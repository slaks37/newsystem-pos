# Arsitektur Integrasi

## Alur merchant yang tersedia

1. Pengelola merchant mendaftarkan aplikasi untuk cabangnya, dengan callback HTTPS yang tepat dan daftar scope. Aplikasi tidak dapat meminta scope di luar pendaftaran.
2. Pengelola cabang membuka `/integrations/authorize`, meninjau nama aplikasi, cabang, alamat callback dan izin, lalu menyetujui dengan sesi merchant. Klien menyertakan `state` serta `code_challenge` S256. Browser mengembalikan kode yang berlaku tiga menit ke callback terdaftar. Klien bertanggung jawab membandingkan `state` dengan nilai yang disimpannya.
3. Klien mengirim formulir ke endpoint token, dengan callback yang sama dan `code_verifier`. D1 mengonsumsi kode dan menerbitkan kredensial dalam satu update. Access token berlaku 15 menit. Refresh token berganti tiap penukaran, dengan masa maksimum grant awal 30 hari.
4. Setiap operasi memeriksa scope, ruang usaha/cabang, status aplikasi, dan peran serta perangkat pemberi izin. Kuota 30 permintaan per menit dan 500 per hari UTC berlaku per koneksi. Audit mengaitkan scope dan request ID dengan koneksi.
5. Pengelola melihat koneksi cabang dan dapat mencabut satu koneksi atau seluruh aplikasi. Endpoint platform, data konten, Academy, MCP, sinkronisasi kasir dan transaksi keuangan mutatif tidak menerima token integrasi.

Callback HTTPS, state, dan PKCE mengikuti prinsip pertukaran kode OAuth. Persetujuan browser memanggil endpoint JSON internal dengan sesi merchant. Registrasi mandiri dari platform pihak ketiga, grant machine-to-machine, sandbox hosted dan pemantauan health masih perlu dikerjakan. [RFC 7636](https://www.rfc-editor.org/rfc/rfc7636), [RFC 9700](https://www.rfc-editor.org/rfc/rfc9700)

## Penyedia eksternal

| Kategori | Penyedia | Status |
| --- | --- | --- |
| Pembayaran | DOKU, Midtrans, Xendit | Planned. Perlu kontrak merchant dan sandbox resmi. |
| Akuntansi | Accurate, Mekari Jurnal, Xero, QuickBooks | Planned. Validasi model akun, periode jurnal, dan hak akses. |
| Ecommerce | WooCommerce, Shopify | Planned. Validasi SKU/varian, refund dan perubahan stok. |
| Marketplace | Shopee, Tokopedia, TikTok Shop | Planned. Perlu akses partner yang sesuai. |
| Pengiriman | GoFood, GrabFood, ShopeeFood | Planned. Perlu akses partner yang sesuai. |
| Komunikasi | WhatsApp Business API, penyedia email | Planned. Pisahkan template transaksional dan promosi serta status persetujuan. |
| Otomasi | n8n, Make, REST, webhook | REST melalui kontrak ini dalam Development. Fondasi webhook outbound lulus lokal. Adapter native belum tersedia. |

Data keuangan dan event memakai IDR bulat, satuan milli, dan UTC RFC 3339. Kontrak dan operasi SDK dicatat dalam [OpenAPI](../contracts/openapi.yaml) [panduan SDK](SDK_GUIDE.md) dan [panduan webhook](WEBHOOK_GUIDE.md).
