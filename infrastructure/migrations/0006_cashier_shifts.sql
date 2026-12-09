CREATE TABLE cashier_shifts (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    cashier_user_id TEXT NOT NULL REFERENCES users(id),
    opened_device_id TEXT NOT NULL REFERENCES devices(id),
    status TEXT NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN', 'REVIEW', 'CLOSED')),
    opening_cash_idr INTEGER NOT NULL CHECK (opening_cash_idr BETWEEN 0 AND 1000000000000),
    sales_idr INTEGER NOT NULL DEFAULT 0 CHECK (sales_idr BETWEEN 0 AND 1000000000000000),
    refunds_idr INTEGER NOT NULL DEFAULT 0 CHECK (refunds_idr BETWEEN 0 AND 1000000000000000),
    deposits_idr INTEGER NOT NULL DEFAULT 0 CHECK (deposits_idr BETWEEN 0 AND 1000000000000000),
    withdrawals_idr INTEGER NOT NULL DEFAULT 0 CHECK (withdrawals_idr BETWEEN 0 AND 1000000000000000),
    late_sales_idr INTEGER NOT NULL DEFAULT 0 CHECK (late_sales_idr BETWEEN 0 AND 1000000000000000),
    opened_at TEXT NOT NULL,
    closed_at TEXT,
    closed_device_id TEXT REFERENCES devices(id),
    actual_cash_idr INTEGER CHECK (actual_cash_idr BETWEEN 0 AND 1000000000000),
    closing_expected_idr INTEGER,
    close_key TEXT,
    approved_at TEXT,
    approved_by_user_id TEXT REFERENCES users(id),
    approved_device_id TEXT REFERENCES devices(id),
    approval_note TEXT,
    approval_key TEXT,
    CHECK ((status = 'OPEN' AND actual_cash_idr IS NULL AND closing_expected_idr IS NULL AND closed_at IS NULL)
        OR (status <> 'OPEN' AND actual_cash_idr IS NOT NULL AND closing_expected_idr IS NOT NULL AND closed_at IS NOT NULL))
);
CREATE UNIQUE INDEX cashier_one_open_shift ON cashier_shifts(merchant_id, outlet_id, cashier_user_id) WHERE status = 'OPEN';
CREATE INDEX cashier_shifts_outlet_history ON cashier_shifts(merchant_id, outlet_id, opened_at DESC, id DESC);
CREATE INDEX cashier_shifts_user_history ON cashier_shifts(merchant_id, outlet_id, cashier_user_id, opened_at DESC, id DESC);

CREATE TABLE cashier_shift_entries (
    id TEXT PRIMARY KEY NOT NULL,
    shift_id TEXT NOT NULL REFERENCES cashier_shifts(id),
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    actor_user_id TEXT NOT NULL REFERENCES users(id),
    device_id TEXT NOT NULL REFERENCES devices(id),
    kind TEXT NOT NULL CHECK (kind IN ('SALE', 'REFUND', 'DEPOSIT', 'WITHDRAWAL')),
    amount_idr INTEGER NOT NULL CHECK (amount_idr BETWEEN 1 AND 1000000000000000),
    transaction_id TEXT REFERENCES sales_transactions(id),
    late INTEGER NOT NULL DEFAULT 0 CHECK (late IN (0, 1)),
    note TEXT,
    created_at TEXT NOT NULL,
    CHECK (late = 0 OR kind = 'SALE'),
    CHECK ((kind IN ('SALE', 'REFUND') AND transaction_id IS NOT NULL)
        OR (kind IN ('DEPOSIT', 'WITHDRAWAL') AND transaction_id IS NULL AND note IS NOT NULL))
);
CREATE INDEX cashier_entries_history ON cashier_shift_entries(shift_id, created_at DESC, id DESC);
CREATE UNIQUE INDEX cashier_entry_transaction ON cashier_shift_entries(merchant_id, kind, transaction_id)
WHERE transaction_id IS NOT NULL;

CREATE TRIGGER cashier_shift_entry_guard BEFORE INSERT ON cashier_shift_entries
BEGIN
    SELECT CASE WHEN NOT EXISTS (
        SELECT 1 FROM cashier_shifts s WHERE s.id = NEW.shift_id
          AND s.merchant_id = NEW.merchant_id AND s.outlet_id = NEW.outlet_id
          AND s.cashier_user_id = NEW.actor_user_id
          AND ((s.status = 'OPEN' AND NEW.late = 0) OR (s.status <> 'OPEN' AND NEW.late = 1))
    ) THEN RAISE(ABORT, 'cashier_shift_not_eligible') END;
    SELECT CASE WHEN NEW.kind = 'WITHDRAWAL' AND NEW.amount_idr > (
        SELECT opening_cash_idr + sales_idr + deposits_idr - refunds_idr - withdrawals_idr
        FROM cashier_shifts WHERE id = NEW.shift_id
    ) THEN RAISE(ABORT, 'cashier_drawer_insufficient_cash') END;
