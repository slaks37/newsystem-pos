CREATE TABLE operating_expenses (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    amount_idr INTEGER NOT NULL CHECK (amount_idr BETWEEN 1 AND 1000000000000),
    category TEXT NOT NULL CHECK (category IN ('RENT','UTILITIES','SUPPLIES','TRANSPORT','SERVICES','OTHER')),
    funding TEXT NOT NULL CHECK (funding IN ('BANK','PAYABLE')),
    description TEXT NOT NULL CHECK (length(description) BETWEEN 1 AND 200),
    document_reference TEXT NOT NULL CHECK (length(document_reference) BETWEEN 1 AND 100),
    actor_id TEXT NOT NULL REFERENCES users(id),
    device_id TEXT NOT NULL REFERENCES devices(id),
    recorded_at TEXT NOT NULL
);
CREATE INDEX operating_expenses_outlet ON operating_expenses(merchant_id,outlet_id,recorded_at DESC,id DESC);

CREATE TABLE expense_reversals (
    id TEXT PRIMARY KEY NOT NULL,
    expense_id TEXT UNIQUE NOT NULL REFERENCES operating_expenses(id),
    reason TEXT NOT NULL CHECK (length(reason) BETWEEN 1 AND 200),
    actor_id TEXT NOT NULL REFERENCES users(id),
    device_id TEXT NOT NULL REFERENCES devices(id),
    recorded_at TEXT NOT NULL
);

CREATE TRIGGER expense_entry_permission BEFORE INSERT ON operating_expenses
BEGIN
    SELECT CASE WHEN NOT EXISTS (
        SELECT 1 FROM users u JOIN devices d ON d.id=NEW.device_id AND d.user_id=u.id AND d.revoked_at IS NULL
        WHERE u.id=NEW.actor_id AND u.active=1 AND u.role IN ('owner','admin','finance')
          AND u.merchant_id=NEW.merchant_id AND u.outlet_id=NEW.outlet_id
          AND d.merchant_id=NEW.merchant_id AND d.outlet_id=NEW.outlet_id
    ) THEN RAISE(ABORT,'expense_actor_ineligible') END;
END;

CREATE TRIGGER expense_reversal_permission BEFORE INSERT ON expense_reversals
BEGIN
    SELECT CASE WHEN NOT EXISTS (
        SELECT 1 FROM operating_expenses e
        JOIN users u ON u.id=NEW.actor_id AND u.active=1 AND u.role IN ('owner','admin','finance')
        JOIN devices d ON d.id=NEW.device_id AND d.user_id=u.id AND d.revoked_at IS NULL
        WHERE e.id=NEW.expense_id AND u.merchant_id=e.merchant_id AND u.outlet_id=e.outlet_id
          AND d.merchant_id=e.merchant_id AND d.outlet_id=e.outlet_id
    ) THEN RAISE(ABORT,'expense_actor_ineligible') END;
END;

CREATE TRIGGER expense_entry_audit AFTER INSERT ON operating_expenses
BEGIN
    INSERT INTO audit_events (id,merchant_id,outlet_id,actor_user_id,device_id,action,entity_type,entity_id,details_json,created_at)
    VALUES ('expense-recorded:' || NEW.id,NEW.merchant_id,NEW.outlet_id,NEW.actor_id,NEW.device_id,
        'EXPENSE_RECORDED','operating_expense',NEW.id,json_object('amount_idr',NEW.amount_idr,'funding',NEW.funding),NEW.recorded_at);
END;

CREATE TRIGGER expense_reversal_audit AFTER INSERT ON expense_reversals
BEGIN
    INSERT INTO audit_events (id,merchant_id,outlet_id,actor_user_id,device_id,action,entity_type,entity_id,details_json,created_at)
    SELECT 'expense-reversal:' || NEW.id,e.merchant_id,e.outlet_id,NEW.actor_id,NEW.device_id,
        'EXPENSE_REVERSED','operating_expense',e.id,json_object('amount_idr',e.amount_idr,'reversal_id',NEW.id),NEW.recorded_at
    FROM operating_expenses e WHERE e.id=NEW.expense_id;
END;

CREATE TRIGGER expense_entry_no_update BEFORE UPDATE ON operating_expenses
BEGIN SELECT RAISE(ABORT,'operating_expenses_append_only'); END;
CREATE TRIGGER expense_entry_no_delete BEFORE DELETE ON operating_expenses
BEGIN SELECT RAISE(ABORT,'operating_expenses_append_only'); END;
CREATE TRIGGER expense_reversal_no_update BEFORE UPDATE ON expense_reversals
BEGIN SELECT RAISE(ABORT,'expense_reversals_append_only'); END;
CREATE TRIGGER expense_reversal_no_delete BEFORE DELETE ON expense_reversals
BEGIN SELECT RAISE(ABORT,'expense_reversals_append_only'); END;
