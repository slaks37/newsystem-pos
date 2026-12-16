# New System POS — Entity Relationship Diagram (ERD)

See [DATABASE_SCHEMA.md](DATABASE_SCHEMA.md) for full table invariants and [0001_initial_schema.sql](../infrastructure/migrations/0001_initial_schema.sql) for the authoritative executable DDL.

## Table Domains Implemented in Migration `0001_initial_schema.sql`

| Domain | Tables | Isolation Key | Append-Only / Mutable |
|---|---|---|---|
| **Tenancy & Org** | `merchants`, `outlets`, `outlet_sync_state` | `merchant_id` | Mutable (versioned) |
| **Identity & Access** | `users`, `devices`, `sessions` | `merchant_id` | Mutable (`revoked_at`) |
| **Catalog** | `products` | `merchant_id` | Mutable (optimistic `version`) |
| **Inventory Ledger** | `inventory_movements`, `inventory_balances` | `merchant_id`, `outlet_id` | `movements` Append-Only; `balances` Derived Materialized View |
| **Sales & Payments** | `sales_transactions`, `sales_transaction_items`, `payments`, `idempotency_keys` | `merchant_id`, `outlet_id` | Append-Only (reversals via refund tx) |
| **Finance (Double-Entry)** | `accounts`, `journal_entries`, `journal_lines` | `merchant_id`, `outlet_id` | Append-Only (reversals via compensating entry) |
| **Sync & Audit** | `event_outbox`, `audit_events`, `risk_incidents` | `merchant_id`, `outlet_id` | Append-Only |
| **Phase 2+ Reserved Tables** | `shifts`, `customers`, `loyalty_movements`, `suppliers`, `purchase_orders`, `promotions`, `automation_rules`, `subscription_entitlements` | `merchant_id` | Introduced incrementally in migrations `0002+` |
