#!/usr/bin/env node
/**
 * End-to-end verification for:
 * 1. D1 Tenant Sharding (auto-overflow at SHARD_MAX_TENANTS, global email uniqueness,
 *    zero-lookup signed SessionClaims routing, staff pairing & login, password reset routing,
 *    and strict shard data isolation).
 * 2. Scheduled Cron TTL Pruning across all shards (deletes only aged idempotency_keys >7d,
 *    event_outbox >30d, expired password_reset_tokens >1d, expired sessions >30d, while
 *    preserving recent records and 100% of financial/accounting/sales data).
 */
import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { randomUUID } from 'node:crypto';

const root = fileURLToPath(new URL('../../', import.meta.url));
const wranglerBin = join(root, 'node_modules/.bin/wrangler');
const localConfig = join(root, 'infrastructure/cloudflare/wrangler.local.json');
const persistDir = mkdtempSync(join(tmpdir(), 'newsystem-pos-shard-prune-'));
const port = 8793;
const baseUrl = `http://127.0.0.1:${port}`;

let workerProc = null;

function runCmd(cmd, args, extraEnv = {}) {
  return execFileSync(cmd, args, {
    cwd: root,
    encoding: 'utf8',
    env: { ...process.env, CI: 'true', ...extraEnv },
  });
}

function d1Query(binding, sql) {
  const out = runCmd(wranglerBin, [
    'd1',
    'execute',
    binding,
    '--local',
    '--persist-to',
    persistDir,
    '--config',
    localConfig,
    '--json',
    '--command',
    sql,
  ]);
  const parsed = JSON.parse(out);
  return parsed[0]?.results ?? [];
}

async function api(method, path, body, token) {
  const headers = { 'Content-Type': 'application/json' };
  if (token) headers.Authorization = `Bearer ${token}`;
  const resp = await fetch(`${baseUrl}${path}`, {
    method,
    headers,
    body: body ? JSON.stringify(body) : undefined,
  });
  const text = await resp.text();
  let json = null;
  try {
    json = JSON.parse(text);
  } catch {
    json = { raw: text };
  }
  return { status: resp.status, body: json };
}

async function waitForHealth(timeoutMs = 30000) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      const res = await fetch(`${baseUrl}/api/v1/health`);
      if (res.ok) return await res.json();
    } catch {
      // retry
    }
    await new Promise((r) => setTimeout(r, 400));
  }
  throw new Error('Timed out waiting for local worker /api/v1/health');
}

async function registerTenant(idx) {
  const email = `shard-owner-${idx}@example.test`;
  const res = await api('POST', '/api/v1/auth/register', {
    merchant_name: `Toko Shard ${idx}`,
    outlet_name: `Cabang Utama ${idx}`,
    sector: 'retail',
    owner_name: `Owner ${idx}`,
    email,
    password: 'PasswordKuat#2026!',
    device_name: `Kasir Utama ${idx}`,
  });
  assert.equal(res.status, 201, `Register tenant ${idx} failed: ${JSON.stringify(res.body)}`);
  const me = await api('GET', '/api/v1/auth/me', null, res.body.token);
  assert.equal(me.status, 200);
  return { ...res.body, email, shard: me.body.shard };
}

async function createProductAndSale(tenant, label) {
  const prodRes = await api(
    'POST',
    '/api/v1/catalog/products',
    {
      idempotency_key: randomUUID(),
      sku: `SKU-${label}`,
      barcode: null,
      name: `Produk ${label}`,
      category: 'Minuman',
      unit: 'pcs',
      price_idr: 25000,
      cost_idr: 12000,
      opening_stock_milli: 100000,
      min_stock_milli: 5000,
    },
    tenant.token,
  );
  assert.equal(prodRes.status, 201, `Create product failed: ${JSON.stringify(prodRes.body)}`);
  const productId = prodRes.body.product.id;

  const saleId = randomUUID();
  const saleRes = await api(
    'POST',
    '/api/v1/sync/push',
    {
      transaction_id: saleId,
      idempotency_key: randomUUID(),
      client_created_at: new Date().toISOString(),
      was_offline: false,
      items: [
        {
          product_id: productId,
          quantity_milli: 2000,
          discount_idr: 0,
          custom_unit_price_idr: null,
        },
      ],
      order_discount_idr: 0,
      tax_bps: 0,
      cash_tendered_idr: 50000,
      note: null,
    },
    tenant.token,
  );
  assert.equal(saleRes.status, 201, `Push sale failed: ${JSON.stringify(saleRes.body)}`);
  return { productId, saleId };
}

