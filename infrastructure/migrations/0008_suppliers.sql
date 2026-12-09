CREATE TABLE suppliers (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    code TEXT NOT NULL,
    name TEXT NOT NULL,
    contact_name TEXT,
    email TEXT,
    phone TEXT,
    note TEXT,
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    actor_id TEXT NOT NULL REFERENCES users(id),
    device_id TEXT NOT NULL REFERENCES devices(id),
    mutation_key TEXT NOT NULL,
    UNIQUE (merchant_id, outlet_id, code)
);

CREATE TRIGGER supplier_audit_create AFTER INSERT ON suppliers
BEGIN
    INSERT INTO audit_events (id, merchant_id, outlet_id, actor_user_id, device_id, action,
        entity_type, entity_id, details_json, created_at)
    VALUES ('supplier-created:' || NEW.id, NEW.merchant_id, NEW.outlet_id, NEW.actor_id, NEW.device_id,
        'SUPPLIER_CREATED', 'supplier', NEW.id, json_object('code', NEW.code, 'revision', NEW.revision), NEW.created_at);
END;

CREATE TRIGGER supplier_audit_change AFTER UPDATE OF revision ON suppliers
BEGIN
    INSERT INTO audit_events (id, merchant_id, outlet_id, actor_user_id, device_id, action,
        entity_type, entity_id, details_json, created_at)
    VALUES ('supplier-updated:' || NEW.id || ':' || NEW.mutation_key, NEW.merchant_id, NEW.outlet_id, NEW.actor_id, NEW.device_id,
        CASE WHEN OLD.active <> NEW.active THEN CASE WHEN NEW.active = 1 THEN 'SUPPLIER_REACTIVATED' ELSE 'SUPPLIER_ARCHIVED' END
            ELSE 'SUPPLIER_UPDATED' END,
        'supplier', NEW.id, json_object('code', NEW.code, 'revision', NEW.revision), NEW.updated_at);
END;
