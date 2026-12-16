-- Tenant D1 sharding control-plane directory & indexed TTL pruning support

CREATE TABLE IF NOT EXISTS tenant_shard_registry (
    merchant_id TEXT PRIMARY KEY NOT NULL,
    shard_binding TEXT NOT NULL DEFAULT 'DB',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_tenant_shard_binding
    ON tenant_shard_registry(shard_binding);

CREATE TABLE IF NOT EXISTS user_shard_directory (
    email TEXT PRIMARY KEY NOT NULL COLLATE NOCASE,
    merchant_id TEXT NOT NULL,
    shard_binding TEXT NOT NULL DEFAULT 'DB',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_user_shard_merchant
    ON user_shard_directory(merchant_id);

-- Indexes so scheduled TTL pruning uses fast indexed lookups instead of full table scans
CREATE INDEX IF NOT EXISTS idx_idempotency_created_at
    ON idempotency_keys(created_at);

CREATE INDEX IF NOT EXISTS idx_event_outbox_accepted_at
    ON event_outbox(accepted_at);

CREATE INDEX IF NOT EXISTS idx_sessions_expires_at
    ON sessions(expires_at);
