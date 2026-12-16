# New System POS — Database Schema & Entity Relationship Diagram (ERD)

## 1. Entity Relationship Diagram (Phase 1 Core + Extensible Domain Foundation)

```mermaid
erDiagram
    merchants ||--o{ outlets : owns
    merchants ||--o{ users : employs
    merchants ||--o{ products : defines
    merchants ||--o{ accounts : maintains
    outlets ||--o{ devices : registers
    outlets ||--o{ inventory_balances : tracks
    outlets ||--o{ inventory_movements : records
    outlets ||--o{ sales_transactions : processes
    outlets ||--o{ journal_entries : posts
    outlets ||--o{ event_outbox : publishes
    outlets ||--|| outlet_sync_state : sequences
    users ||--o{ sessions : authenticates
    products ||--o{ inventory_balances : stocked_as
    products ||--o{ inventory_movements : moves
    sales_transactions ||--|{ sales_transaction_items : contains
    sales_transactions ||--|{ payments : paid_by
    sales_transactions ||--o{ inventory_movements : deducts
    sales_transactions ||--|| journal_entries : generates
    journal_entries ||--|{ journal_lines : balances
    accounts ||--o{ journal_lines : classified_in
```

## 2. Core Data Integrity Invariants

1. **Tenant Isolation**: Every business table carries `merchant_id TEXT NOT NULL` and composite tenant-first indexes (`idx_<table>_merchant_outlet_*`). All queries strictly filter by authenticated `merchant_id` extracted from verified server-side session token.
2. **Idempotency**: `sales_transactions` enforces `UNIQUE (merchant_id, idempotency_key)` and `idempotency_keys` enforces `PRIMARY KEY (merchant_id, idempotency_key)` storing cached canonical response JSON.
3. **Balanced Double-Entry Accounting**: Every `journal_entries` record stores `total_debit_idr = total_credit_idr` (`CHECK (total_debit_idr = total_credit_idr AND total_debit_idr >= 0)`) and every `journal_lines` row enforces `CHECK ((debit_idr > 0 AND credit_idr = 0) OR (credit_idr > 0 AND debit_idr = 0))`.
4. **Immutable Historical Costing**: `sales_transaction_items` snapshots `unit_price_idr` and `unit_cost_idr` (HPP at sale time) so subsequent cost updates never mutate historical gross profit.
5. **Auditable Inventory Ledger**: `inventory_movements` is strictly append-only (`OPENING`, `SALE_OUT`, `REFUND_IN`, `PURCHASE_IN`, `ADJUSTMENT`). Reconciling `SUM(quantity_delta_milli)` against `inventory_balances.quantity_milli` must always yield `0` variance.
6. **Fixed-Point Representation**:
   - Money: `INTEGER` in Rupiah (`_idr`), zero floating-point columns.
   - Quantities: `INTEGER` in milli-units (`_milli`, e.g., `1 unit = 1000`, `1.250 kg = 1250`) to support both discrete retail units and fractional F&B/laundry quantities without IEEE-754 floats.

## 3. PostgreSQL Migration Portability

All D1 migrations (`infrastructure/migrations/0001_initial_schema.sql`) use standard SQL types (`TEXT`, `INTEGER`, `CHECK`, `UNIQUE`, `FOREIGN KEY`) and avoid proprietary SQLite extensions, enabling deterministic translation to PostgreSQL (`BIGINT`, `TIMESTAMPTZ`, `UUID`) when a deployment outgrows D1 limits.

## Migrasi Growth dan website

- `0014_website_homepage.sql` menambah pointer revisi beranda yang aktif pada `content_items`. Draf, peran dan riwayat tetap memakai tabel editorial yang ada.
- `0015_merchant_growth.sql` menambah `growth_daily_sales`, `growth_xp_ledger` dan `growth_targets`. Metrik penjualan terkonfirmasi mengikuti hari WIB. Satu transaksi penjualan atau retur memelihara proyeksi pada transaksi D1 yang sama. Target dibuat dengan kunci idempotensi per tenant. [Growth Engine](GROWTH_ENGINE.md)
