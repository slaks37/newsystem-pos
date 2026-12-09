import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { DatabaseSync } from 'node:sqlite';

const db = new DatabaseSync(':memory:');
function migrate(name) {
  db.exec(readFileSync(new URL(`../../infrastructure/migrations/${name}`, import.meta.url), 'utf8'));
}
migrate('0001_initial_schema.sql');
migrate('0002_ecosystem_platform.sql');
db.exec(`
  INSERT INTO merchants (id, name, sector, currency, timezone, created_at)
  VALUES ('legacy-merchant', 'Usaha lama', 'retail', 'IDR', 'Asia/Jakarta', '2026-01-01');
  INSERT INTO platform_users (id, name, email, password_hash, role, mfa_enrolled, active, created_at)
  VALUES ('legacy-owner', 'Pemilik lama', 'owner@karsa.test', 'legacy-test-hash', 'platform_owner', 1, 1, '2026-01-01');
  INSERT INTO platform_sessions (id, platform_user_id, expires_at, created_at)
  VALUES ('legacy-session', 'legacy-owner', '2099-01-01', '2026-01-01');
  INSERT INTO privileged_access_logs (id, actor_user_id, actor_role, action, purpose, merchant_id, created_at)
  VALUES ('legacy-log', 'legacy-owner', 'platform_owner', 'TRANSACTION_EXPLORER_VIEW', 'Uji migrasi', 'legacy-merchant', '2026-01-01');
`);
migrate('0003_security_foundation.sql');
migrate('0004_integration_gateway.sql');
assert.equal(db.prepare("SELECT COUNT(*) AS n FROM merchants WHERE id = 'legacy-merchant'").get().n, 1);
assert.equal(db.prepare("SELECT mfa_enrolled FROM platform_users WHERE id = 'legacy-owner'").get().mfa_enrolled, 0);
assert.ok(db.prepare("SELECT revoked_at FROM platform_sessions WHERE id = 'legacy-session'").get().revoked_at);
assert.equal(db.prepare('SELECT singleton FROM platform_bootstrap').get().singleton, 1);
assert.equal(db.prepare("SELECT integrity_mac FROM privileged_access_logs WHERE id = 'legacy-log'").get().integrity_mac, null);
assert.throws(() => db.exec("UPDATE privileged_access_logs SET purpose = 'something else'"), /privileged_audit_append_only/);
assert.throws(() => db.exec('DELETE FROM privileged_access_logs'), /privileged_audit_append_only/);
db.close();
console.log('Legacy migration preserved merchant and audit data, closed bootstrap, and invalidated pre-MFA sessions.');
