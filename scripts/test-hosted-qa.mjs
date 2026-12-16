import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { testTarget } from '../tests/support/test-target.mjs';

const [environment, revision, ...selected] = process.argv.slice(2);
if (!['staging', 'sandbox'].includes(environment) || !/^[0-9a-f]{40}$/.test(revision ?? '')) {
  console.error('Usage: node scripts/test-hosted-qa.mjs <staging|sandbox> <candidate SHA> [check-names]');
  process.exit(2);
}
const checks = {
  "cinematic-journey": ["node", "tests/e2e/cinematic_journey.mjs"],
  "growth-public-browser": ["node", "tests/e2e/growth_public.mjs"],
  'growth-progression': ['node', 'tests/integration/growth_progression.mjs'],
  'growth-business': ['node', 'tests/integration/growth_business.mjs'],
  'growth-operations': ['node', 'tests/integration/growth_operations.mjs'],
  'retail-operations': ['node', 'tests/integration/retail_operations.mjs'],
  'retail-operations-browser': ['node', 'tests/e2e/retail_operations.mjs'],
  'platform-security': ['node', 'tests/integration/extended_ecosystem.mjs'],
  'multi-device': ['node', 'tests/integration/phase1_multidevice.mjs'],
  'pos-concurrency': ['node', 'tests/integration/pos_concurrency.mjs'],
  'cashier-contention': ['node', 'tests/integration/cashier_contention.mjs'],
  'offline-browser': ['node', 'tests/e2e/phase1_browser_e2e.mjs'],
  'sdk-contract': ['npm', 'run', 'test:contract'],
  'python-sdk-api': ['bash', 'scripts/run-python-sdk.sh', 'sdk/python/tests/api_contract_test.py'],
  'cashier-shifts': ['node', 'tests/integration/cashier_shifts.mjs'],
  'cashier-shifts-browser': ['node', 'tests/e2e/cashier_shifts.mjs'],
  'stocktake': ['node', 'tests/integration/stocktake.mjs'],
  'stocktake-browser': ['node', 'tests/e2e/stocktake.mjs'],
  'suppliers': ['node', 'tests/integration/suppliers.mjs'],
  'suppliers-browser': ['node', 'tests/e2e/suppliers.mjs'],
  purchases: ['node', 'tests/integration/purchases.mjs'],
  'purchases-browser': ['node', 'tests/e2e/purchases.mjs'],
  expenses: ['node', 'tests/integration/operating_expenses.mjs'],
  'expenses-browser': ['node', 'tests/e2e/operating_expenses.mjs'],
  'supplier-payments': ['node', 'tests/integration/supplier_payments.mjs'],
  'supplier-payments-browser': ['node', 'tests/e2e/supplier_payments.mjs'],
  'held-carts': ['node', 'tests/integration/held_carts.mjs'],
  'held-carts-browser': ['node', 'tests/e2e/held_carts.mjs'],
  'split-payments': ['node', 'tests/integration/split_payments.mjs'],
  'split-payments-browser': ['node', 'tests/e2e/split_payments.mjs'],
  ...(environment === 'staging' ? { 'hosted-webhooks': ['node', 'tests/integration/hosted_webhooks.mjs'] } :
    { 'legacy-auth': ['node', 'tests/integration/hosted_legacy.mjs'] }),
};
assert.ok(selected.every((name) => Object.hasOwn(checks, name)), 'Unknown check name');
const directory = join('.wrangler', 'qa', environment);
const secretsPath = join(directory, 'secrets.json');
assert.equal(statSync(secretsPath).mode & 0o077, 0, 'QA credentials must be private');
const secrets = JSON.parse(readFileSync(secretsPath, 'utf8'));
const report = join(directory, 'acceptance', revision, new Date().toISOString().replaceAll(':', '-'));
mkdirSync(report, { recursive: true, mode: 0o700 });
Object.assign(process.env, {
  NEWSYSTEM_POS_BASE_URL: `https://${environment}-pos.newsystem.space`,
  NEWSYSTEM_POS_QA_ENV: environment,
  NEWSYSTEM_POS_QA_REVISION: revision,
  NEWSYSTEM_POS_QA_ACCESS_SECRET: secrets.QA_ACCESS_SECRET,
  NEWSYSTEM_POS_QA_OWNER_FILE: join(directory, 'fixture-owner.json'),
  NEWSYSTEM_POS_TEST_BOOTSTRAP_SECRET: secrets.PLATFORM_BOOTSTRAP_SECRET,
  NEWSYSTEM_POS_TEST_REPORT: report,
  GITHUB_SHA: revision,
});
delete process.env.NEWSYSTEM_POS_LOCAL_D1;
const target = await testTarget();
const response = await target.request('/api/v1/health');
const metadata = await response.json();
assert.match(metadata.worker_version ?? '', /^[0-9a-f-]{36}$/);
assert.match(metadata.schema_migration ?? '', /^\d{4}_[a-z0-9_]+\.sql$/);
assert.equal(metadata.version, JSON.parse(readFileSync('infrastructure/cloudflare/wrangler.jsonc')).vars.APP_VERSION);
for (const path of ['/', '/api/v1/health', '/sw.js', '/pkg/newsystem_pos_web_bg.wasm']) {
  const anonymous = await fetch(new URL(path, target.base), { redirect: 'manual', signal: AbortSignal.timeout(15000) });
  assert.equal(anonymous.status, 404, `Unauthorized request to ${path}`);
  assert.match(anonymous.headers.get('cache-control'), /no-store/);
  await anonymous.body?.cancel();
}
assert.equal(response.headers.get('x-robots-tag'), 'noindex, nofollow');
writeFileSync(join(report, 'release.json'), JSON.stringify(metadata, null, 2) + '\n');
console.log(JSON.stringify(metadata));
const defaults = environment === 'staging' ? Object.keys(checks) : ['legacy-auth'];
for (const name of selected.length ? selected : defaults) {
  const result = spawnSync(process.execPath, ['scripts/run-check.mjs', name, ...checks[name]], { stdio: 'inherit' });
  if (result.status !== 0) process.exitCode = 1;
}
console.log(`QA evidence: ${report}`);
