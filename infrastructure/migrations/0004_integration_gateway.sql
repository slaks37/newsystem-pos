CREATE TABLE integration_apps (
    id TEXT PRIMARY KEY,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    display_name TEXT NOT NULL,
    redirect_uri TEXT NOT NULL,
    allowed_scopes TEXT NOT NULL,
    created_by TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL,
    revoked_at TEXT
);
CREATE INDEX integration_apps_outlet ON integration_apps(merchant_id, outlet_id, created_at DESC);

CREATE TABLE integration_grants (
    id TEXT PRIMARY KEY,
    app_id TEXT NOT NULL REFERENCES integration_apps(id),
    authorizer_id TEXT NOT NULL REFERENCES users(id),
    device_id TEXT NOT NULL REFERENCES devices(id),
    scopes TEXT NOT NULL,
    code_hash TEXT UNIQUE,
    challenge TEXT,
    code_expires INTEGER NOT NULL,
    access_hash TEXT UNIQUE,
    access_expires INTEGER,
    refresh_hash TEXT UNIQUE,
    refresh_expires INTEGER,
    created_at TEXT NOT NULL,
    connected_at TEXT,
    revoked_at TEXT,
    minute_window INTEGER NOT NULL DEFAULT 0,
    minute_count INTEGER NOT NULL DEFAULT 0,
    day_window INTEGER NOT NULL DEFAULT 0,
    day_count INTEGER NOT NULL DEFAULT 0,
    last_used_at TEXT
);
CREATE INDEX integration_grants_app ON integration_grants(app_id, connected_at DESC);

CREATE TRIGGER integration_revoke_on_authorizer_change
AFTER UPDATE OF role, active, password_hash, outlet_id ON users
WHEN OLD.role IS NOT NEW.role OR OLD.active IS NOT NEW.active
  OR OLD.password_hash IS NOT NEW.password_hash OR OLD.outlet_id IS NOT NEW.outlet_id
BEGIN
    UPDATE integration_grants SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
    WHERE authorizer_id = NEW.id AND revoked_at IS NULL;
END;

CREATE TRIGGER integration_revoke_on_device_revoked
AFTER UPDATE OF revoked_at ON devices
WHEN NEW.revoked_at IS NOT NULL AND OLD.revoked_at IS NULL
BEGIN
    UPDATE integration_grants SET revoked_at = NEW.revoked_at
    WHERE device_id = NEW.id AND revoked_at IS NULL;
END;

CREATE INDEX integration_grants_authorizer ON integration_grants(authorizer_id);
CREATE INDEX integration_grants_device ON integration_grants(device_id);
