CREATE TABLE stocktakes (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    status TEXT NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'APPLIED', 'CANCELLED')),
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision > 0),
    note TEXT NOT NULL,
    created_by TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL,
    counted_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(counted_json) AND json_type(counted_json) = 'object'),
    last_edit_key TEXT,
    counted_by TEXT REFERENCES users(id),
    counting_device_id TEXT REFERENCES devices(id),
    counted_at TEXT
);
CREATE INDEX stocktakes_outlet_history ON stocktakes(merchant_id, outlet_id, created_at DESC, id DESC);

CREATE TABLE stocktake_lines (
    stocktake_id TEXT NOT NULL REFERENCES stocktakes(id),
    product_id TEXT NOT NULL REFERENCES products(id),
    sku TEXT NOT NULL,
    name TEXT NOT NULL,
    unit TEXT NOT NULL,
    book_milli INTEGER NOT NULL,
    unit_cost_idr INTEGER NOT NULL CHECK (unit_cost_idr >= 0),
    balance_updated_at TEXT NOT NULL,
    movement_id TEXT NOT NULL UNIQUE,
    PRIMARY KEY (stocktake_id, product_id)
);

CREATE TABLE stocktake_postings (
    id TEXT PRIMARY KEY NOT NULL,
    stocktake_id TEXT UNIQUE NOT NULL REFERENCES stocktakes(id),
    action TEXT NOT NULL CHECK (action IN ('APPLIED', 'CANCELLED')),
    expected_revision INTEGER NOT NULL,
    actor_id TEXT NOT NULL REFERENCES users(id),
    device_id TEXT NOT NULL REFERENCES devices(id),
    created_at TEXT NOT NULL
);

CREATE TRIGGER stocktake_posting_guard BEFORE INSERT ON stocktake_postings
BEGIN
    SELECT CASE WHEN NOT EXISTS (
        SELECT 1 FROM stocktakes s JOIN users u ON u.id = NEW.actor_id
        JOIN devices d ON d.id = NEW.device_id
        WHERE s.id = NEW.stocktake_id AND s.status = 'DRAFT' AND s.revision = NEW.expected_revision
          AND u.active = 1 AND u.merchant_id = s.merchant_id AND u.outlet_id = s.outlet_id
          AND u.role IN ('owner', 'admin', 'outlet_manager', 'warehouse')
          AND d.user_id = u.id AND d.merchant_id = s.merchant_id AND d.outlet_id = s.outlet_id AND d.revoked_at IS NULL
    ) THEN RAISE(ABORT, 'stocktake_revision_conflict') END;
    SELECT CASE WHEN NEW.action = 'APPLIED' AND EXISTS (
        SELECT 1 FROM stocktake_lines l JOIN stocktakes s ON s.id = l.stocktake_id
        LEFT JOIN json_each(s.counted_json) q ON q.key = l.product_id
        WHERE l.stocktake_id = NEW.stocktake_id
          AND (q.value IS NULL OR q.type <> 'integer' OR q.value NOT BETWEEN 0 AND 1000000000000)
    ) THEN RAISE(ABORT, 'stocktake_incomplete') END;
    SELECT CASE WHEN NEW.action = 'APPLIED' AND EXISTS (
        SELECT 1 FROM stocktake_lines l JOIN stocktakes s ON s.id = l.stocktake_id
        LEFT JOIN inventory_balances b ON b.merchant_id = s.merchant_id AND b.outlet_id = s.outlet_id AND b.product_id = l.product_id
        JOIN products p ON p.id = l.product_id
        WHERE l.stocktake_id = NEW.stocktake_id
          AND (b.quantity_milli IS NOT l.book_milli OR b.updated_at IS NOT l.balance_updated_at
               OR p.cost_idr IS NOT l.unit_cost_idr OR p.active <> 1)
    ) THEN RAISE(ABORT, 'stocktake_inventory_changed') END;
END;

CREATE TRIGGER stocktake_posting_inventory AFTER INSERT ON stocktake_postings
WHEN NEW.action = 'APPLIED'
BEGIN
    INSERT INTO inventory_movements (id, merchant_id, outlet_id, product_id, movement_type,
        quantity_delta_milli, unit_cost_idr, reference_id, note, actor_user_id, created_at)
    SELECT l.movement_id, s.merchant_id, s.outlet_id, l.product_id,
        CASE WHEN q.value > l.book_milli THEN 'ADJUSTMENT_IN' ELSE 'ADJUSTMENT_OUT' END,
        q.value - l.book_milli, l.unit_cost_idr, s.id, s.note, NEW.actor_id, NEW.created_at
    FROM stocktakes s JOIN stocktake_lines l ON l.stocktake_id = s.id
    JOIN json_each(s.counted_json) q ON q.key = l.product_id
    WHERE s.id = NEW.stocktake_id AND q.value <> l.book_milli;
    UPDATE inventory_balances AS b
    SET quantity_milli = (
        SELECT q.value FROM stocktakes s JOIN json_each(s.counted_json) q ON q.key = b.product_id
        WHERE s.id = NEW.stocktake_id
    ), updated_at = NEW.created_at
    WHERE (b.merchant_id, b.outlet_id, b.product_id) IN (
        SELECT s.merchant_id, s.outlet_id, l.product_id
        FROM stocktakes s JOIN stocktake_lines l ON l.stocktake_id = s.id
        JOIN json_each(s.counted_json) q ON q.key = l.product_id
        WHERE s.id = NEW.stocktake_id AND q.value <> l.book_milli
    );
END;

CREATE TRIGGER stocktake_posting_finalize AFTER INSERT ON stocktake_postings
BEGIN
    UPDATE stocktakes SET status = NEW.action, revision = revision + 1 WHERE id = NEW.stocktake_id;
    INSERT INTO audit_events (id, merchant_id, outlet_id, actor_user_id, device_id, action, entity_type, entity_id, details_json, created_at)
    SELECT 'stocktake-post:' || NEW.id, merchant_id, outlet_id, NEW.actor_id, NEW.device_id,
      'STOCKTAKE_' || NEW.action, 'stocktake', id, json_object('revision', revision), NEW.created_at
    FROM stocktakes WHERE id = NEW.stocktake_id;
END;

CREATE TRIGGER stocktake_count_audit AFTER UPDATE OF counted_json ON stocktakes
BEGIN
    INSERT INTO audit_events (id, merchant_id, outlet_id, actor_user_id, device_id, action, entity_type, entity_id, details_json, created_at)
    VALUES ('stocktake-count:' || NEW.id || ':' || NEW.last_edit_key, NEW.merchant_id, NEW.outlet_id, NEW.counted_by,
        NEW.counting_device_id, 'STOCKTAKE_COUNTS_SAVED', 'stocktake', NEW.id,
        json_object('revision', NEW.revision, 'counted_products', (SELECT COUNT(*) FROM json_each(NEW.counted_json))), NEW.counted_at);
END;
