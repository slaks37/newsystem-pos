# New System POS — Test Plan & Phase 1 Verification Matrix

## 1. Automated Test Layers

1. **Rust Core Unit & Invariant Tests (`cargo test`)**
   - Monetary fixed-point math (`MoneyIdr`, discount/tax rounding, change calculation, zero float drift).
   - Double-entry financial engine (`SUM(debit) == SUM(credit)` across sales, taxes, COGS/HPP, refunds).
   - Append-only inventory ledger reconciliation (`SUM(movements) == balance`, negative stock reconciliation policy).
   - Sync engine state machine, cursor gap detection, exponential backoff with jitter, deduplication.
   - Security: PBKDF2-HMAC-SHA256 hash/verify, constant-time HMAC token signing/tamper rejection/expiry, RBAC matrix, tenant isolation guards.
2. **Cloudflare Runtime Multi-Device Integration Suite (`tests/integration/phase1_multidevice.mjs`)**
   - Runs against real compiled `workers-rs` WASM executing in `workerd` (`wrangler dev --local`) with real D1 SQLite migrations and real `OutletCoordinator` SQLite Durable Object WebSockets.
   - Validates:
     1. Register Merchant A (Outlet A) + Device A & Device B + Merchant B (Outlet B).
     2. Connect Device A & Device B WebSockets simultaneously.
     3. Device A creates products with opening stock & HPP -> Device B receives live `ProductCreated` event and sees identical catalog.
     4. Device A submits online cash sale -> D1 atomic batch commits sale + items + payment + inventory movement + balanced double-entry journal + event outbox -> Device B receives `SaleCompleted` in real time.
     5. Duplicate replay of exact `idempotency_key` returns `deduplicated: true` without duplicating sales, stock deductions, or journals.
     6. Tampered client total / unauthorized cashier product creation rejected server-side (`400`/`403`).
     7. Device A offline cash sale queued locally -> reconnects -> syncs once -> Device B catches up via WebSocket & cursor pull `/api/v1/sync/pull`.
     8. Authorized refund reverses stock (`REFUND_IN`) and posts balanced compensating journal.
     9. Reports reconcile (`revenue`, `cogs`, `gross_profit`, `cash_balance`, `trial_balance_balanced == true`, `inventory_reconciled == true`).
     10. Strict cross-tenant isolation: Merchant B cannot read Merchant A products/sales/reports, push into Merchant A outlet, or connect to Merchant A WebSocket.
3. **Real Headless Chrome Browser E2E Suite (`tests/e2e/phase1_browser_e2e.mjs`)**
   - Uses `playwright-core` driving two isolated Chrome browser contexts (Device A & Device B) loading the real Leptos CSR WASM app from Workers Static Assets.
   - Verifies real browser IndexedDB persistence across `context.setOffline(true)` -> offline cash checkout -> `page.reload()` (application restart!) -> `context.setOffline(false)` -> automatic outbox sync -> real-time Device B UI update -> reconciled Owner Report UI.

## Kandidat Business Growth

- `tests/e2e/growth_public.mjs` memeriksa SSR tanpa JS, gambar, keyboard, lebar 390/768/1440, redirect, sitemap, demo terisolasi dan kalkulator di browser.
- `tests/integration/extended_ecosystem.mjs` memeriksa formula publik, akses Content Studio, aturan editorial, revisi, preview privat dan publikasi beranda. Pengujian mutasi beranda berjalan di D1 lokal yang dapat dibuang.
- `tests/integration/phase1_multidevice.mjs` dan `tests/e2e/phase1_browser_e2e.mjs` memeriksa transaksi terkonfirmasi, replay, retur, bukti First Sale, sasaran yang persisten dan otorisasi antar-tenant.
- Untuk kandidat staging, gunakan build dari commit bersih dan suite hosted dengan akun sintetis. Cocokkan metadata commit dan migrasi sebelum membaca hasil. [Panduan rilis](CLOUDFLARE_DEPLOYMENT.md)
