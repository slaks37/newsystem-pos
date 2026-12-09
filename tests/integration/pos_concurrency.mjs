import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { localD1, sqlString } from '../support/local-d1.mjs';

const base = new URL(process.env.KARSA_BASE_URL ?? 'http://127.0.0.1:8797');
assert.ok(['127.0.0.1', 'localhost', '[::1]'].includes(base.hostname), 'Use a local disposable Worker');
const request = async (path, token, body) => {
  const response = await fetch(new URL(path, base), {
    method: body ? 'POST' : 'GET',
    headers: { ...(token && { Authorization: 'Bearer ' + token }), ...(body && { 'Content-Type': 'application/json' }) },
    body: body && JSON.stringify(body),
  });
  return { status: response.status, json: await response.json() };
};

const register = await request('/api/v1/auth/register', null, {
  merchant_name: 'Uji transaksi serentak', outlet_name: 'Cabang uji', sector: 'retail', owner_name: 'Penguji',
  email: `concurrent-${randomUUID()}@karsa.test`, password: 'Test-only-pass-2026!', device_name: 'Kasir A',
});
assert.equal(register.status, 201);
const { token, merchant_id } = register.json;
const pair = await request('/api/v1/auth/devices/pair', token, {
  name: 'Penguji kedua', email: `concurrent-${randomUUID()}@karsa.test`, password: 'Test-only-pass-2026!',
  role: 'cashier', device_name: 'Kasir B',
});
assert.equal(pair.status, 201);

async function product(sku, units) {
  const created = await request('/api/v1/catalog/products', token, {
    idempotency_key: randomUUID(), sku, name: sku, category: 'Generic', unit: 'pcs', price_idr: 5000,
    cost_idr: 1000, opening_stock_milli: units * 1000, min_stock_milli: 0,
  });
  assert.equal(created.status, 201);
  return created.json.product.id;
}

const command = (productId, was_offline = false) => ({
  transaction_id: randomUUID(), idempotency_key: randomUUID(), client_created_at: new Date().toISOString(),
  was_offline, items: [{ product_id: productId, quantity_milli: 1000 }],
  order_discount_idr: 0, tax_bps: 0, cash_tendered_idr: 5000,
});
const submit = (body, session = token) => request('/api/v1/sync/push', session, body);

for (const [policy, offline] of [['STRICT_BLOCK', false], ['BLOCK_WHEN_ONLINE_ALLOW_OFFLINE', false]]) {
  localD1(`UPDATE merchants SET negative_stock_policy = ${sqlString(policy)} WHERE id = ${sqlString(merchant_id)}`);
  const id = await product(policy, 1);
  const both = await Promise.all([submit(command(id, offline)), submit(command(id, offline), pair.json.token)]);
  assert.deepEqual(both.map((result) => result.status).sort(), [201, 409]);
  assert.equal((await request('/api/v1/inventory/products/' + id, token)).json.stock_milli, 0);
}

const offlineProduct = await product('OFFLINE-ALREADY-COMMITTED', 0);
const offline = await submit(command(offlineProduct, true));
assert.equal(offline.status, 201);
assert.equal(offline.json.transaction.reconciliation_required, true);
assert.equal((await request('/api/v1/inventory/products/' + offlineProduct, token)).json.stock_milli, -1000);

const repeatedId = await product('DUPLICATE', 1);
const repeated = command(repeatedId);
const duplicates = await Promise.all([submit(repeated), submit(repeated)]);
assert.deepEqual(duplicates.map((result) => result.status).sort(), [200, 201], JSON.stringify(duplicates.map(({ status }) => status)));
assert.equal(duplicates[0].json.transaction.id, duplicates[1].json.transaction.id);
assert.equal(duplicates[0].json.outlet_seq, duplicates[1].json.outlet_seq);
assert.equal((await request('/api/v1/inventory/products/' + repeatedId, token)).json.stock_milli, 0);
assert.equal((await submit({ ...repeated, transaction_id: randomUUID() })).status, 409);

const available = await product('SEQUENCE', 2);
const sales = await Promise.all([submit(command(available)), submit(command(available), pair.json.token)]);
assert.deepEqual(sales.map((result) => result.status), [201, 201]);
assert.notEqual(sales[0].json.outlet_seq, sales[1].json.outlet_seq);
assert.notEqual(sales[0].json.transaction.receipt_number, sales[1].json.transaction.receipt_number);
const earlierSeq = Math.min(...sales.map((result) => result.json.outlet_seq));
const feed = await request(`/api/v1/sync/pull?after_seq=${earlierSeq - 1}`, token);
assert.equal(feed.status, 200);
assert.deepEqual(feed.json.events.map((event) => event.outlet_seq), [earlierSeq, earlierSeq + 1]);
const report = await request('/api/v1/reports/summary', token);
assert.equal(report.json.sales_count, 6);
assert.equal(report.json.trial_balance_balanced, true);
assert.equal(report.json.inventory_ledger_reconciled, true);
console.log('Last stock under both policies, concurrent replay, unique receipts and sequences, and ledgers passed.');
