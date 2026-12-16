import assert from 'node:assert/strict';
import WebSocket from 'ws';
import { randomUUID } from 'node:crypto';
import { localD1 } from '../support/local-d1.mjs';

const base = new URL(process.env.NEWSYSTEM_POS_BASE_URL);
assert.ok(['localhost', '127.0.0.1', '[::1]'].includes(base.hostname));
const restored = JSON.parse(localD1("SELECT COUNT(*) AS sale_count FROM sales_transactions"));
assert.ok(restored[0].results[0].sale_count > 0, 'Restored D1 must preserve existing committed sales');

async function request(path, token, body) {
  const response = await fetch(new URL(path, base), {
    method: body ? 'POST' : 'GET',
    headers: { ...(token && { Authorization: 'Bearer ' + token }), ...(body && { 'Content-Type': 'application/json' }) },
    body: body && JSON.stringify(body),
  });
  return { status: response.status, data: await response.json() };
}
const account = await request('/api/v1/auth/register', null, {
  merchant_name: 'Uji pemulihan broadcast', outlet_name: 'Kasir pulih', sector: 'retail',
  owner_name: 'Penguji', email: `outbox-${randomUUID()}@newsystem-pos.test`, password: 'Test-only-pass-2026!',
  device_name: 'Kasir uji',
});
assert.equal(account.status, 201);
const { token } = account.data;
const coordinator = await request('/api/v1/realtime/ws', token);
assert.equal(coordinator.status, 426);
assert.equal(coordinator.data.code, 'WEBSOCKET_UPGRADE_REQUIRED');
// Only a real upgrade reaches the coordinator binding lookup.
const wsUrl = new URL('/api/v1/realtime/ws', base);
wsUrl.protocol = 'ws:';
const upgradeStatus = await new Promise((resolve, reject) => {
  const socket = new WebSocket(wsUrl, {
    headers: {Authorization: 'Bearer ' + token}, handshakeTimeout: 6000,
  });
  socket.once('error', reject);
  socket.once('open', () => { socket.close(); resolve(101); });
  socket.once('unexpected-response', (_, response) => {
    response.destroy();
    resolve(response.statusCode);
  });
});
assert.equal(upgradeStatus, 500, 'The alternate test Worker must have no coordinator binding');
const product = await request('/api/v1/catalog/products', token, {
  idempotency_key: randomUUID(), sku: 'OUTBOX-1', name: 'Stok pemulihan', category: 'Generic',
  unit: 'pcs', price_idr: 5000, cost_idr: 1000, opening_stock_milli: 2000, min_stock_milli: 0,
});
assert.equal(product.status, 201);
const sale = await request('/api/v1/sync/push', token, {
  transaction_id: randomUUID(), idempotency_key: randomUUID(), client_created_at: new Date().toISOString(),
  was_offline: true, items: [{ product_id: product.data.product.id, quantity_milli: 1000 }],
  order_discount_idr: 0, tax_bps: 0, cash_tendered_idr: 5000,
});
assert.equal(sale.status, 201);
const feed = await request('/api/v1/sync/pull?after_seq=' + product.data.outlet_seq, token);
assert.equal(feed.status, 200);
assert.equal(feed.data.events.length, 1);
assert.equal(feed.data.events[0].event_type, 'SaleCompleted');
assert.equal(feed.data.events[0].entity_id, sale.data.transaction.id);
assert.equal(feed.data.events[0].outlet_seq, sale.data.outlet_seq);
const report = await request('/api/v1/reports/summary', token);
assert.equal(report.data.trial_balance_balanced, true);
assert.equal(report.data.sales_count, 1);
console.log('Local D1 copy restored committed sales. New cash sale committed and recovered from D1 without the broadcast binding.');
