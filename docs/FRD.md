# New System POS — Functional Requirements Document (FRD)

Maps high-level product requirements ([PRD.md](PRD.md)) into concrete functional contracts enforced across Rust domain crates, D1 schemas, and UI views.

| ID | Functional Contract | Enforced By | Phase |
|---|---|---|---|
| `FR-01` | Sector-driven onboarding configures default unit, terminology, and enabled modules for all 5 Indonesian UMKM sectors. | `newsystem-pos-shared-types::SectorCode`, `apps/web` AuthScreen | Phase 1 |
| `FR-02` | Cash checkout persists `OutboxRecord` into local IndexedDB BEFORE displaying local completion or receipt. | `apps/web::CashierView`, `newsystem-pos-storage-indexeddb` | Phase 1 |
| `FR-03` | Authoritative cash sale commit writes sales, items, payment, inventory movements, balance delta, balanced double-entry journal, audit event, idempotency record, and event outbox atomically in one D1 `batch()`. | `apps/cloud-api::db::push_cash_sale` | Phase 1 |
| `FR-04` | Replaying any mutating command with an existing `(merchant_id, idempotency_key)` returns cached authoritative response (`deduplicated: true`) with zero duplicate ledger rows. | `idempotency_keys` PK + `sales_transactions` UNIQUE constraint | Phase 1 |
| `FR-05` | Server reloads authoritative prices and HPP costs from D1 and enforces RBAC before accepting discounts, price overrides, product writes, or refunds. | `newsystem-pos-domain::price_cash_sale`, `newsystem-pos-security::enforce_permission` | Phase 1 |
| `FR-06` | Post-commit outlet events broadcast via SQLite-backed `OutletCoordinator` Durable Object with WebSocket Hibernation; missed events recover via `GET /api/v1/sync/pull?after_seq=N`. | `apps/cloud-api::coordinator`, `newsystem-pos-sync-engine` | Phase 1 |
| `FR-07` | Refunds append `REFUND_IN` inventory movements and balanced compensating journals without altering historical sale or journal rows. | `apps/cloud-api::db::refund_sale`, `newsystem-pos-finance` | Phase 1 |
| `FR-08` | Reports verify live `SUM(debit) == SUM(credit)` and `SUM(inventory_movements) == inventory_balances` directly from D1. | `apps/cloud-api::db::get_financial_report_summary` | Phase 1 |
