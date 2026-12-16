# New System POS — Payment Integration, AI Architecture, Hardware & Operations Roadmap

## Kesiapan QRIS dinamis

Dynamic QRIS menunggu onboarding merchant di sandbox PJP. Untuk DOKU SNAP, siapkan merchant ID yang mengaktifkan QRIS, client key dan client secret sandbox, serta pasangan kunci RSA yang terdaftar. Kunci privat berada di secret store. Siapkan endpoint notifikasi HTTPS yang bisa diakses DOKU dengan verifikasi signature pada aplikasi. Token akses, transaksi dan settlement sandbox masih membutuhkan bukti dari provider. [DOKU QRIS SNAP](https://developers.doku.com/accept-payments/direct-api/snap/integration-guide/qris) · [DOKU token B2B](https://developers.doku.com/accept-payments/direct-api/snap/integration-guide/get-token-api/b2b) · [DOKU notifikasi SNAP](https://developers.doku.com/get-started-with-doku-api/notification/http-notification-sample-for-snap/)

Penerimaan pembayaran memerlukan referensi merchant dan transaksi yang cocok, nominal serta mata uang yang sama, dan verifikasi server sebelum pencatatan status final. Bukti QA mencakup transaksi tunai, pencatatan transfer manual dan webhook POS outbound. Transaksi QRIS, biaya, refund provider dan settlement menunggu sandbox PJP.

## Pembayaran gabungan tunai dan transfer

Kandidat 0.11.0 mendebit akun kas untuk porsi tunai dan akun bank untuk porsi transfer. Pemilik, admin, pengelola cabang dan supervisor dapat mencatat transfer dengan referensi unik setelah penerimaan dikonfirmasi. Saldo shift dan kembalian memakai porsi tunai. Refund penuh mencatat kembali kedua porsi setelah petugas memberikan referensi transfer pengembalian. Catatan transfer memakai status `MANUALLY_CONFIRMED`; koneksi ke PJP tetap menjadi pekerjaan QRIS berikutnya. [Bukti sandbox](TEST_EVIDENCE.md)

## 1. Payment Integration Architecture (Phase 4)
- **Phase 1 Status**: Authoritative Cash payments implemented with explicit `PaymentMethod::Cash` and `PaymentVerificationState::PaidVerified`. Static/Dynamic QRIS, bank transfers, and e-wallet webhooks are **NOT simulated** in Phase 1.
- **Phase 4 Design**: Provider-independent Rust `PaymentProvider` trait supporting authorized Indonesian payment gateways (Midtrans / Xendit / DOKU) with HMAC/signature webhook verification, idempotent settlement ledger, fee tracking, and strict separation between `PENDING`, `PAID_VERIFIED`, `MANUALLY_CONFIRMED`, `EXPIRED`, `FAILED`, and `REFUNDED`.

## 2. AI Business Intelligence Architecture (Phase 7)
- **AI-Optional Invariant**: 100% of POS, inventory, accounting, and reporting works with AI disabled.
- **Layered Intelligence**:
  1. Deterministic Rust rules & SQL aggregations (Business Health Score, low-stock alerts, rule-based anti-fraud).
  2. Pure Rust statistical forecasting (moving averages, exponential smoothing, reorder point & safety stock) backtested before adoption.
  3. Optional provider-independent LLM Business Consultant using strictly validated read-only analytical tools — **never** arbitrary model-generated SQL and **never** autonomous writes to financial/inventory/payment tables.

## 3. Hardware Compatibility Matrix (Phase 8 Target)
| Hardware | Web/PWA (Chrome) | Tauri 2 Desktop (Win/macOS/Linux) | Tauri 2 Mobile (Android/iOS) |
|---|---|---|---|
| USB Keyboard-Wedge Barcode Scanner | Masukan teks katalog teruji di Chrome. Scanner fisik menunggu UAT. | UAT perangkat | UAT perangkat |
| Browser Receipt Print (`window.print()`) | Pratinjau struk teruji. Cetak fisik menunggu UAT. | UAT perangkat | UAT perangkat |
| ESC/POS USB / LAN / Bluetooth Thermal Printer | Limited (WebUSB/WebSerial Chrome desktop only; no raw TCP) | Native Rust adapter (Phase 8) | Native Android BT / iOS MFi (Phase 8) |
| Cash Drawer Kick (RJ11 via ESC/POS) | Via native adapter | Native Rust adapter (Phase 8) | Via LAN/BT printer (Phase 8) |

*Rule: Receipt printing failures NEVER block or roll back transaction persistence.*

## 4. Database Migration, Backup & Cost Strategy
- **Migrations**: Versioned forward SQL migrations in `infrastructure/migrations/` (`0001_initial_schema.sql`). Destructive migrations are prohibited without explicit authorization and backup verification.
- **Backup & Restore**: Cloudflare D1 includes 7-day Time Travel on Free Tier (30-day on Paid). Phase 2+ adds scheduled R2 logical SQL/JSON export backups and automated restore drills.
- **PostgreSQL Exit Path**: All DDL uses ANSI-compatible relational types and isolated repository methods in `apps/cloud-api/src/db.rs` so a PostgreSQL adapter (`newsystem-pos-storage-postgres`) can replace D1 without rewriting `crates/*`.
- **Cost Estimation**: See [FREE_TIER_LIMITS.md](FREE_TIER_LIMITS.md) and `infrastructure/cloudflare/capacity-model.json`. Pilot UMKM (<6,000 sales/day) = **$0/month (Cloudflare Free)**; Light/Moderate 1,000 DAU (10k–50k sales/day) = **~$5–$15/month (Workers Paid + D1 usage)**.
