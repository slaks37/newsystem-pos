-- New System POS D1 Migration 0001: Core Multi-Tenant POS, Inventory Ledger, Double-Entry Finance & Sync Outbox
-- Portable SQLite/D1 DDL (compatible with future PostgreSQL migration).
-- All monetary columns are INTEGER in Indonesian Rupiah minor units (zero IEEE-754 floats).
-- All quantity columns are INTEGER in milli-units (1 unit = 1000).

PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS merchants (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    sector TEXT NOT NULL CHECK (sector IN ('food_beverage', 'retail', 'laundry', 'carwash', 'salon')),
    currency TEXT NOT NULL DEFAULT 'IDR',
    timezone TEXT NOT NULL DEFAULT 'Asia/Jakarta',
    negative_stock_policy TEXT NOT NULL DEFAULT 'ALLOW_WITH_RECONCILIATION'
        CHECK (negative_stock_policy IN ('ALLOW_WITH_RECONCILIATION', 'BLOCK_WHEN_ONLINE_ALLOW_OFFLINE', 'STRICT_BLOCK')),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS outlets (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    name TEXT NOT NULL,
    address TEXT,
    receipt_counter INTEGER NOT NULL DEFAULT 0 CHECK (receipt_counter >= 0),
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_outlets_merchant ON outlets(merchant_id);

CREATE TABLE IF NOT EXISTS outlet_sync_state (
    outlet_id TEXT PRIMARY KEY NOT NULL REFERENCES outlets(id),
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    last_seq INTEGER NOT NULL DEFAULT 0 CHECK (last_seq >= 0),
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_outlet_sync_merchant ON outlet_sync_state(merchant_id, outlet_id);

CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    name TEXT NOT NULL,
    email TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN (
        'owner', 'admin', 'finance', 'outlet_manager', 'supervisor',
        'cashier', 'warehouse', 'kitchen', 'service_staff'
    )),
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_users_merchant_outlet ON users(merchant_id, outlet_id);

CREATE TABLE IF NOT EXISTS devices (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    user_id TEXT NOT NULL REFERENCES users(id),
    device_name TEXT NOT NULL,
    revoked_at TEXT,
    last_seen_at TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_devices_merchant_outlet ON devices(merchant_id, outlet_id);

CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    user_id TEXT NOT NULL REFERENCES users(id),
    device_id TEXT NOT NULL REFERENCES devices(id),
    expires_at TEXT NOT NULL,
    offline_valid_until TEXT NOT NULL,
    revoked_at TEXT,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_sessions_merchant_user ON sessions(merchant_id, user_id);

CREATE TABLE IF NOT EXISTS products (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    sku TEXT NOT NULL,
    barcode TEXT,
    name TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT 'Umum',
    unit TEXT NOT NULL DEFAULT 'pcs',
    price_idr INTEGER NOT NULL CHECK (price_idr >= 0),
    cost_idr INTEGER NOT NULL CHECK (cost_idr >= 0),
    min_stock_milli INTEGER NOT NULL DEFAULT 0 CHECK (min_stock_milli >= 0),
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (merchant_id, outlet_id, sku)
);
CREATE INDEX IF NOT EXISTS idx_products_merchant_outlet ON products(merchant_id, outlet_id, active);
CREATE INDEX IF NOT EXISTS idx_products_barcode ON products(merchant_id, outlet_id, barcode);

-- Materialized inventory balance updated atomically alongside append-only inventory_movements.
CREATE TABLE IF NOT EXISTS inventory_balances (
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    product_id TEXT NOT NULL REFERENCES products(id),
    quantity_milli INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (merchant_id, outlet_id, product_id)
);

-- Strictly append-only inventory ledger. Reconciliation invariant: SUM(quantity_delta_milli) == inventory_balances.quantity_milli.
CREATE TABLE IF NOT EXISTS inventory_movements (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    product_id TEXT NOT NULL REFERENCES products(id),
    movement_type TEXT NOT NULL CHECK (movement_type IN (
        'OPENING', 'SALE_OUT', 'REFUND_IN', 'PURCHASE_IN', 'ADJUSTMENT_IN', 'ADJUSTMENT_OUT'
    )),
    quantity_delta_milli INTEGER NOT NULL CHECK (quantity_delta_milli <> 0),
    unit_cost_idr INTEGER NOT NULL CHECK (unit_cost_idr >= 0),
    reference_id TEXT NOT NULL,
    note TEXT,
    actor_user_id TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_inv_mov_merchant_product ON inventory_movements(merchant_id, outlet_id, product_id, created_at);

CREATE TABLE IF NOT EXISTS sales_transactions (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    device_id TEXT NOT NULL REFERENCES devices(id),
    cashier_user_id TEXT NOT NULL REFERENCES users(id),
    idempotency_key TEXT NOT NULL,
    receipt_number TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('COMPLETED', 'REFUNDED')),
    payment_method TEXT NOT NULL DEFAULT 'CASH',
    payment_verification TEXT NOT NULL DEFAULT 'PAID_VERIFIED',
    subtotal_idr INTEGER NOT NULL CHECK (subtotal_idr >= 0),
    discount_idr INTEGER NOT NULL DEFAULT 0 CHECK (discount_idr >= 0),
    tax_idr INTEGER NOT NULL DEFAULT 0 CHECK (tax_idr >= 0),
    grand_total_idr INTEGER NOT NULL CHECK (grand_total_idr >= 0),
    total_cogs_idr INTEGER NOT NULL DEFAULT 0 CHECK (total_cogs_idr >= 0),
    gross_profit_idr INTEGER NOT NULL DEFAULT 0,
    cash_tendered_idr INTEGER NOT NULL CHECK (cash_tendered_idr >= 0),
    change_idr INTEGER NOT NULL CHECK (change_idr >= 0),
    was_offline INTEGER NOT NULL DEFAULT 0 CHECK (was_offline IN (0, 1)),
    reconciliation_required INTEGER NOT NULL DEFAULT 0 CHECK (reconciliation_required IN (0, 1)),
    note TEXT,
    outlet_seq INTEGER NOT NULL CHECK (outlet_seq >= 1),
    client_created_at TEXT NOT NULL,
    accepted_at TEXT NOT NULL,
    UNIQUE (merchant_id, idempotency_key)
);
CREATE INDEX IF NOT EXISTS idx_sales_merchant_outlet_time ON sales_transactions(merchant_id, outlet_id, accepted_at DESC);

CREATE TABLE IF NOT EXISTS sales_transaction_items (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    transaction_id TEXT NOT NULL REFERENCES sales_transactions(id),
    product_id TEXT NOT NULL REFERENCES products(id),
    sku TEXT NOT NULL,
    product_name TEXT NOT NULL,
    unit TEXT NOT NULL,
    quantity_milli INTEGER NOT NULL CHECK (quantity_milli > 0),
    unit_price_idr INTEGER NOT NULL CHECK (unit_price_idr >= 0),
    unit_cost_idr INTEGER NOT NULL CHECK (unit_cost_idr >= 0),
    discount_idr INTEGER NOT NULL DEFAULT 0 CHECK (discount_idr >= 0),
    line_total_idr INTEGER NOT NULL CHECK (line_total_idr >= 0),
    line_cogs_idr INTEGER NOT NULL CHECK (line_cogs_idr >= 0)
);
CREATE INDEX IF NOT EXISTS idx_sales_items_tx ON sales_transaction_items(merchant_id, transaction_id);

CREATE TABLE IF NOT EXISTS payments (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    transaction_id TEXT NOT NULL REFERENCES sales_transactions(id),
    method TEXT NOT NULL,
    verification_state TEXT NOT NULL,
    amount_idr INTEGER NOT NULL CHECK (amount_idr >= 0),
    tendered_idr INTEGER NOT NULL CHECK (tendered_idr >= 0),
    change_idr INTEGER NOT NULL CHECK (change_idr >= 0),
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_payments_merchant_tx ON payments(merchant_id, transaction_id);

-- Double-entry chart of accounts per merchant
CREATE TABLE IF NOT EXISTS accounts (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    code TEXT NOT NULL,
    name TEXT NOT NULL,
    category TEXT NOT NULL CHECK (category IN ('ASSET', 'LIABILITY', 'EQUITY', 'REVENUE', 'EXPENSE')),
    created_at TEXT NOT NULL,
    UNIQUE (merchant_id, code)
);
CREATE INDEX IF NOT EXISTS idx_accounts_merchant ON accounts(merchant_id, code);

-- Strictly append-only balanced double-entry journals (immutable; reversals create compensating entries).
CREATE TABLE IF NOT EXISTS journal_entries (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    entry_type TEXT NOT NULL,
    reference_id TEXT NOT NULL,
    description TEXT NOT NULL,
    total_debit_idr INTEGER NOT NULL CHECK (total_debit_idr >= 0),
    total_credit_idr INTEGER NOT NULL CHECK (total_credit_idr >= 0),
    created_at TEXT NOT NULL,
    CHECK (total_debit_idr = total_credit_idr)
);
CREATE INDEX IF NOT EXISTS idx_journals_merchant_outlet ON journal_entries(merchant_id, outlet_id, created_at DESC);

CREATE TABLE IF NOT EXISTS journal_lines (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id),
    account_code TEXT NOT NULL,
    debit_idr INTEGER NOT NULL DEFAULT 0 CHECK (debit_idr >= 0),
    credit_idr INTEGER NOT NULL DEFAULT 0 CHECK (credit_idr >= 0),
    CHECK ((debit_idr > 0 AND credit_idr = 0) OR (credit_idr > 0 AND debit_idr = 0))
);
CREATE INDEX IF NOT EXISTS idx_journal_lines_merchant_acct ON journal_lines(merchant_id, outlet_id, account_code);
CREATE INDEX IF NOT EXISTS idx_journal_lines_entry ON journal_lines(journal_entry_id);

-- Idempotency response ledger preventing duplicate authoritative mutations on retries/replays.
CREATE TABLE IF NOT EXISTS idempotency_keys (
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    idempotency_key TEXT NOT NULL,
    command_type TEXT NOT NULL,
    response_json TEXT NOT NULL,
    created_at TEXT NOT NULL,
    PRIMARY KEY (merchant_id, idempotency_key)
);

-- Durable monotonic event outbox enabling missed-event cursor recovery via GET /api/v1/sync/pull.
CREATE TABLE IF NOT EXISTS event_outbox (
    event_id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    outlet_seq INTEGER NOT NULL CHECK (outlet_seq >= 1),
    device_id TEXT NOT NULL,
    actor_id TEXT NOT NULL,
    event_type TEXT NOT NULL,
    schema_version INTEGER NOT NULL DEFAULT 1,
    entity_id TEXT NOT NULL,
    entity_version INTEGER NOT NULL DEFAULT 1,
    client_timestamp TEXT NOT NULL,
    accepted_at TEXT NOT NULL,
    idempotency_key TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    UNIQUE (merchant_id, outlet_id, outlet_seq)
);
CREATE INDEX IF NOT EXISTS idx_outbox_cursor ON event_outbox(merchant_id, outlet_id, outlet_seq ASC);

-- Tamper-evident append-only audit log and risk incident tracker.
CREATE TABLE IF NOT EXISTS audit_events (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    actor_user_id TEXT NOT NULL,
    device_id TEXT NOT NULL,
    action TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    details_json TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_audit_merchant_time ON audit_events(merchant_id, outlet_id, created_at DESC);

CREATE TABLE IF NOT EXISTS risk_incidents (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    severity TEXT NOT NULL CHECK (severity IN ('LOW', 'MEDIUM', 'HIGH')),
    category TEXT NOT NULL,
    summary TEXT NOT NULL,
    reference_id TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'REVIEWED', 'RESOLVED')),
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_risk_merchant_status ON risk_incidents(merchant_id, outlet_id, status);
