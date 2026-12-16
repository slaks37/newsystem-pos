# New System POS · Product Requirements & Priority Matrix

Perjalanan produk saat ini mencakup POS gratis, orientasi ke transaksi nyata pertama, target terukur, pendidikan dan persiapan kemitraan sukarela. Gunakan pelacak baru untuk membedakan kapabilitas yang sudah diuji dari kebutuhan lanjutan. [Master Implementation Plan](MASTER_IMPLEMENTATION_PLAN.md)

## 1. Application Sitemap & Five Logical Workspaces

| Workspace | Target Persona | Primary Navigation (Bahasa Indonesia / English) | Phase |
|---|---|---|---|
| **A. Cashier Workspace** | Kasir / Frontline | Jual (Sell), Pesanan (Orders), Transaksi (Transactions), Pelanggan (Customers), Shift, Notifikasi | Phase 1–2 |
| **B. Owner Command Center** | Pemilik / Manajer | Ringkasan (Overview), Penjualan (Sales), Stok (Inventory), Pembelian, Keuangan (Finance), Pelanggan, Karyawan, Cabang, Laporan, Keamanan, Otomasi, AI, Pengaturan | Phase 1–7 |
| **C. Operational Workspace** | Dapur / Laundry / Bay / Gudang | Antrean Real-Time (KDS / Cuci / Bay / Opname) | Phase 3 & 5 |
| **D. Customer-Facing** | Pelanggan | Menu Digital, Tracking Pesanan, Booking, Struk Digital, Poin Loyalitas | Phase 5–6 |
| **E. Platform Admin** | Tim Operasional New System POS | Merchant, Aktivasi, Kuota Infrastruktur, Kesehatan Sistem, Audit Akses Support | Phase 9 |

## 2. Core User Journeys (Phase 1 Vertical Slice)

### Journey 1 — Merchant Onboarding & Device Connection
1. Owner registers merchant organization, selects business sector (`retail`, `fnb`, `laundry`, `carwash`, `salon`), creates initial outlet, and receives signed session token scoped to `(merchant_id, outlet_id, user_id, device_id, role)`.
2. Device A and Device B authenticate against the same merchant outlet and connect to the outlet's `OutletCoordinator` Durable Object WebSocket channel.
3. Both devices fetch and cache the outlet's product catalog and current stock snapshot in local IndexedDB.

### Journey 2 — Online Cash Sale & Real-Time Multi-Device Sync
1. Device A creates a product (or selects an existing SKU with stock `Q` and HPP cost `C`) and completes a cash sale for quantity `k`.
2. Device A persists the transaction to IndexedDB (`LOCALLY_COMMITTED`) **before** showing local success and printable receipt.
3. Device A syncs the outbox command to `POST /api/v1/sync/push` with a UUIDv7 `idempotency_key`.
4. Cloud Worker authenticates, authorizes, validates pricing/totals server-side, and executes an atomic D1 batch committing: `sales_transactions`, `sales_transaction_items`, `payments`, `inventory_movements` (`-k`), `inventory_balances`, balanced double-entry `journal_entries` + `journal_lines` (Cash Debit / Revenue Credit + COGS Debit / Inventory Credit), `audit_events`, and `event_outbox` with monotonic `outlet_seq`.
5. Cloud Worker publishes the committed delta to `OutletCoordinator` DO; Device B receives the WebSocket delta in real time and updates its local catalog stock & owner KPIs immediately.

### Journey 3 — Offline Cash Sale, App Restart, Reconnect & Exactly-Once Sync
1. Device A loses network connectivity (UI switches cleanly to **Offline** badge with status text + icon, never color-only).
2. Device A searches local IndexedDB catalog, builds cart, computes totals locally in Rust WASM, completes cash checkout, persists to IndexedDB (`PENDING_CLOUD_SYNC`), updates local estimated stock, and renders receipt.
3. Browser tab reloads / application restarts: Device A hydrates from IndexedDB and preserves the unsynchronized outbox entry intact.
4. Network returns: Device A reconnects WebSocket and replays the outbox command to `/api/v1/sync/push`.
5. Server accepts idempotently (replaying the exact same command returns the original committed result without duplicating sales, inventory deductions, or journal entries).
6. Device B receives the committed update via WebSocket (or cursor pull `/api/v1/sync/pull?after_seq=N`), and financial + inventory reports reconcile identically across cloud and devices.

## 3. Feature Priority Matrix

| Priority | Module / Capability | Target Phase | Release Gate |
|---|---|---|---|
| **P0 (Critical)** | Multi-tenant Auth, RBAC, Device Session, Strict Tenant Isolation | Phase 1 | Gate D |
| **P0 (Critical)** | Local-First Catalog + Offline Cash POS + Durable Outbox + Recovery | Phase 1 | Gate A |
| **P0 (Critical)** | Atomic D1 Commit: Sales + Inventory Ledger + Double-Entry Journal + Event Outbox | Phase 1 | Gate A & B |
| **P0 (Critical)** | Durable Object WebSocket Hibernation + Cursor-Based Missed-Event Replay | Phase 1 | Gate C |
| **P1 (High)** | Shift Management, Cash Reconciliation, Refunds & Reversals, Audit Log UI | Phase 2 | Gate A & B |
| **P1 (High)** | Local Hub (Axum + SQLite + LAN WebSocket + QR Pairing + Failover) | Phase 3 | Gate C |
| **P1 (High)** | Dynamic QRIS / Payment Adapter + Webhook Verification + Procurement + HPP | Phase 4 | Gate B & D |
| **P2 (Medium)** | 5 Sector Modules (F&B, Retail, Laundry, Carwash, Salon) + CRM/Loyalty + Automation | Phase 5–6 | Gate A–D |
| **P2 (Medium)** | Deterministic Business Health Score + Statistical Forecasting + Optional AI Consultant | Phase 7 | Gate B & D |
| **P2 (Medium)** | Tauri 2 Native (Desktop/Android/iOS) + Hardware Adapters + Commercial Launch/SEO | Phase 8–9 | Gate E & F |

## 4. Phase 1 Acceptance Criteria (Mandatory Vertical Slice Gate)

- [ ] Device A & Device B connect to same merchant outlet and load identical product catalog.
- [ ] Device A completes an online cash transaction -> persisted locally -> validated & committed atomically in D1 -> inventory movement & balanced financial journal written -> Device B receives live update via WebSocket.
- [ ] Device A disconnects -> completes cash transaction offline -> survives page reload/restart -> reconnects -> syncs exactly once.
- [ ] Replaying an identical transaction command (`idempotency_key`) never creates duplicate sales, stock movements, or journal entries.
- [ ] Financial summary (revenue, COGS, gross profit, cash balance, trial balance `debit == credit`) and inventory balance (`sum(movements) == balance`) reconcile with zero variance.
- [ ] Merchant B cannot read, mutate, sync, or subscribe via WebSocket to Merchant A's outlet data.
