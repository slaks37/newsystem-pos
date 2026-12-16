import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { PosClient } from '../../sdk/typescript/dist/index.js';
import { testTarget } from '../support/test-target.mjs';
import { fixtureD1, sqlString } from '../support/local-d1.mjs';

const { base, request } = await testTarget('http://127.0.0.1:8797');
const route = '/api/v1/inventory/stocktakes';
async function api(path, token, data) {
  const result = await request(path, {
    method: data === undefined ? 'GET' : 'POST',
    headers: { ...(token && { Authorization: 'Bearer ' + token }), ...(data && { 'Content-Type': 'application/json' }) },
    body: data && JSON.stringify(data),
  });
  return { status: result.status, data: await result.json() };
}
async function register(name) {
  const result = await api('/api/v1/auth/register', null, {
    merchant_name: name, outlet_name: 'Cabang', sector: 'retail', owner_name: name,
    email: `stocktake-${randomUUID()}@newsystem-pos.test`, password: `QA-${randomUUID()}!a`, device_name: 'Opname',
  });
  assert.equal(result.status, 201);
  return result.data;
}
async function createProduct(token, sku, opening_stock_milli, cost_idr) {
  const created = await api('/api/v1/catalog/products', token, {
    idempotency_key: randomUUID(), sku, name: 'Produk ' + sku, unit: 'pcs', category: 'Umum',
    opening_stock_milli, cost_idr, price_idr: 8000, min_stock_milli: 0,
  });
  assert.equal(created.status, 201);
  return created.data.product.id;
}
const owner = await register('Merchant stocktake');
const outsider = await register('Merchant kedua');
const ownToken = owner.token;
const client = new PosClient({ baseUrl: base.origin, accessToken: ownToken, fetch: request, maxRetries: 0 });
const first = await createProduct(ownToken, 'COUNT-A', 8000, 3000);
const second = await createProduct(ownToken, 'COUNT-B', 5000, 2000);
const external = await createProduct(outsider.token, 'OTHER-COUNT', 1000, 1000);

const cashier = await api('/api/v1/auth/devices/pair', ownToken, {
  role: 'cashier', name: 'Kasir', email: `stocktake-staff-${randomUUID()}@newsystem-pos.test`,
  password: `QA-${randomUUID()}!a`, device_name: 'Kasir',
});
assert.equal(cashier.status, 201);
const open = (product_ids) => ({ idempotency_key: randomUUID(), note: 'Hitung rutin', product_ids });
assert.equal((await api(route, ownToken, open([first, external]))).status, 404);
assert.equal((await api(route, cashier.data.token, open([first]))).status, 403);
assert.equal((await api(route, ownToken, open([first, first]))).status, 400);

const draftCommand = open([first, second]);
const initial = (await client.startStocktake(draftCommand)).data;
const id = initial.summary.id;
assert.deepEqual(initial.lines.map(line => line.book_milli), [8000, 5000]);
assert.equal(initial.summary.revision, 1);
assert.equal((await api(route + '/' + id, outsider.token)).status, 404);
assert.equal((await client.startStocktake(draftCommand)).data.summary.id, id);
const firstSave = { idempotency_key: randomUUID(), revision: 1, counts: [{ product_id: first, counted_milli: 0 }] };
const saved = (await client.saveStocktake(id, firstSave)).data;
assert.equal(saved.summary.revision, 2);
assert.equal(saved.lines[0].counted_milli, 0);
assert.equal(saved.lines[1].counted_milli, null);
assert.equal((await client.saveStocktake(id, firstSave)).data.summary.revision, 2);
assert.equal((await api(route + '/' + id + '/apply', ownToken, { idempotency_key: randomUUID(), revision: 2 })).status, 400);
const secondSave = { idempotency_key: randomUUID(), revision: 2, counts: [{ product_id: second, counted_milli: 7250 }] };
const complete = (await client.saveStocktake(id, secondSave)).data;
assert.deepEqual(complete.lines.map(line => line.difference_milli), [-8000, 2250]);
assert.equal((await api(route + '/' + id + '/counts', ownToken, { ...secondSave, counts: [{ product_id: second, counted_milli: 7500 }] })).status, 409);
const finalize = { idempotency_key: randomUUID(), revision: complete.summary.revision };
const results = await Promise.all([client.applyStocktake(id, finalize), client.applyStocktake(id, finalize)]);
assert.ok(results.every(result => result.data.summary.status === 'APPLIED' && result.data.summary.revision === 4));
assert.deepEqual(await Promise.all([first, second].map(async (product) => (await client.getProductStock(product)).data.stock_milli)), [0, 7250]);

