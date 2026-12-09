# Webhook New System POS

Fondasi webhook membaca event dari `event_outbox` setelah commit D1. Perangkat POS tetap memakai sinkronisasi D1 dan WebSocket yang terpisah.

| Event | Sumber |
| --- | --- |
| `transaction.completed` | Penjualan tunai yang sudah tersimpan |
| `transaction.refunded` | Retur penuh tunai yang sudah tersimpan |
| `product.created` | Produk baru yang sudah tersimpan |
| `inventory.updated` | Penyesuaian stok yang sudah tersimpan |

## Persiapan dan penggunaan

1. Operator menetapkan `WEBHOOK_ENCRYPTION_SECRET` sebagai rahasia acak terpisah dan `WEBHOOK_ALLOWED_ORIGINS` sebagai daftar origin HTTPS persis yang dikendalikan dan diverifikasi operator. Gunakan tujuan publik dengan DNS yang dikelola pihak penerima tepercaya. Konfigurasi produksi tidak membawa daftar tujuan atau jadwal aktif.
2. Pengelola cabang membuat langganan melalui `POST /api/v1/webhooks`. API mengembalikan kunci tanda tangan satu kali. Simpan kunci di secret store penerima, kemudian verifikasi langganan. Penerima memeriksa tanda tangan dan mengembalikan `X-NewSystem-Verify` dengan nilai `challenge` dari JSON pada respons 2xx.
3. Worker terjadwal membaca langganan terverifikasi dalam batch terbatas, mengantrikan event menurut kursor cabang dan mencegah satu event dibuat dua kali untuk langganan yang sama. Pengiriman 2xx diakui. Kegagalan jaringan, 429, dan 5xx dicoba lagi dengan jeda bertahap hingga enam kali. Respons redirect hanya tercatat sebagai kegagalan.
4. Lihat riwayat terbaru, putar kunci, nonaktifkan langganan, atau antrekan ulang pengiriman gagal melalui endpoint yang tercantum dalam [OpenAPI](../contracts/openapi.yaml). ID pengiriman tetap sama setelah retry. Pengguna token integrasi perlu scope `webhooks:manage`.

## Verifikasi penerima

Cocokkan `X-NewSystem-Signature` dengan `v1=` ditambah HMAC-SHA256 base64url tanpa padding. Gunakan kunci tanda tangan sebagaimana diberikan, serta rangkaian byte `timestamp.delivery_id.body`. Timestamp Unix dalam detik berasal dari `X-NewSystem-Timestamp`. ID pengiriman berasal dari `X-NewSystem-Delivery`. Verifikasi waktu yang wajar, bandingkan tanda tangan secara konstan, lalu catat ID pengiriman sebelum menjalankan efek samping. Pengiriman bersifat minimal sekali. Saat mengganti kunci, penerima dapat menerima kunci lama selama jangka perpindahan yang singkat.

Payload versi 1 membawa pengenal event, entitas, usaha, cabang, urutan dan waktu commit. Penerima yang membutuhkan rincian transaksi memakai API merchant dengan izin tersendiri.

Bukti lokal meliputi tanda tangan, verifikasi tujuan, retry, ID stabil, rotasi, redirect, kegagalan permanen dan redelivery. Jadwal hosted, pengarsipan per-attempt, kebijakan retensi dan pengukuran dampak kuota masih perlu diverifikasi. Uji dengan D1 terisolasi sebelum mengatur Cron Trigger pada lingkungan yang disetujui. [Cron Triggers Cloudflare](https://developers.cloudflare.com/workers/configuration/cron-triggers/)
