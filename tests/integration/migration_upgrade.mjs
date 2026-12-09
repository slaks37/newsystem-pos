import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { DatabaseSync } from 'node:sqlite';
import { expectedSnapshot, financialSnapshot, legacyFixture } from '../support/legacy-data.mjs';

const db = new DatabaseSync(':memory:');
const migrations = new URL('../../infrastructure/migrations/', import.meta.url);
function migrate(name) {
  db.exec(readFileSync(new URL(name, migrations), 'utf8'));
}
migrate('0001_initial_schema.sql');
migrate('0002_ecosystem_platform.sql');
db.exec(legacyFixture('LocalFixtureOnly-2026!'));
assert.deepEqual({ ...db.prepare(financialSnapshot).get() }, expectedSnapshot);
for (const name of readdirSync(migrations).filter(name => /^\d{4}_.*\.sql$/.test(name)).sort().slice(2)) {
  migrate(name);
}
assert.deepEqual({ ...db.prepare(financialSnapshot).get() }, expectedSnapshot);
assert.equal(db.prepare("SELECT mfa_enrolled FROM platform_users WHERE id = 'legacy-owner'").get().mfa_enrolled, 0);
assert.ok(db.prepare("SELECT revoked_at FROM platform_sessions WHERE id = 'legacy-session'").get().revoked_at);
assert.equal(db.prepare('SELECT singleton FROM platform_bootstrap').get().singleton, 1);
assert.equal(db.prepare("SELECT integrity_mac FROM privileged_access_logs WHERE id = 'legacy-log'").get().integrity_mac, null);
assert.throws(() => db.exec("UPDATE privileged_access_logs SET purpose = 'something else'"), /privileged_audit_append_only/);
assert.throws(() => db.exec('DELETE FROM privileged_access_logs'), /privileged_audit_append_only/);
assert.deepEqual(db.prepare('PRAGMA foreign_key_check').all(), []);
db.close();
console.log('Legacy upgrade preserved the sale, line items, payment, balance, inventory ledger, outbox and audit. Old platform sessions were revoked.');
