# New System POS — Conflict Resolution Policy Matrix

Implemented in `crates/domain/src/lib.rs` (`conflict_policy_for`) and `crates/inventory/src/lib.rs` (`evaluate_stock_deduction`).

| Domain | Strategy | Offline Negative/Race Handling |
|---|---|---|
| Sales | Append-only transactions (`UNIQUE (merchant_id, idempotency_key)`) | Completed offline sales are NEVER silently discarded |
| Payments | Idempotency + verified vs manual state separation | Digital QRIS cannot auto-verify offline |
| Inventory | Append-only movement ledger (`inventory_movements`) | Offline negative stock commits and raises `risk_incidents` (`NEGATIVE_STOCK_OFFLINE`) + `reconciliation_required = 1` |
| Finance | Balanced double-entry journals (`CHECK debit = credit`) | Immutable; corrections via linked reversal journals |
| Products | Optimistic concurrency (`version` integer) | Stale catalog edits require merge/refresh |
| Bookings / Tables (Phase 5) | Atomic coordinator reservation | Restricted when fully disconnected |
