CREATE TABLE platform_bootstrap (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    initialized_at TEXT NOT NULL
);
INSERT INTO platform_bootstrap
SELECT 1, MIN(created_at) FROM platform_users HAVING COUNT(*) > 0;
CREATE TRIGGER platform_bootstrap_latch AFTER INSERT ON platform_users
WHEN NEW.role = 'platform_owner'
BEGIN
    INSERT OR IGNORE INTO platform_bootstrap VALUES (1, NEW.created_at);
END;

ALTER TABLE platform_users ADD COLUMN enrollment_hash TEXT;
ALTER TABLE platform_users ADD COLUMN enrollment_expires_at INTEGER;
ALTER TABLE platform_users ADD COLUMN pending_totp TEXT;
ALTER TABLE platform_users ADD COLUMN pending_totp_expires_at INTEGER;
ALTER TABLE platform_users ADD COLUMN totp_secret TEXT;
ALTER TABLE platform_users ADD COLUMN last_totp_step INTEGER NOT NULL DEFAULT -1;
ALTER TABLE platform_users ADD COLUMN recovery_hashes TEXT NOT NULL DEFAULT '[]';
ALTER TABLE platform_users ADD COLUMN auth_window INTEGER NOT NULL DEFAULT 0;
ALTER TABLE platform_users ADD COLUMN auth_attempts INTEGER NOT NULL DEFAULT 0;
ALTER TABLE platform_sessions ADD COLUMN mfa_method TEXT CHECK (mfa_method IN ('totp', 'recovery'));
ALTER TABLE platform_sessions ADD COLUMN step_up_at INTEGER;

-- Existing mfa_enrolled values never represented verification.
UPDATE platform_users SET mfa_enrolled = 0 WHERE mfa_enrolled <> 0;
UPDATE platform_sessions SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
WHERE revoked_at IS NULL;

CREATE TRIGGER platform_revoke_on_identity_change
AFTER UPDATE OF role, active, password_hash, totp_secret ON platform_users
WHEN OLD.role IS NOT NEW.role OR OLD.active IS NOT NEW.active
  OR OLD.password_hash IS NOT NEW.password_hash OR OLD.totp_secret IS NOT NEW.totp_secret
BEGIN
    UPDATE platform_sessions SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
    WHERE platform_user_id = NEW.id AND revoked_at IS NULL;
END;

CREATE TABLE academy_course_entitlements (
    course_id TEXT NOT NULL REFERENCES academy_courses(id),
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    granted_by TEXT NOT NULL REFERENCES platform_users(id),
    granted_at TEXT NOT NULL,
    revoked_at TEXT,
    PRIMARY KEY (course_id, merchant_id)
);

CREATE INDEX idx_sale_audit_timeline ON audit_events(merchant_id, outlet_id, entity_type, entity_id, created_at);
CREATE INDEX idx_sales_merchant_pagination ON sales_transactions(merchant_id, accepted_at DESC, id DESC);
ALTER TABLE privileged_access_logs ADD COLUMN integrity_mac TEXT;
CREATE TRIGGER privileged_audit_no_update BEFORE UPDATE ON privileged_access_logs
BEGIN
    SELECT RAISE(ABORT, 'privileged_audit_append_only');
END;
CREATE TRIGGER privileged_audit_no_delete BEFORE DELETE ON privileged_access_logs
BEGIN
    SELECT RAISE(ABORT, 'privileged_audit_append_only');
END;

-- Every authoritative outlet update reserves exactly the next sequence in its D1 batch.
CREATE TRIGGER outlet_sequence_next BEFORE UPDATE OF last_seq ON outlet_sync_state
WHEN NEW.last_seq <> OLD.last_seq + 1
BEGIN
    SELECT RAISE(ABORT, 'outlet_sequence_conflict');
END;

-- Already committed offline sales retain the reconciliation path. Online sales are
-- checked against the balance in the same transaction as the journal and outbox.
CREATE TRIGGER online_sale_stock_guard BEFORE INSERT ON inventory_movements
WHEN NEW.movement_type = 'SALE_OUT' AND EXISTS (
    SELECT 1 FROM sales_transactions t JOIN merchants m ON m.id = t.merchant_id
    WHERE t.id = NEW.reference_id AND t.merchant_id = NEW.merchant_id AND t.outlet_id = NEW.outlet_id
      AND t.was_offline = 0 AND m.negative_stock_policy <> 'ALLOW_WITH_RECONCILIATION'
) AND COALESCE((
    SELECT b.quantity_milli FROM inventory_balances b
    WHERE b.merchant_id = NEW.merchant_id AND b.outlet_id = NEW.outlet_id AND b.product_id = NEW.product_id
), 0) < -NEW.quantity_delta_milli
BEGIN
    SELECT RAISE(ABORT, 'insufficient_authoritative_stock');
END;

CREATE TRIGGER merchant_revoke_on_identity_change
AFTER UPDATE OF role, active, password_hash, outlet_id ON users
WHEN OLD.role IS NOT NEW.role OR OLD.active IS NOT NEW.active
  OR OLD.password_hash IS NOT NEW.password_hash OR OLD.outlet_id IS NOT NEW.outlet_id
BEGIN
    UPDATE sessions SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
    WHERE user_id = NEW.id AND revoked_at IS NULL;
END;
