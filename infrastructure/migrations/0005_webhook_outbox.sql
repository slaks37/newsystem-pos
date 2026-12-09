CREATE TABLE webhook_subscriptions (
    id TEXT PRIMARY KEY,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    url TEXT NOT NULL,
    events TEXT NOT NULL,
    secret_cipher TEXT NOT NULL,
    cursor_seq INTEGER NOT NULL,
    scan_after INTEGER NOT NULL DEFAULT 0,
    verify_after INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    verified_at TEXT,
    disabled_at TEXT
);
CREATE INDEX webhook_subscription_scope ON webhook_subscriptions(merchant_id, outlet_id, created_at DESC);
CREATE INDEX webhook_subscriptions_due ON webhook_subscriptions(scan_after, id)
    WHERE verified_at IS NOT NULL AND disabled_at IS NULL;

CREATE TABLE webhook_deliveries (
    id TEXT PRIMARY KEY,
    subscription_id TEXT NOT NULL REFERENCES webhook_subscriptions(id),
    event_id TEXT NOT NULL REFERENCES event_outbox(event_id),
    event_type TEXT NOT NULL,
    payload TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('pending', 'sending', 'delivered', 'dead')),
    attempts INTEGER NOT NULL DEFAULT 0,
    due_at INTEGER NOT NULL,
    lease TEXT,
    last_http_status INTEGER,
    updated_at TEXT NOT NULL,
    UNIQUE(subscription_id, event_id)
);
CREATE INDEX webhook_deliveries_due ON webhook_deliveries(due_at, id) WHERE status IN ('pending','sending');
CREATE INDEX webhook_deliveries_history ON webhook_deliveries(subscription_id, updated_at DESC);
