# New System POS — Inventory Engine Specification

See [FINANCIAL_ENGINE.md](FINANCIAL_ENGINE.md) for paired accounting entries.

- **Precision**: Integer milli-units (`QuantityMilli(i64)`, `1_000 = 1.000` unit) supporting discrete retail items (`pcs`), F&B portions, and fractional laundry weights (`kg`) without float drift.
- **Append-Only Movements**: `OPENING`, `SALE_OUT`, `REFUND_IN`, `PURCHASE_IN`, `ADJUSTMENT_IN`, `ADJUSTMENT_OUT` validated by `newsystem-pos-inventory::ValidatedMovement` enforcing strict sign invariants.
- **Atomic Balance Derivation**: Every movement updates `inventory_balances.quantity_milli = quantity_milli + delta` inside the exact same D1 batch transaction — zero read-modify-write races.
- **Continuous Reconciliation**: `GET /api/v1/reports/summary` checks `SUM(inventory_movements.quantity_delta_milli) == inventory_balances.quantity_milli` across all outlet SKUs on every report read.
