import assert from 'node:assert/strict';
import { createHash, randomBytes } from 'node:crypto';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { testTarget } from '../support/test-target.mjs';
import { fixtureD1, sqlString } from '../support/local-d1.mjs';
import { enrollPlatform, totp } from '../support/platform-auth.mjs';

assert.equal(process.env.NEWSYSTEM_POS_QA_ENV, 'sandbox');
const { request } = await testTarget();
const { password } = JSON.parse(readFileSync('.wrangler/qa/sandbox/legacy-fixture.json'));
const credentials = { email: 'legacy-platform-owner@newsystem-pos.test', password };
const migratedOwner = '.wrangler/qa/sandbox/legacy-authenticator.json';
async function api(method, path, token, body) {
  const response = await request(path, {
    method, headers: { ...(token && { Authorization: 'Bearer ' + token }), ...(body && { 'Content-Type': 'application/json' }) },
    body: body && JSON.stringify(body),
  });
  return { status: response.status, json: await response.json() };
}
const login = '/api/v1/platform/auth/login';
let platform;
if (!existsSync(migratedOwner)) {
  assert.equal((await api('POST', login, null, credentials)).json.code, 'MFA_ENROLLMENT_REQUIRED');
  const enrollment = randomBytes(24).toString('base64url');
  const hash = createHash('sha256').update(enrollment).digest('base64url');
  fixtureD1(`UPDATE platform_users SET enrollment_hash = ${sqlString(hash)},
    enrollment_expires_at = unixepoch() + 600 WHERE id = 'legacy-owner' AND active = 1 AND totp_secret IS NULL`);
  platform = await enrollPlatform(api, credentials, enrollment);
  writeFileSync(migratedOwner, JSON.stringify({ seed: platform.seed }) + '\n', { mode: 0o600, flag: 'wx' });
} else {
  const { seed } = JSON.parse(readFileSync(migratedOwner));
  const authenticated = await api('POST', login, null, { ...credentials, mfa_code: totp(seed) });
  assert.equal(authenticated.status, 200);
  platform = authenticated.json;
}
assert.equal(platform.platform_user_id, 'legacy-owner');
assert.equal((await api('GET', '/api/v1/platform/overview', platform.token)).status, 200);
const audit = await api('GET', '/api/v1/platform/audit-logs', platform.token);
assert.equal(audit.status, 200);
assert.equal(audit.json.logs.find(entry => entry.id === 'legacy-log').integrity, 'legacy_unsigned');
const previousProbes = audit.json.logs.filter(entry => entry.purpose.startsWith('Validasi kunci QA '));
assert.ok(previousProbes.every(entry => entry.integrity === 'verified'));

for (const role of ['owner', 'staff']) {
  const merchant = await api('POST', '/api/v1/auth/login', null, {
    email: 'legacy-merchant-' + role + '@newsystem-pos.test', password, device_name: 'Validasi migrasi',
  });
  assert.equal(merchant.status, 200);
  assert.equal(merchant.json.role, role === 'owner' ? 'owner' : 'cashier');
  assert.equal(merchant.json.merchant_id, 'legacy-merchant');
  const catalog = await api('GET', '/api/v1/catalog/products', merchant.json.token);
  assert.equal(catalog.status, 200);
  assert.equal(catalog.json.products.find(product => product.id === 'legacy-product').stock_milli, 3000);
  const feed = await api('GET', '/api/v1/sync/pull?after_seq=0', merchant.json.token);
  assert.equal(feed.status, 200);
  assert.equal(feed.json.events[0].event_id, 'legacy-event');
  if (role === 'owner') {
    const report = await api('GET', '/api/v1/reports/summary', merchant.json.token);
    assert.equal(report.status, 200);
    assert.equal(report.json.sales_count, 1);
    assert.equal(report.json.trial_balance_balanced, true);
    assert.equal(report.json.inventory_ledger_reconciled, true);
  }
}
const settings = JSON.parse(readFileSync('.wrangler/qa/sandbox/secrets.json'));
if (settings.PLATFORM_MFA_KEYS && settings.PLATFORM_AUDIT_KEYS) {
  const mfa = JSON.parse(settings.PLATFORM_MFA_KEYS).active;
  const auditKey = JSON.parse(settings.PLATFORM_AUDIT_KEYS).active;
  const purpose = 'Validasi kunci QA ' + auditKey;
  const checked = await api('GET', '/api/v1/platform/transactions?' + new URLSearchParams({
    merchant_id: 'legacy-merchant', purpose,
  }), platform.token);
  assert.equal(checked.status, 200);
  const [verification] = JSON.parse(fixtureD1(`SELECT
    (SELECT totp_secret LIKE ${sqlString('v2.' + mfa + '.%')} FROM platform_users WHERE id = 'legacy-owner') AS mfa,
    (SELECT COUNT(*) FROM privileged_access_logs WHERE purpose = ${sqlString(purpose)}
      AND integrity_mac LIKE ${sqlString('v2.' + auditKey + '.%')}) AS audit`))[0].results;
  assert.equal(verification.mfa, 1);
  assert.ok(verification.audit >= 1);
  const newer = await api('GET', '/api/v1/platform/audit-logs', platform.token);
  assert.equal(newer.status, 200);
  assert.equal(newer.json.logs.find(entry => entry.purpose === purpose).integrity, 'verified');
  console.log(`Active MFA and audit keys validated. ${previousProbes.length} earlier signed rotation probes still verify.`);
}
console.log('Hosted migrated platform owner enrolled with real TOTP and merchant owner/staff read the preserved transaction and event ledger.');
