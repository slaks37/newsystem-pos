import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { promisify } from 'node:util';
import { PosClient } from '../../sdk/typescript/dist/index.js';
import { fixtureD1, sqlString } from '../support/local-d1.mjs';
import { testTarget } from '../support/test-target.mjs';

const { base, request } = await testTarget('http://127.0.0.1:8797');
const route = '/api/v1/inventory/purchases';

async function api(path, token, body, method = body === undefined ? 'GET' : 'POST') {
  const response = await request(path, {
    method,
    headers: {
      ...(token && { Authorization: 'Bearer ' + token }),
      ...(body && { 'Content-Type': 'application/json' }),
    },
    body: body && JSON.stringify(body),
  });
  return { status: response.status, data: await response.json() };
}

async function register(merchant_name) {
  const result = await api('/api/v1/auth/register', null, {
    merchant_name, outlet_name: 'Cabang uji', sector: 'retail', owner_name: 'Pemilik',
    email: `purchasing-${randomUUID()}@newsystem-pos.test`, password: `QA-${randomUUID()}!a`, device_name: 'QA',
  });
  assert.equal(result.status, 201);
  return result.data.token;
}

async function pair(token, role) {
  const result = await api('/api/v1/auth/devices/pair', token, {
    role, name: role, email: `receiving-${randomUUID()}@newsystem-pos.test`,
    password: `QA-${randomUUID()}!a`, device_name: 'QA',
  });
  assert.equal(result.status, 201);
  return result.data.token;
}

async function product(token, sku) {
  const result = await api('/api/v1/catalog/products', token, {
    idempotency_key: randomUUID(), sku, name: sku, category: 'QA', unit: 'pcs',
    cost_idr: 1000, price_idr: 6000, opening_stock_milli: 5000, min_stock_milli: 0,
  });
  assert.equal(result.status, 201);
  return result.data.product.id;
}

const owner = await register('Merchant pembelian');
const external = await register('Merchant di luar cabang');
const warehouse = await pair(owner, 'warehouse');
const cashier = await pair(owner, 'cashier');
const clientOptions = { baseUrl: base.origin, fetch: request, maxRetries: 0 };
const manager = new PosClient({ ...clientOptions, accessToken: owner });
const receiver = new PosClient({ ...clientOptions, accessToken: warehouse });

const ownProduct = await product(owner, 'QA-COST');
const externalProduct = await product(external, 'EXTERNAL');
const supplier = (await manager.createSupplier({
  idempotency_key: randomUUID(), name: 'Pemasok QA', code: 'AP-1',
})).data;
const otherSupplier = (await new PosClient({ ...clientOptions, accessToken: external }).createSupplier({
  idempotency_key: randomUUID(), name: 'Pemasok eksternal', code: 'AP-1',
})).data;
const line = { product_id: ownProduct, quantity_milli: 5000, unit_cost_idr: 3000 };
const draft = (overrides = {}) => ({
  idempotency_key: randomUUID(), supplier_id: supplier.id, note: 'Restok QA', lines: [line], ...overrides,
});
const status = (revision) => ({ idempotency_key: randomUUID(), revision });
const command = (id, action, token, body) => api(`${route}/${id}/${action}`, token, body);
const stock = async () => (await manager.getProductStock(ownProduct)).data.stock_milli;

assert.equal((await api(route, cashier)).status, 403);
assert.equal((await api(route, cashier, draft())).status, 403);
assert.equal((await api(route, owner, draft({ supplier_id: otherSupplier.id }))).status, 404);
assert.equal((await api(route, owner, draft({ lines: [line, { ...line, product_id: externalProduct }] }))).status, 404);
assert.equal((await api(route, owner, draft({ lines: [line, line] }))).status, 400);
assert.equal((await manager.listPurchases()).data.orders.length, 0, 'A failed PO must never leave a header');

const payload = draft();
const drafts = await Promise.all([receiver.createPurchase(payload), receiver.createPurchase(payload)]);
const id = drafts[0].data.summary.id;
assert.ok(drafts.every(({ data }) => data.summary.id === id && data.summary.status === 'DRAFT'));
assert.equal(drafts[0].data.summary.total_idr, 15000);
assert.equal(drafts[0].data.lines[0].line_total_idr, 15000);
assert.equal((await api(`${route}/${id}`, external)).status, 404);
assert.equal((await api(route, warehouse, { ...payload, note: 'Berbeda' })).status, 409);
assert.equal((await command(id, 'approve', warehouse, status(1))).status, 403);
assert.equal((await command(id, 'receive', warehouse, { ...status(1), document_reference: 'SJ-PREMATURE' })).status, 409);
assert.equal(await stock(), 5000);

