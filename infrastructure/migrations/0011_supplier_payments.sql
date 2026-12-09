CREATE TABLE supplier_payment_entries (
    id TEXT PRIMARY KEY NOT NULL,
    order_id TEXT NOT NULL REFERENCES purchase_orders(id),
    amount_idr INTEGER NOT NULL CHECK (amount_idr BETWEEN 1 AND 9007199254740991),
    bank_reference TEXT NOT NULL COLLATE NOCASE CHECK (length(bank_reference) BETWEEN 1 AND 100),
    reverses_id TEXT REFERENCES supplier_payment_entries(id),
    reversal_reason TEXT CHECK (length(reversal_reason) BETWEEN 1 AND 200),
    actor_id TEXT NOT NULL REFERENCES users(id),
    device_id TEXT NOT NULL REFERENCES devices(id),
    recorded_at TEXT NOT NULL,
    CHECK ((reverses_id IS NULL) = (reversal_reason IS NULL))
);
CREATE INDEX supplier_payments_history ON supplier_payment_entries(order_id,recorded_at DESC,id DESC);
CREATE INDEX supplier_payments_bank_reference ON supplier_payment_entries(order_id,bank_reference) WHERE reverses_id IS NULL;
CREATE UNIQUE INDEX supplier_payment_unique_reversal ON supplier_payment_entries(reverses_id);
CREATE INDEX purchase_orders_received_history ON purchase_orders(merchant_id,outlet_id,received_at DESC,id DESC)
WHERE status='RECEIVED' AND total_idr>0;

CREATE TRIGGER supplier_payment_permission BEFORE INSERT ON supplier_payment_entries
BEGIN
    SELECT CASE WHEN NOT EXISTS (
        SELECT 1 FROM purchase_orders o JOIN purchase_receipts r ON r.order_id=o.id
        JOIN users u ON u.id=NEW.actor_id AND u.active=1 AND u.role IN ('owner','admin','finance')
        JOIN devices d ON d.id=NEW.device_id AND d.user_id=u.id AND d.revoked_at IS NULL
        WHERE o.id=NEW.order_id AND o.status='RECEIVED' AND o.total_idr>0
          AND u.merchant_id=o.merchant_id AND u.outlet_id=o.outlet_id
          AND d.merchant_id=o.merchant_id AND d.outlet_id=o.outlet_id
    ) THEN RAISE(ABORT,'supplier_payment_ineligible') END;
END;

CREATE TRIGGER supplier_payment_amount BEFORE INSERT ON supplier_payment_entries
WHEN NEW.reverses_id IS NULL
BEGIN
    SELECT CASE WHEN EXISTS (
        SELECT 1 FROM supplier_payment_entries p WHERE p.order_id=NEW.order_id AND p.reverses_id IS NULL
          AND p.bank_reference=NEW.bank_reference
          AND NOT EXISTS (SELECT 1 FROM supplier_payment_entries r WHERE r.reverses_id=p.id)
    ) THEN RAISE(ABORT,'supplier_payment_reference_used') END;
    SELECT CASE WHEN NEW.amount_idr > (
        SELECT o.total_idr-COALESCE((SELECT SUM(CASE WHEN p.reverses_id IS NULL THEN p.amount_idr ELSE -p.amount_idr END)
            FROM supplier_payment_entries p WHERE p.order_id=o.id),0)
        FROM purchase_orders o WHERE o.id=NEW.order_id
    ) THEN RAISE(ABORT,'supplier_payment_exceeds_balance') END;
END;

CREATE TRIGGER supplier_payment_reversal BEFORE INSERT ON supplier_payment_entries
WHEN NEW.reverses_id IS NOT NULL
BEGIN
    SELECT CASE WHEN NOT EXISTS (
        SELECT 1 FROM supplier_payment_entries p WHERE p.id=NEW.reverses_id AND p.order_id=NEW.order_id
          AND p.reverses_id IS NULL AND p.amount_idr=NEW.amount_idr AND p.bank_reference=NEW.bank_reference
    ) THEN RAISE(ABORT,'supplier_payment_reversal_ineligible') END;
END;

CREATE TRIGGER supplier_payment_audit AFTER INSERT ON supplier_payment_entries
BEGIN
    INSERT INTO audit_events (id,merchant_id,outlet_id,actor_user_id,device_id,action,entity_type,entity_id,details_json,created_at)
    SELECT 'supplier-payment:' || NEW.id,o.merchant_id,o.outlet_id,NEW.actor_id,NEW.device_id,
        CASE WHEN NEW.reverses_id IS NULL THEN 'SUPPLIER_PAYMENT_RECORDED' ELSE 'SUPPLIER_PAYMENT_REVERSED' END,
        'supplier_payable',o.id,json_object('payment_id',NEW.id,'amount_idr',NEW.amount_idr,'reverses_id',NEW.reverses_id),NEW.recorded_at
    FROM purchase_orders o WHERE o.id=NEW.order_id;
END;

CREATE TRIGGER supplier_payment_append_only_update BEFORE UPDATE ON supplier_payment_entries
BEGIN SELECT RAISE(ABORT,'supplier_payment_entries_append_only'); END;
CREATE TRIGGER supplier_payment_append_only_delete BEFORE DELETE ON supplier_payment_entries
BEGIN SELECT RAISE(ABORT,'supplier_payment_entries_append_only'); END;