END;

CREATE TRIGGER cashier_shift_entry_apply AFTER INSERT ON cashier_shift_entries
BEGIN
    UPDATE cashier_shifts SET
        sales_idr = sales_idr + CASE WHEN NEW.kind = 'SALE' AND NEW.late = 0 THEN NEW.amount_idr ELSE 0 END,
        refunds_idr = refunds_idr + CASE WHEN NEW.kind = 'REFUND' THEN NEW.amount_idr ELSE 0 END,
        deposits_idr = deposits_idr + CASE WHEN NEW.kind = 'DEPOSIT' THEN NEW.amount_idr ELSE 0 END,
        withdrawals_idr = withdrawals_idr + CASE WHEN NEW.kind = 'WITHDRAWAL' THEN NEW.amount_idr ELSE 0 END,
        late_sales_idr = late_sales_idr + CASE WHEN NEW.late = 1 THEN NEW.amount_idr ELSE 0 END
    WHERE id = NEW.shift_id;
    INSERT INTO audit_events (id, merchant_id, outlet_id, actor_user_id, device_id, action, entity_type, entity_id, details_json, created_at)
    VALUES ('drawer-entry:' || NEW.id, NEW.merchant_id, NEW.outlet_id, NEW.actor_user_id, NEW.device_id,
        'DRAWER_' || NEW.kind, 'cashier_shift', NEW.shift_id,
        json_object('amount_idr', NEW.amount_idr, 'transaction_id', NEW.transaction_id, 'late', NEW.late, 'note', NEW.note), NEW.created_at);
END;
CREATE TRIGGER cashier_shift_entry_no_update BEFORE UPDATE ON cashier_shift_entries
BEGIN
    SELECT RAISE(ABORT, 'cashier_shift_entries_append_only');
END;
CREATE TRIGGER cashier_shift_entry_no_delete BEFORE DELETE ON cashier_shift_entries
BEGIN
    SELECT RAISE(ABORT, 'cashier_shift_entries_append_only');
END;

CREATE TRIGGER cashier_shift_audit_open AFTER INSERT ON cashier_shifts
BEGIN
    INSERT INTO audit_events (id, merchant_id, outlet_id, actor_user_id, device_id, action, entity_type, entity_id, details_json, created_at)
    VALUES ('drawer-open:' || NEW.id, NEW.merchant_id, NEW.outlet_id, NEW.cashier_user_id, NEW.opened_device_id,
        'SHIFT_OPENED', 'cashier_shift', NEW.id, json_object('opening_cash_idr', NEW.opening_cash_idr), NEW.opened_at);
END;
CREATE TRIGGER cashier_shift_audit_close AFTER UPDATE OF status ON cashier_shifts
WHEN OLD.status = 'OPEN' AND NEW.status IN ('CLOSED', 'REVIEW')
BEGIN
    INSERT INTO audit_events (id, merchant_id, outlet_id, actor_user_id, device_id, action, entity_type, entity_id, details_json, created_at)
    VALUES ('drawer-close:' || NEW.id, NEW.merchant_id, NEW.outlet_id, NEW.cashier_user_id, NEW.closed_device_id,
        'SHIFT_CLOSED', 'cashier_shift', NEW.id,
        json_object('expected_idr', NEW.closing_expected_idr, 'actual_idr', NEW.actual_cash_idr,
                    'difference_idr', NEW.actual_cash_idr - NEW.closing_expected_idr, 'status', NEW.status), NEW.closed_at);
END;
CREATE TRIGGER cashier_shift_audit_approval AFTER UPDATE OF status ON cashier_shifts
WHEN OLD.status = 'REVIEW' AND NEW.status = 'CLOSED'
BEGIN
    INSERT INTO audit_events (id, merchant_id, outlet_id, actor_user_id, device_id, action, entity_type, entity_id, details_json, created_at)
    VALUES ('drawer-approve:' || NEW.id, NEW.merchant_id, NEW.outlet_id, NEW.approved_by_user_id, NEW.approved_device_id,
        'SHIFT_DISCREPANCY_APPROVED', 'cashier_shift', NEW.id,
        json_object('difference_idr', NEW.actual_cash_idr - NEW.closing_expected_idr, 'note', NEW.approval_note), NEW.approved_at);
END;
