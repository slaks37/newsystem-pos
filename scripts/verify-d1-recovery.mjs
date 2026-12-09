import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { expectedSnapshot, financialSnapshot, legacyFixture } from '../tests/support/legacy-data.mjs';

const targets = JSON.parse(readFileSync('infrastructure/cloudflare/qa-targets.json', 'utf8'));
const production = JSON.parse(readFileSync('infrastructure/cloudflare/wrangler.jsonc', 'utf8')).d1_databases[0];
const ids = [targets.sandbox.database_id, targets.restore.database_id, targets.staging.database_id, production.database_id];
assert.equal(new Set(ids).size, 4);
assert.equal(targets.sandbox.database_name, 'newsystem-pos-sandbox-db');
assert.equal(targets.restore.database_name, 'newsystem-pos-qa-restore-db');
const privateRoot = '.wrangler/qa/sandbox';
const resume = process.argv[2];
assert.ok(!resume || /^\d{4}-\d\d-\d\dT\d\d-\d\d-\d\d\.\d{3}Z$/.test(resume), 'Provide the prior recovery folder name');
const folder = join(privateRoot, 'recovery', resume ?? new Date().toISOString().replaceAll(':', '-'));
mkdirSync(folder, { recursive: true, mode: 0o700 });
process.umask(0o077);
const credentialsFile = join(privateRoot, 'legacy-fixture.json');
const env = { ...process.env, CI: 'true', CLOUDFLARE_ACCOUNT_ID: targets.account_id };
const config = {
  account_id: targets.account_id,
  d1_databases: [targets.sandbox, targets.restore].map((target, index) => ({
    binding: index ? 'RESTORE' : 'SANDBOX',
    database_name: target.database_name,
    database_id: target.database_id,
    migrations_dir: resolve('infrastructure/migrations'),
  })),
};
const configPath = join(folder, 'wrangler.json');
writeFileSync(configPath, JSON.stringify(config), { mode: 0o600 });

function wrangler(command, target, flags) {
  return execFileSync('node_modules/.bin/wrangler', ['d1', ...command.split(' '), target.database_name,
    '--config', configPath, ...flags], { env, encoding: 'utf8', stdio: 'pipe' });
}
function identity(target) {
  const info = JSON.parse(wrangler('info', target, ['--json']));
  assert.deepEqual([info.name, info.uuid], [target.database_name, target.database_id]);
  return info;
}
function query(target, sql) {
  return JSON.parse(wrangler('execute', target, ['--remote', '--command', sql, '--json']))[0].results;
}
function assertSnapshot(target) {
  assert.deepEqual(query(target, financialSnapshot), [expectedSnapshot]);
  assert.deepEqual(query(target, 'PRAGMA foreign_key_check'), []);
}

identity(targets.sandbox);
const backup = join(folder, 'pre-migration.sql');
if (!resume) {
  assert.equal(identity(targets.restore).num_tables, 0, 'Restore database must be empty');
  assert.deepEqual(query(targets.sandbox, 'SELECT id FROM d1_migrations ORDER BY id'), [{ id: 1 }, { id: 2 }]);
  assert.equal(query(targets.sandbox, 'SELECT COUNT(*) AS count FROM merchants')[0].count, 0);
  const password = 'QA-' + randomBytes(20).toString('hex') + '!a';
  writeFileSync(credentialsFile, JSON.stringify({ password }) + '\n', { mode: 0o600, flag: 'wx' });
  const fixture = join(folder, 'fixture.sql');
  writeFileSync(fixture, legacyFixture(password), { mode: 0o600 });
  wrangler('execute', targets.sandbox, ['--remote', '--file', fixture, '--yes']);
  assertSnapshot(targets.sandbox);
  wrangler('export', targets.sandbox, ['--remote', '--output', backup, '--skip-confirmation']);
  wrangler('execute', targets.restore, ['--remote', '--file', backup, '--yes']);
  assert.deepEqual(query(targets.restore, 'SELECT id FROM d1_migrations ORDER BY id'), [{ id: 1 }, { id: 2 }]);
}
const checksum = createHash('sha256').update(readFileSync(backup)).digest('hex');
identity(targets.restore);
assertSnapshot(targets.sandbox);
assertSnapshot(targets.restore);

const results = {};
for (const target of [targets.sandbox, targets.restore]) {
  const log = wrangler('migrations apply', target, ['--remote']);
  writeFileSync(join(folder, target.database_name + '.log'), log);
  assertSnapshot(target);
  const auth = query(target, `SELECT mfa_enrolled,
    (SELECT revoked_at IS NOT NULL FROM platform_sessions WHERE id = 'legacy-session') AS revoked,
    (SELECT integrity_mac FROM privileged_access_logs WHERE id = 'legacy-log') AS integrity_mac
    FROM platform_users WHERE id = 'legacy-owner'`);
  assert.deepEqual(auth, [{ mfa_enrolled: 0, revoked: 1, integrity_mac: null }]);
  results[target.database_name] = {
    migration: query(target, 'SELECT name FROM d1_migrations ORDER BY id DESC LIMIT 1')[0].name,
    financial: expectedSnapshot,
    legacy_auth: auth[0],
  };
}
const report = { environment: 'isolated Cloudflare D1 QA', tested_at: new Date().toISOString(), backup_sha256: checksum, results };
writeFileSync(join(folder, 'report.json'), JSON.stringify(report, null, 2) + '\n');
console.log(JSON.stringify(report, null, 2));
