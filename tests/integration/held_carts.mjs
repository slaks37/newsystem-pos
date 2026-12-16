import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { fixtureD1, sqlString } from '../support/local-d1.mjs';
import { apiFixture, registerMerchantFixture } from '../support/merchant-fixtures.mjs';
import { testTarget } from '../support/test-target.mjs';

const { request } = await testTarget('http://127.0.0.1:8797');
const api = apiFixture(request);
const { token } = await registerMerchantFixture(api, 'Catatan keranjang QA');
const { token: other } = await registerMerchantFixture(api, 'Tenant lain QA');
const product = await api('/api/v1/catalog/products', token, {
  idempotency_key: randomUUID(), sku: 'HELD-QA', name: 'Barang keranjang QA', unit: 'pcs', category: 'Uji',
  price_idr: 15000, cost_idr: 4000, opening_stock_milli: 5000, min_stock_milli: 0,
});
assert.equal(product.status, 201);
const productId = product.data.product.id;
const heldId = randomUUID();
const command = {
  transaction_id: heldId, idempotency_key: heldId, held_cart_id: heldId, was_offline: true,
  client_created_at: new Date().toISOString(), items: [{ product_id: productId, quantity_milli: 1000 }],
  order_discount_idr: 0, tax_bps: 1100, cash_tendered_idr: 16650,
};
assert.equal((await api('/api/v1/sync/push', token, { ...command, held_cart_id: randomUUID() })).status, 400);
assert.equal((await api('/api/v1/sync/push', token, { ...command, idempotency_key: randomUUID() })).status, 400);
assert.equal((await api('/api/v1/inventory/products/' + productId, token)).data.stock_milli, 5000);
const results = await Promise.all([api('/api/v1/sync/push', token, command), api('/api/v1/sync/push', token, command)]);
assert.ok(results.every(({ data }) => data.transaction.id === heldId && data.transaction.held_cart_id === heldId));
assert.equal(results.filter(({ data }) => data.deduplicated === false).length, 1);
assert.equal((await api('/api/v1/sales/' + heldId, token)).data.held_cart_id, heldId);
assert.equal((await api('/api/v1/sales/' + heldId, other)).status, 404);

const rowId = sqlString(heldId);
const audit = JSON.parse(fixtureD1(`SELECT
  (SELECT COUNT(*) FROM sales_transactions WHERE id=${rowId} AND held_cart_id=${rowId}) AS sale,
  (SELECT COUNT(*) FROM payments WHERE transaction_id=${rowId}) AS payment,
  (SELECT COUNT(*) FROM inventory_movements WHERE reference_id=${rowId}) AS stock,
  (SELECT COUNT(*) FROM journal_entries WHERE reference_id=${rowId}) AS journal,
  (SELECT COUNT(*) FROM audit_events WHERE entity_id=${rowId} AND action='CASH_SALE_ACCEPTED'
    AND json_extract(details_json,'$.held_cart_id')=${rowId}) AS audit
`))[0].results[0];
assert.deepEqual(audit, { sale: 1, payment: 1, stock: 1, journal: 1, audit: 1 });

const legacy = { ...command, transaction_id: randomUUID(), idempotency_key: randomUUID(), was_offline: false };
delete legacy.held_cart_id;
const historical = await api('/api/v1/sync/push', token, legacy);
assert.equal(historical.status, 201);
assert.ok(!('held_cart_id' in historical.data.transaction));
assert.equal((await api('/api/v1/inventory/products/' + productId, token)).data.stock_milli, 3000);
console.log('Held-cart references, original cash command compatibility, tenant scope, audit and single cloud settlement passed.');