const draftStale = (await client.startStocktake(open([second]))).data;
const staleId = draftStale.summary.id;
const staleCount = (await client.saveStocktake(staleId, {
  idempotency_key: randomUUID(), revision: 1, counts: [{ product_id: second, counted_milli: 7000 }],
})).data;
const sale = await api('/api/v1/sync/push', ownToken, {
  transaction_id: randomUUID(), idempotency_key: randomUUID(), client_created_at: new Date().toISOString(),
  items: [{ product_id: second, quantity_milli: 1000 }], was_offline: false, order_discount_idr: 0, tax_bps: 0, cash_tendered_idr: 8000,
});
assert.equal(sale.status, 201);
const attempted = await api(route + '/' + staleId + '/apply', ownToken, { idempotency_key: randomUUID(), revision: staleCount.summary.revision });
assert.equal(attempted.status, 409, JSON.stringify(attempted.data));
assert.match(attempted.data.message, /sejak opname dimulai/);
assert.equal((await client.getProductStock(second)).data.stock_milli, 6250);
assert.equal((await client.cancelStocktake(staleId, { idempotency_key: randomUUID(), revision: 2 })).data.summary.status, 'CANCELLED');
const before = await client.listStocktakes();
assert.equal(before.data.stocktakes.length, 2);
assert.ok(before.data.stocktakes.some(sheet => sheet.status === 'APPLIED'));

const auditAndLedger = JSON.parse(fixtureD1(`SELECT
  (SELECT COUNT(*) FROM audit_events WHERE entity_type = 'stocktake' AND entity_id = ${sqlString(id)}) as audit_rows,
  (SELECT COUNT(*) FROM inventory_movements WHERE reference_id = ${sqlString(id)}) as adjustments,
  (SELECT COUNT(*) FROM inventory_movements WHERE reference_id = ${sqlString(staleId)}) as cancelled_adjustments,
  (SELECT COUNT(*) FROM event_outbox WHERE entity_id = ${sqlString(id)} AND event_type='InventoryCountApplied') as sync_events,
  (SELECT SUM(total_debit_idr) FROM journal_entries WHERE reference_id = ${sqlString(id)}) as debits,
  (SELECT SUM(total_credit_idr) FROM journal_entries WHERE reference_id = ${sqlString(id)}) as credits
`))[0].results[0];
assert.deepEqual(auditAndLedger, { audit_rows: 4, adjustments: 2, cancelled_adjustments: 0, sync_events: 1, debits: 28500, credits: 28500 });
const financial = await api('/api/v1/reports/summary', ownToken);
assert.equal(financial.data.trial_balance_balanced, true);
assert.equal(financial.data.inventory_ledger_reconciled, true);
const rust = await promisify(execFile)('cargo', ['test', '--locked', '-p', 'newsystem-pos-sdk', '--test', 'merchant_contract', 'stocktake_contract'], {
  env: { ...process.env, NEWSYSTEM_POS_BASE_URL: base.origin, NEWSYSTEM_POS_TOKEN: ownToken, NEWSYSTEM_POS_TEST_STOCKTAKE_ID: id },
});
process.stdout.write(rust.stdout);
process.stderr.write(rust.stderr);
console.log('Stocktake snapshot, partial saves, stale protection, posting, isolation, audit and balanced journals passed.');
