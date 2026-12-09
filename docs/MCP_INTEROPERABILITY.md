# Interoperabilitas MCP

| Klien | Bukti | Status |
| --- | --- | --- |
| Suite internal New System POS | Discovery, payload PKCE, daftar tool, scope, tenant, PO draf dan revoke dibuktikan oleh suite ekosistem lokal. | LOCAL PASS dalam cakupan internal |
| MCP Inspector atau klien independen | Belum dijalankan. | NOT IMPLEMENTED untuk verifikasi |
| ChatGPT | Belum terhubung ke endpoint proyek. | BLOCKED sampai akses klien dan alur standar sudah siap |
| Claude | Belum terhubung ke endpoint proyek. | BLOCKED sampai akses klien dan alur standar sudah siap |

MCP dan gateway REST memiliki kredensial dan kontrak terpisah. Endpoint MCP yang ada masih perlu consent browser, validasi redirect berbasis pendaftaran, resource/audience binding, pertukaran kode atomik, penanganan header dan versi protokol, Origin serta reset kuota. Metadata discovery internal dan status suite bukan bukti interoperabilitas. Halaman Hubungkan AI yang menghadirkan persetujuan kompatibel dan riwayat aktivitas masih berada di roadmap.

Tool yang tersedia saat ini terbatas pada pembacaan per cabang dan PO draf, dengan keamanan tambahan yang masih dibutuhkan sebelum penggunaan komersial. Endpoint lookup transaksi kini membatasi query langsung pada ID transaksi dan cabang yang sah.