const approval = status(1);
assert.equal((await manager.approvePurchase(id, approval)).data.summary.status, 'APPROVED');
assert.equal((await manager.approvePurchase(id, approval)).data.summary.revision, 2);
assert.equal((await command(id, 'cancel', warehouse, status(2))).status, 403);
assert.equal((await command(id, 'receive', warehouse, { ...status(2), document_reference: ' ' })).status, 400);
assert.equal(await stock(), 5000);

const receipt = { ...status(2), document_reference: 'SJ-QA-01' };
const receipts = await Promise.all([
  receiver.receivePurchase(id, receipt), receiver.receivePurchase(id, receipt),
]);
assert.ok(receipts.every(({ data }) => data.summary.status === 'RECEIVED' && data.summary.revision === 3));
assert.equal(receipts[0].data.summary.document_reference, receipt.document_reference);
assert.equal((await command(id, 'receive', warehouse, { ...receipt, document_reference: 'SJ-CHANGED' })).status, 409);
assert.equal((await command(id, 'receive', owner, { ...status(2), document_reference: 'SJ-OTHER' })).status, 409);
assert.equal(await stock(), 10000);
const catalog = (await api('/api/v1/catalog/products', owner)).data;
assert.equal(catalog.products.find((row) => row.id === ownProduct).cost_idr, 2000);

const cancelled = (await receiver.createPurchase(draft())).data.summary.id;
const cancellation = status(1);
assert.equal((await receiver.cancelPurchase(cancelled, cancellation)).data.summary.status, 'CANCELLED');
assert.equal((await receiver.cancelPurchase(cancelled, cancellation)).data.summary.revision, 2);
assert.equal((await command(cancelled, 'approve', owner, status(2))).status, 409);
const beforeArchive = (await receiver.createPurchase(draft())).data.summary.id;
await manager.updateSupplier(supplier.id, {
  ...status(1), name: 'Pemasok QA', active: false,
});
assert.equal((await api(route, owner, draft())).status, 404);
assert.equal((await command(beforeArchive, 'approve', owner, status(1))).status, 409);
assert.equal((await manager.getPurchase(id)).data.summary.supplier_name, 'Pemasok QA');
assert.equal((await manager.listPurchases()).data.orders.length, 3);
const originalPosition = drafts[0].data.summary.created_at + '|' + id;
assert.ok(!(await manager.listPurchases(originalPosition)).data.orders.some(order => order.id === id));

const orderId = sqlString(id);
const result = JSON.parse(fixtureD1(`SELECT
  (SELECT COUNT(*) FROM purchase_receipts WHERE order_id=${orderId}) AS receipts,
  (SELECT COUNT(*) FROM inventory_movements WHERE reference_id=${orderId} AND movement_type='PURCHASE_IN'
    AND quantity_delta_milli=5000 AND unit_cost_idr=3000) AS movements,
  (SELECT COUNT(*) FROM audit_events WHERE entity_id=${orderId} AND entity_type='purchase_order') AS audit,
  (SELECT COUNT(*) FROM event_outbox WHERE entity_id=${orderId} AND event_type='PurchaseReceived') AS events,
  (SELECT COUNT(*) FROM journal_entries WHERE reference_id=${orderId}) AS journals,
  (SELECT SUM(debit_idr) FROM journal_lines WHERE account_code='1200'
    AND journal_entry_id IN (SELECT id FROM journal_entries WHERE reference_id=${orderId})) AS debit,
  (SELECT SUM(credit_idr) FROM journal_lines WHERE account_code='2000'
    AND journal_entry_id IN (SELECT id FROM journal_entries WHERE reference_id=${orderId})) AS credit
`))[0].results[0];
assert.deepEqual(result, { receipts: 1, movements: 1, audit: 3, events: 1, journals: 1, debit: 15000, credit: 15000 });
const report = await api('/api/v1/reports/summary', owner);
assert.equal(report.data.trial_balance_balanced, true);
assert.equal(report.data.inventory_ledger_reconciled, true);
const rust = await promisify(execFile)('cargo', ['test', '--locked', '-p', 'newsystem-pos-sdk', '--test', 'merchant_contract', 'purchase_contract'], {
  env: { ...process.env, NEWSYSTEM_POS_BASE_URL: base.origin, NEWSYSTEM_POS_TOKEN: owner, NEWSYSTEM_POS_TEST_PURCHASE_ID: id },
});
process.stdout.write(rust.stdout);
process.stderr.write(rust.stderr);
console.log('Purchase approvals, supplier and product boundaries, concurrent receipt, moving-average cost, payables and both SDKs passed.');
