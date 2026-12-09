# Interoperabilitas MCP

## Klien SDK resmi pada staging

Pada 9 Desember 2026 WIB SDK TypeScript resmi `@modelcontextprotocol/sdk@1.32.2` terhubung ke staging build `c8d4da15daf84c0f8a56203ac8e9a783612edf54`. Klien menyelesaikan inisialisasi, menampilkan tiga alat baca yang sesuai scope, memanggil ringkasan laba dari transaksi sintetis, dan menerima penolakan setelah pencabutan koneksi. Token fixture dibuat memakai alur MCP yang tersedia. Hasil ini mengukur protokol transport, discovery alat dan panggilan alat. Alur OAuth klien eksternal otomatis, ChatGPT dan Claude masih menunggu uji. [SDK MCP TypeScript](https://ts.sdk.modelcontextprotocol.io/client.html)

| Klien | Bukti | Status |
| --- | --- | --- |
| Suite internal New System POS | Discovery, payload PKCE, daftar tool, scope, tenant, PO draf dan revoke dibuktikan oleh suite ekosistem lokal. | LOCAL PASS dalam cakupan internal |
| SDK TypeScript resmi | Transport HTTPS, `initialize`, `tools/list`, `tools/call` dan percobaan setelah revoke diuji dengan token fixture. | STAGING PASS untuk transport dan pembacaan |
| MCP Inspector | Belum diuji. | NOT STARTED |
| ChatGPT | Belum terhubung ke endpoint proyek. | BLOCKED sampai akses klien dan alur standar sudah siap |
| Claude | Belum terhubung ke endpoint proyek. | BLOCKED sampai akses klien dan alur standar sudah siap |

MCP dan gateway REST memiliki kredensial dan kontrak terpisah. Endpoint MCP yang ada masih perlu consent browser, validasi redirect berbasis pendaftaran, resource/audience binding, pertukaran kode atomik, penanganan header dan versi protokol, Origin serta reset kuota. Metadata discovery internal dan status suite bukan bukti interoperabilitas. Halaman Hubungkan AI yang menghadirkan persetujuan kompatibel dan riwayat aktivitas masih berada di roadmap.

Tool yang tersedia saat ini terbatas pada pembacaan per cabang dan PO draf, dengan keamanan tambahan yang masih dibutuhkan sebelum penggunaan komersial. Endpoint lookup transaksi kini membatasi query langsung pada ID transaksi dan cabang yang sah.
