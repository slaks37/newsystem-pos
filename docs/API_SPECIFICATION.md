# New System POS — API Specification (v1)

Kontrak REST merchant dan integrasi yang berlaku untuk revisi P0 ada di [OpenAPI 3.1](../contracts/openapi.yaml), juga tersedia melalui `GET /api/v1/openapi.json`. Dokumen di bawah menyimpan catatan arsitektur Phase 1 dan protokol sinkronisasi. [Otorisasi integrasi](INTEGRATION_ARCHITECTURE.md) dan [SDK](SDK_GUIDE.md) mencakup API baru.


Base path: `/api/v1` (JSON UTF-8, `Cache-Control: no-store` on all authenticated endpoints).

## 1. Authentication & Onboarding

| Method | Path | Auth | Description |
|---|---|---|---|
| `GET` | `/api/v1/health` | Public | Health check + D1 connectivity probe + build version |
| `POST` | `/api/v1/auth/register` | Public | Create merchant organization, sector profile, initial outlet, owner account, device registration, default chart of accounts; returns signed token + bootstrap snapshot |
| `POST` | `/api/v1/auth/login` | Public | Authenticate email + password + device label; returns signed token scoped to `(merchant_id, outlet_id, user_id, device_id, role)` |
| `POST` | `/api/v1/auth/devices/pair` | Owner/Admin | Register a second cashier/owner device or create staff account on the same outlet |
| `GET` | `/api/v1/auth/me` | Bearer | Current authenticated merchant, outlet, sector config, user, role, device, server clock |

## 2. Catalog & Inventory

| Method | Path | Auth & RBAC | Description |
|---|---|---|---|
| `GET` | `/api/v1/catalog/products` | Cashier+ | List active products + current outlet `inventory_balances` + `outlet_seq` watermark |
| `POST` | `/api/v1/catalog/products` | Manager/Owner | Create product with SKU, barcode, price (IDR), HPP cost (IDR), unit, optional opening stock -> commits `products` + `inventory_movements(OPENING)` + `inventory_balances` + opening `journal_entries` + `event_outbox` atomically, broadcasts via DO |
| `POST` | `/api/v1/inventory/adjust` | Manager/Owner | Append-only `ADJUSTMENT` / `PURCHASE_IN` stock movement + balanced journal entry + broadcast |
| `GET` | `/api/v1/inventory/ledger` | Manager/Owner | Auditable movement history + reconciliation check (`sum_movements_milli == balance_milli`) |

## 3. POS Transactions & Sync Protocol

| Method | Path | Auth & RBAC | Description |
|---|---|---|---|
| `POST` | `/api/v1/sync/push` | Cashier+ | Idempotent batch/single command push (e.g. `CashSaleCommand`). Server validates prices, calculates totals/HPP/change in fixed-point Rust, checks `idempotency_key`, commits atomically to D1 (sales + items + payment + inventory movements + balanced journal + audit + event_outbox), broadcasts via `OutletCoordinator` DO |
| `GET` | `/api/v1/sync/pull?after_seq=<u64>&limit=<u32>` | Cashier+ | Cursor-based delta pull from authoritative D1 `event_outbox` strictly scoped to `(merchant_id, outlet_id)` |
| `POST` | `/api/v1/sales/:id/refund` | Supervisor/Owner | Authorized refund reversal: creates reversal transaction + `REFUND_IN` inventory movement + compensating double-entry journal + event broadcast |
| `GET` | `/api/v1/sales` | Cashier+ | Paginated outlet sales list with status, payment verification state, and receipt payload |

## 4. Finance & Owner Reports

| Method | Path | Auth & RBAC | Description |
|---|---|---|---|
| `GET` | `/api/v1/reports/summary` | Owner/Finance/Manager | Authoritative revenue, COGS (HPP), gross profit, cash balance, inventory value, transaction count, trial balance proof (`total_debit_idr == total_credit_idr`), inventory ledger reconciliation status, and `last_outlet_seq` |
| `GET` | `/api/v1/finance/journals` | Owner/Finance | Immutable double-entry journal entries with balanced lines |
| `GET` | `/api/v1/audit/events` | Owner/Admin | Tamper-evident audit log & risk incidents |

## 5. Real-Time Coordination (WebSocket Hibernation)

| Method | Path | Auth | Description |
|---|---|---|---|
| `GET` | `/api/v1/realtime/ws?token=<signed_token>` | Signed Bearer/Query Token | Authenticated WebSocket upgrade routed to `OutletCoordinator` DO keyed by `merchant:{merchant_id}:outlet:{outlet_id}`. Rejects invalid, expired, or cross-tenant tokens with `401`/`403` before DO upgrade. |

## Naik Kelas · Kontrak 1.6

Sesi pemilik merchant membaca `GET /api/v1/growth/profile`, membuat target omzet melalui `POST /api/v1/growth/targets` dan mengarsipkannya melalui `POST /api/v1/growth/targets/{id}/archive`. Periode inklusif mengikuti WIB. Kunci UUID terikat pada tenant dan payload. Nilai `null` menandakan riwayat pembanding atau periode tanpa catatan. [Kontrak OpenAPI](../contracts/openapi.yaml)

Kalkulator perencanaan tersedia pada namespace publik yang sudah ada. Kalkulator arus kas, ketahanan kas, omzet bulanan, transaksi harian, ekspansi dan kebutuhan modal mengembalikan estimasi terpisah dari ledger usaha.
