CREATE TABLE customers (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    name TEXT NOT NULL,
    phone TEXT,
    member_code TEXT COLLATE NOCASE,
    note TEXT,
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
    created_by TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL,
    actor_id TEXT NOT NULL REFERENCES users(id),
    device_id TEXT NOT NULL REFERENCES devices(id),
    updated_at TEXT NOT NULL,
    mutation_key TEXT NOT NULL,
    UNIQUE (merchant_id, outlet_id, id),
    UNIQUE (merchant_id, outlet_id, member_code)
);

CREATE TABLE customer_receivables (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL,
    outlet_id TEXT NOT NULL,
    customer_id TEXT NOT NULL,
    reference TEXT NOT NULL COLLATE NOCASE,
    amount_idr INTEGER NOT NULL CHECK (amount_idr BETWEEN 1 AND 1000000000000),
    due_on TEXT NOT NULL,
    created_by TEXT NOT NULL REFERENCES users(id),
    actor_id TEXT NOT NULL REFERENCES users(id),
    device_id TEXT NOT NULL REFERENCES devices(id),
    created_at TEXT NOT NULL,
    paid_at TEXT,
    UNIQUE (merchant_id, outlet_id, customer_id, reference),
    FOREIGN KEY (merchant_id, outlet_id, customer_id) REFERENCES customers(merchant_id, outlet_id, id)
);
CREATE INDEX customer_receivables_due ON customer_receivables(merchant_id, outlet_id, due_on, id);
CREATE INDEX customer_receivables_contact ON customer_receivables(merchant_id, outlet_id, customer_id, due_on, id);

CREATE TRIGGER customer_created AFTER INSERT ON customers
BEGIN
    INSERT INTO audit_events (id,merchant_id,outlet_id,actor_user_id,device_id,action,entity_type,entity_id,details_json,created_at)
    VALUES ('customer-created:' || NEW.id,NEW.merchant_id,NEW.outlet_id,NEW.actor_id,NEW.device_id,
        'CUSTOMER_CREATED','customer',NEW.id,json_object('membership_active',NEW.member_code IS NOT NULL),NEW.created_at);
END;

CREATE TRIGGER customer_updated AFTER UPDATE OF revision ON customers
WHEN OLD.revision <> NEW.revision
BEGIN
    INSERT INTO audit_events (id,merchant_id,outlet_id,actor_user_id,device_id,action,entity_type,entity_id,details_json,created_at)
    VALUES ('customer-updated:' || NEW.id || ':' || NEW.revision,NEW.merchant_id,NEW.outlet_id,NEW.actor_id,NEW.device_id,
        'CUSTOMER_UPDATED','customer',NEW.id,json_object('revision',NEW.revision,'membership_active',NEW.member_code IS NOT NULL),NEW.updated_at);
END;

CREATE TRIGGER customer_receivable_created AFTER INSERT ON customer_receivables
BEGIN
    INSERT INTO audit_events (id,merchant_id,outlet_id,actor_user_id,device_id,action,entity_type,entity_id,details_json,created_at)
    VALUES ('customer-receivable-created:' || NEW.id,NEW.merchant_id,NEW.outlet_id,NEW.actor_id,NEW.device_id,
        'CUSTOMER_RECEIVABLE_CREATED','customer_receivable',NEW.id,json_object('amount_idr',NEW.amount_idr,'due_on',NEW.due_on),NEW.created_at);
END;

CREATE TRIGGER customer_receivable_paid AFTER UPDATE OF paid_at ON customer_receivables
WHEN OLD.paid_at IS NULL AND NEW.paid_at IS NOT NULL
BEGIN
    INSERT INTO audit_events (id,merchant_id,outlet_id,actor_user_id,device_id,action,entity_type,entity_id,details_json,created_at)
    VALUES ('customer-receivable-paid:' || NEW.id,NEW.merchant_id,NEW.outlet_id,NEW.actor_id,NEW.device_id,
        'CUSTOMER_RECEIVABLE_PAID','customer_receivable',NEW.id,json_object('amount_idr',NEW.amount_idr),NEW.paid_at);
END;