async function main() {
  console.log('1) Generating 2-shard local wrangler config (SHARD_MAX_TENANTS=2)...');
  runCmd('node', ['scripts/local-worker-config.mjs'], {
    NEWSYSTEM_POS_TEST_SHARDS: '1',
    NEWSYSTEM_POS_TEST_SHARD_MAX_TENANTS: '2',
  });

  console.log('2) Applying migrations across all local shards...');
  runCmd('node', [
    'scripts/migrate-all-shards.mjs',
    '--local',
    '--persist-to',
    persistDir,
    '--config',
    localConfig,
  ]);

  console.log('3) Starting local Worker with --test-scheduled...');
  workerProc = spawn(
    wranglerBin,
    [
      'dev',
      '--local',
      '--test-scheduled',
      '--persist-to',
      persistDir,
      '--port',
      String(port),
      '--config',
      localConfig,
      '--var',
      'APP_ENV:development',
    ],
    {
      cwd: root,
      stdio: ['ignore', 'pipe', 'pipe'],
      env: { ...process.env, CI: 'true' },
    },
  );
  let workerLogs = '';
  workerProc.stdout.on('data', (d) => {
    workerLogs += d.toString();
  });
  workerProc.stderr.on('data', (d) => {
    workerLogs += d.toString();
  });

  const health = await waitForHealth();
  assert.deepEqual(health.active_shards, ['DB', 'DB_SHARD_1']);
  assert.equal(health.shard_max_tenants, 2);
  assert.equal(health.schema_migration, '0036_tenant_shards.sql');
  console.log('   OK /api/v1/health:', JSON.stringify(health));

  console.log('4) Testing tenant auto-sharding (cap=2 per shard)...');
  const t1 = await registerTenant(1);
  const t2 = await registerTenant(2);
  const t3 = await registerTenant(3);
  const t4 = await registerTenant(4);
  assert.equal(t1.shard, 'DB', 'Tenant 1 must land on DB');
  assert.equal(t2.shard, 'DB', 'Tenant 2 must land on DB');
  assert.equal(t3.shard, 'DB_SHARD_1', 'Tenant 3 must overflow to DB_SHARD_1');
  assert.equal(t4.shard, 'DB_SHARD_1', 'Tenant 4 must land on DB_SHARD_1');
  console.log('   OK Shards assigned:', { t1: t1.shard, t2: t2.shard, t3: t3.shard, t4: t4.shard });

  console.log('5) Verifying global email uniqueness across shards...');
  const dupShard1 = await api('POST', '/api/v1/auth/register', {
    merchant_name: 'Dup Toko',
    outlet_name: 'Cabang',
    sector: 'retail',
    owner_name: 'Dup',
    email: t3.email.toUpperCase(),
    password: 'PasswordKuat#2026!',
    device_name: 'Dup Device',
  });
  assert.equal(dupShard1.status, 409, 'Duplicate email on DB_SHARD_1 must return 409');

  const dupPrimary = await api('POST', '/api/v1/auth/register', {
    merchant_name: 'Dup Toko 0',
    outlet_name: 'Cabang',
    sector: 'retail',
    owner_name: 'Dup',
    email: t1.email,
    password: 'PasswordKuat#2026!',
    device_name: 'Dup Device',
  });
  assert.equal(dupPrimary.status, 409, 'Duplicate email on DB must return 409');
  console.log('   OK Global email uniqueness enforced across DB & DB_SHARD_1.');

  console.log('6) Executing sales, reports, staff pairing, login & password reset on DB & DB_SHARD_1...');
  const tx1 = await createProductAndSale(t1, 'T1');
  const tx3 = await createProductAndSale(t3, 'T3');

  const rep3 = await api('GET', '/api/v1/reports/summary', null, t3.token);
  assert.equal(rep3.status, 200);
  assert.equal(rep3.body.net_revenue_idr, 50000);
  assert.equal(rep3.body.trial_balance_balanced, true);

  // Pair staff on DB_SHARD_1
  const staffEmail = 'kasir-shard1@example.test';
  const pairRes = await api(
    'POST',
    '/api/v1/auth/devices/pair',
    {
      name: 'Kasir Shard Satu',
      email: staffEmail,
      password: 'PasswordKasir#2026!',
      role: 'cashier',
      device_name: 'Tablet Kasir S1',
    },
    t3.token,
  );
  assert.equal(pairRes.status, 201, `Staff pair failed: ${JSON.stringify(pairRes.body)}`);

  const staffLogin = await api('POST', '/api/v1/auth/login', {
    email: staffEmail,
    password: 'PasswordKasir#2026!',
    device_name: 'HP Kasir S1',
  });
  assert.equal(staffLogin.status, 200, `Staff login on shard 1 failed: ${JSON.stringify(staffLogin.body)}`);
  const staffMe = await api('GET', '/api/v1/auth/me', null, staffLogin.body.token);
  assert.equal(staffMe.body.shard, 'DB_SHARD_1');
  assert.equal(staffMe.body.merchant_id, t3.merchant_id);

  // Owner re-login on DB_SHARD_1
  const ownerLogin = await api('POST', '/api/v1/auth/login', {
    email: t3.email,
    password: 'PasswordKuat#2026!',
    device_name: 'Laptop Owner S1',
  });
  assert.equal(ownerLogin.status, 200);
  const ownerMe = await api('GET', '/api/v1/auth/me', null, ownerLogin.body.token);
  assert.equal(ownerMe.body.shard, 'DB_SHARD_1');

  // Password reset request routed to DB_SHARD_1
  const forgotRes = await api('POST', '/api/v1/auth/forgot-password', { email: t3.email });
  assert.equal(forgotRes.status, 200);

  // Verify strict physical shard isolation in SQLite
  const t3InPrimary = d1Query('DB', `SELECT COUNT(*) AS c FROM sales_transactions WHERE id = '${tx3.saleId}'`)[0].c;
  const t3InShard1 = d1Query('DB_SHARD_1', `SELECT COUNT(*) AS c FROM sales_transactions WHERE id = '${tx3.saleId}'`)[0].c;
  const t1InPrimary = d1Query('DB', `SELECT COUNT(*) AS c FROM sales_transactions WHERE id = '${tx1.saleId}'`)[0].c;
  const t1InShard1 = d1Query('DB_SHARD_1', `SELECT COUNT(*) AS c FROM sales_transactions WHERE id = '${tx1.saleId}'`)[0].c;
  assert.equal(t3InPrimary, 0, 'Tenant 3 sale must NOT exist on DB');
  assert.equal(t3InShard1, 1, 'Tenant 3 sale MUST exist on DB_SHARD_1');
  assert.equal(t1InPrimary, 1, 'Tenant 1 sale MUST exist on DB');
  assert.equal(t1InShard1, 0, 'Tenant 1 sale must NOT exist on DB_SHARD_1');

  const resetInShard1 = d1Query('DB_SHARD_1', `SELECT COUNT(*) AS c FROM password_reset_tokens WHERE user_id = '${t3.user_id}'`)[0].c;
  assert.equal(resetInShard1, 1, 'Password reset token for Tenant 3 must live on DB_SHARD_1');
  console.log('   OK Physical shard isolation & cross-shard auth/reset verified!');

  console.log('7) Seeding aged ephemeral records (>7d idempotency, >30d outbox, >1d reset, >30d expired sessions) on BOTH shards...');
  const old10d = new Date(Date.now() - 10 * 86400_000).toISOString();
  const old35d = new Date(Date.now() - 35 * 86400_000).toISOString();
  const old2d = new Date(Date.now() - 2 * 86400_000).toISOString();

  for (const [binding, tenant] of [
    ['DB', t1],
    ['DB_SHARD_1', t3],
  ]) {
    d1Query(
      binding,
      `INSERT INTO idempotency_keys (merchant_id, idempotency_key, command_type, response_json, created_at)
       VALUES ('${tenant.merchant_id}', 'aged-idem-${binding}', 'TEST_OP', '{"ok":true}', '${old10d}');`,
    );
    d1Query(
      binding,
      `INSERT INTO event_outbox (event_id, merchant_id, outlet_id, outlet_seq, device_id, actor_id, event_type, schema_version, entity_id, entity_version, client_timestamp, accepted_at, idempotency_key, payload_json)
       VALUES ('aged-evt-${binding}', '${tenant.merchant_id}', '${tenant.outlet_id}', 999999, '${tenant.device_id}', '${tenant.user_id}', 'SaleCompleted', 1, 'agg-1', 1, '${old35d}', '${old35d}', 'aged-outbox-key', '{}');`,
    );
    d1Query(
      binding,
      `INSERT INTO password_reset_tokens (id, user_id, merchant_id, code_hash, expires_at, created_at)
       VALUES ('aged-rst-${binding}', '${tenant.user_id}', '${tenant.merchant_id}', 'dummyhash', '${old2d}', '${old2d}');`,
    );
    d1Query(
      binding,
      `INSERT INTO sessions (id, merchant_id, outlet_id, user_id, device_id, expires_at, offline_valid_until, created_at)
       VALUES ('aged-sess-${binding}', '${tenant.merchant_id}', '${tenant.outlet_id}', '${tenant.user_id}', '${tenant.device_id}', '${old35d}', '${old35d}', '${old35d}');`,
    );
  }

  console.log('8) Triggering scheduled Cron handler (GET /__scheduled)...');
  const cronRes = await fetch(`${baseUrl}/__scheduled?cron=0+*/6+*+*+*`);
  assert.equal(cronRes.status, 200, `Scheduled trigger failed: ${cronRes.status}`);
  // Give a brief tick for async D1 statements to flush
  await new Promise((r) => setTimeout(r, 300));

  console.log('9) Verifying aged records pruned AND recent + financial records untouched on BOTH shards...');
  for (const [binding, tenant, tx] of [
    ['DB', t1, tx1],
    ['DB_SHARD_1', t3, tx3],
  ]) {
    const agedIdem = d1Query(binding, `SELECT COUNT(*) AS c FROM idempotency_keys WHERE idempotency_key = 'aged-idem-${binding}'`)[0].c;
    const agedEvt = d1Query(binding, `SELECT COUNT(*) AS c FROM event_outbox WHERE event_id = 'aged-evt-${binding}'`)[0].c;
    const agedRst = d1Query(binding, `SELECT COUNT(*) AS c FROM password_reset_tokens WHERE id = 'aged-rst-${binding}'`)[0].c;
    const agedSess = d1Query(binding, `SELECT COUNT(*) AS c FROM sessions WHERE id = 'aged-sess-${binding}'`)[0].c;

    assert.equal(agedIdem, 0, `${binding}: aged idempotency_keys (>7d) must be pruned`);
    assert.equal(agedEvt, 0, `${binding}: aged event_outbox (>30d) must be pruned`);
    assert.equal(agedRst, 0, `${binding}: expired password_reset_tokens (>1d) must be pruned`);
    assert.equal(agedSess, 0, `${binding}: expired sessions (>30d) must be pruned`);

    // Recent ephemeral rows must survive
    const freshIdem = d1Query(binding, `SELECT COUNT(*) AS c FROM idempotency_keys WHERE merchant_id = '${tenant.merchant_id}'`)[0].c;
    const freshEvt = d1Query(binding, `SELECT COUNT(*) AS c FROM event_outbox WHERE merchant_id = '${tenant.merchant_id}'`)[0].c;
    assert.ok(freshIdem >= 2, `${binding}: fresh idempotency_keys must NOT be pruned (got ${freshIdem})`);
    assert.ok(freshEvt >= 2, `${binding}: fresh event_outbox must NOT be pruned (got ${freshEvt})`);

    // Financial & accounting records must be 100% untouched
    const salesCount = d1Query(binding, `SELECT COUNT(*) AS c FROM sales_transactions WHERE id = '${tx.saleId}'`)[0].c;
    const journalCount = d1Query(binding, `SELECT COUNT(*) AS c FROM journal_entries WHERE merchant_id = '${tenant.merchant_id}'`)[0].c;
    assert.equal(salesCount, 1, `${binding}: sales_transactions must NEVER be pruned`);
    assert.ok(journalCount >= 1, `${binding}: journal_entries must NEVER be pruned`);
  }

  // Re-verify live API reports still balanced after pruning
  for (const [label, tenant] of [
    ['DB/T1', t1],
    ['DB_SHARD_1/T3', t3],
  ]) {
    const rep = await api('GET', '/api/v1/reports/summary', null, tenant.token);
    assert.equal(rep.status, 200, `${label} report failed after prune`);
    assert.equal(rep.body.net_revenue_idr, 50000);
    assert.equal(rep.body.trial_balance_balanced, true);
  }

  assert.ok(
    workerLogs.includes('scheduled_ttl_prune_completed'),
    'Worker logs should include scheduled_ttl_prune_completed structured event',
  );

  console.log('\nALL SHARDING & CRON TTL PRUNING ASSERTIONS PASSED!');
}

main()
  .catch((err) => {
    console.error('\nTEST FAILED:', err);
    process.exitCode = 1;
  })
  .finally(() => {
    if (workerProc) {
      try {
        workerProc.kill('SIGTERM');
      } catch {
        // ignore
      }
    }
    try {
      rmSync(persistDir, { recursive: true, force: true });
    } catch {
      // ignore
    }
  });
