CREATE TABLE purchase_orders (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    supplier_id TEXT NOT NULL REFERENCES suppliers(id),
    supplier_code TEXT NOT NULL,
    supplier_name TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'APPROVED', 'RECEIVED', 'CANCELLED')),
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
    note TEXT NOT NULL,
    total_idr INTEGER NOT NULL CHECK (total_idr >= 0),
    created_by TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL,
    approved_at TEXT,
    approved_by TEXT REFERENCES users(id),
    received_at TEXT,
    actor_id TEXT NOT NULL REFERENCES users(id),
    device_id TEXT NOT NULL REFERENCES devices(id),
    state_key TEXT NOT NULL,
    state_at TEXT NOT NULL
);
CREATE INDEX purchase_orders_outlet ON purchase_orders(merchant_id, outlet_id, created_at DESC, id DESC);
CREATE INDEX purchase_orders_supplier ON purchase_orders(supplier_id, created_at DESC);
CREATE TABLE purchase_order_lines (
    order_id TEXT NOT NULL REFERENCES purchase_orders(id),
    product_id TEXT NOT NULL REFERENCES products(id),
    sku TEXT NOT NULL,
    name TEXT NOT NULL,
    unit TEXT NOT NULL,
    quantity_milli INTEGER NOT NULL CHECK (quantity_milli BETWEEN 1 AND 1000000000000),
    unit_cost_idr INTEGER NOT NULL CHECK (unit_cost_idr BETWEEN 0 AND 1000000000000),
    line_total_idr INTEGER NOT NULL CHECK (line_total_idr >= 0),
    PRIMARY KEY (order_id, product_id)
);

CREATE TABLE purchase_receipts (
    id TEXT PRIMARY KEY NOT NULL,
    order_id TEXT UNIQUE NOT NULL REFERENCES purchase_orders(id),
    expected_revision INTEGER NOT NULL,
    document_reference TEXT NOT NULL,
    snapshot_json TEXT NOT NULL CHECK (json_valid(snapshot_json) AND json_type(snapshot_json) = 'array'),
    actor_id TEXT NOT NULL REFERENCES users(id),
    device_id TEXT NOT NULL REFERENCES devices(id),
    received_at TEXT NOT NULL
);

CREATE TRIGGER purchase_order_created AFTER INSERT ON purchase_orders
BEGIN
    INSERT INTO audit_events (id,merchant_id,outlet_id,actor_user_id,device_id,action,entity_type,entity_id,details_json,created_at)
    VALUES ('purchase-created:' || NEW.id,NEW.merchant_id,NEW.outlet_id,NEW.actor_id,NEW.device_id,
        'PURCHASE_ORDER_CREATED','purchase_order',NEW.id,json_object('supplier_id',NEW.supplier_id,'total_idr',NEW.total_idr),NEW.created_at);
END;
CREATE TRIGGER purchase_order_state AFTER UPDATE OF status ON purchase_orders
WHEN OLD.status <> NEW.status
BEGIN
    INSERT INTO audit_events (id,merchant_id,outlet_id,actor_user_id,device_id,action,entity_type,entity_id,details_json,created_at)
    VALUES ('purchase-state:' || NEW.id || ':' || NEW.state_key,NEW.merchant_id,NEW.outlet_id,NEW.actor_id,NEW.device_id,
        'PURCHASE_ORDER_' || NEW.status,'purchase_order',NEW.id,json_object('revision',NEW.revision,'total_idr',NEW.total_idr),NEW.state_at);
END;

CREATE TRIGGER purchase_receipt_guard BEFORE INSERT ON purchase_receipts
BEGIN
    SELECT CASE WHEN NOT EXISTS (
        SELECT 1 FROM purchase_orders o JOIN users u ON u.id = NEW.actor_id AND u.active = 1
        JOIN devices d ON d.id = NEW.device_id AND d.user_id = u.id AND d.revoked_at IS NULL
        WHERE o.id = NEW.order_id AND o.status = 'APPROVED' AND o.revision = NEW.expected_revision
          AND u.merchant_id = o.merchant_id AND u.outlet_id = o.outlet_id
          AND d.merchant_id = o.merchant_id AND d.outlet_id = o.outlet_id
          AND u.role IN ('owner','admin','outlet_manager','warehouse')
    ) THEN RAISE(ABORT, 'purchase_receipt_not_eligible') END;
    SELECT CASE WHEN EXISTS (
        SELECT 1 FROM purchase_order_lines l JOIN purchase_orders o ON o.id = l.order_id
        LEFT JOIN products p ON p.id = l.product_id AND p.merchant_id=o.merchant_id AND p.outlet_id=o.outlet_id AND p.active=1
        LEFT JOIN inventory_balances b ON b.product_id = p.id AND b.merchant_id = o.merchant_id AND b.outlet_id = o.outlet_id
        LEFT JOIN json_each(NEW.snapshot_json) x ON json_extract(x.value, '$.product_id')=l.product_id
        WHERE l.order_id=NEW.order_id AND (
          b.quantity_milli IS NULL OR b.quantity_milli IS NOT json_extract(x.value,'$.prior_milli') OR
          b.updated_at IS NOT json_extract(x.value,'$.balance_updated_at') OR
          p.cost_idr IS NOT json_extract(x.value,'$.prior_cost_idr') OR
          p.version IS NOT json_extract(x.value,'$.product_version'))
    ) THEN RAISE(ABORT, 'purchase_inventory_changed') END;
END;

CREATE TRIGGER purchase_receipt_inventory AFTER INSERT ON purchase_receipts
BEGIN
    INSERT INTO inventory_movements (id,merchant_id,outlet_id,product_id,movement_type,quantity_delta_milli,unit_cost_idr,
        reference_id,note,actor_user_id,created_at)
    SELECT json_extract(x.value,'$.movement_id'),o.merchant_id,o.outlet_id,l.product_id,'PURCHASE_IN',
        l.quantity_milli,l.unit_cost_idr,o.id,NEW.document_reference,NEW.actor_id,NEW.received_at
    FROM purchase_orders o JOIN purchase_order_lines l ON l.order_id=o.id
    JOIN json_each(NEW.snapshot_json) x ON json_extract(x.value,'$.product_id')=l.product_id
    WHERE o.id=NEW.order_id;

    UPDATE inventory_balances AS b SET quantity_milli = quantity_milli + (
        SELECT l.quantity_milli FROM purchase_order_lines l WHERE l.order_id=NEW.order_id AND l.product_id=b.product_id
    ), updated_at = NEW.received_at
    WHERE (b.merchant_id,b.outlet_id,b.product_id) IN (
        SELECT o.merchant_id,o.outlet_id,l.product_id
        FROM purchase_orders o JOIN purchase_order_lines l ON l.order_id=o.id WHERE o.id=NEW.order_id
    );

    UPDATE products AS p SET cost_idr=(
        SELECT json_extract(x.value,'$.new_cost_idr') FROM json_each(NEW.snapshot_json) x
        WHERE json_extract(x.value,'$.product_id')=p.id
    ), version=version+1, updated_at=NEW.received_at
    WHERE p.id IN (SELECT l.product_id FROM purchase_order_lines l WHERE l.order_id=NEW.order_id);

    UPDATE purchase_orders SET status='RECEIVED',revision=revision+1,received_at=NEW.received_at,
        actor_id=NEW.actor_id,device_id=NEW.device_id,state_key=NEW.id,state_at=NEW.received_at WHERE id=NEW.order_id;
END;
