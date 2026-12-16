import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { promisify } from 'node:util';
import { PosClient } from '../../sdk/typescript/dist/index.js';
import { fixtureD1, sqlString } from '../support/local-d1.mjs';
import { apiFixture, registerMerchantFixture } from '../support/merchant-fixtures.mjs';
import { testTarget } from '../support/test-target.mjs';

const { base, request } = await testTarget('http://127.0.0.1:8797');
const api = apiFixture(request);
const { token } = await registerMerchantFixture(api, 'Checkout transfer QA');
const { token: other } = await registerMerchantFixture(api, 'Tenant terpisah QA');
const cashier = await api('/api/v1/auth/devices/pair', token, {
  name: 'Kasir uji', role: 'cashier', email: `split-staff-${randomUUID()}@newsystem-pos.test`,
  password: `QA-${randomUUID()}!a`, device_name: 'QA',
});
assert.equal(cashier.status, 201);
const product = await api('/api/v1/catalog/products', token, {
  idempotency_key: randomUUID(), sku: 'SPLIT-TEST', name: 'Barang uji', unit: 'pcs', category: 'Persediaan',
  price_idr: 10000, cost_idr: 4000, opening_stock_milli: 2000, min_stock_milli: 0,
});
assert.equal(product.status, 201);
const productId = product.data.product.id;
const shift = await api('/api/v1/cashier/shifts', token, { idempotency_key: randomUUID(), opening_cash_idr: 0 });
assert.equal(shift.status, 200);
const client = new PosClient({ baseUrl: base.origin, accessToken: token, maxRetries: 0, fetch: request });
const saleRoute = '/api/v1/sync/push';
const command = {
  transaction_id: randomUUID(), idempotency_key: randomUUID(), client_created_at: new Date().toISOString(),
  was_offline: false, cashier_shift_id: shift.data.id, items: [{ product_id: productId, quantity_milli: 1000 }],
  order_discount_idr: 0, tax_bps: 1100, cash_tendered_idr: 6000,
  bank_tender: { amount_idr: 6000, reference: ' BANK-QA-001 ' },
};
assert.equal((await api(saleRoute, cashier.data.token, command)).status, 403);
assert.equal((await api(saleRoute, token, { ...command, was_offline: true })).status, 400);
assert.equal((await api(saleRoute, token, { ...command, cash_tendered_idr: 5000 })).status, 400);
assert.equal((await api(saleRoute, token, { ...command, bank_tender: { ...command.bank_tender, amount_idr: 11100 } })).status, 400);

const saved = await Promise.all([client.commitCashSale(command), client.commitCashSale(command)]);
assert.equal(saved.filter(({ data }) => !data.deduplicated).length, 1);
const sale = saved[0].data.transaction;
assert.equal(sale.payment_method, 'SPLIT');
assert.equal(sale.payment_verification, 'MANUALLY_CONFIRMED');
assert.deepEqual([sale.grand_total_idr, sale.cash_tendered_idr, sale.change_idr, sale.bank_tender], [
  11100, 6000, 900, { amount_idr: 6000, reference: 'BANK-QA-001' },
]);
assert.equal((await client.getCashierShift(shift.data.id)).data.shift.sales_idr, 5100);
assert.equal((await api(`/api/v1/sales/${sale.id}`, other)).status, 404);
assert.equal((await api(saleRoute, token, { ...command, bank_tender: { ...command.bank_tender, reference: 'DIFFERENT' } })).status, 409);
const duplicate = await api(saleRoute, token, {
  ...command, transaction_id: randomUUID(), idempotency_key: randomUUID(),
  bank_tender: { amount_idr: 6000, reference: 'bank-qa-001' },
});
assert.equal(duplicate.status, 409);
assert.equal((await client.getProductStock(productId)).data.stock_milli, 1000);
assert.equal((await client.listTransactions()).data.sales.length, 1);

const refundPath = `/api/v1/sales/${sale.id}/refund`;
const refund = { idempotency_key: randomUUID(), reason: 'Barang dikembalikan', bank_refund_reference: 'OUT-QA-9001' };
assert.equal((await api(refundPath, token, { ...refund, bank_refund_reference: undefined })).status, 400);
const results = await Promise.all([client.refundSale(sale.id, refund), client.refundSale(sale.id, refund)]);
assert.equal(results.filter(({ data }) => !data.deduplicated).length, 1);
assert.equal(results[0].data.bank_refund_reference, refund.bank_refund_reference);
assert.equal((await api(refundPath, token, { ...refund, bank_refund_reference: 'CHANGED' })).status, 409);
const refunded = (await client.getTransactionDetails(sale.id)).data;
assert.equal(refunded.status, 'REFUNDED');
assert.equal(refunded.bank_refund_reference, refund.bank_refund_reference);
assert.equal((await client.getCashierShift(shift.data.id)).data.shift.refunds_idr, 5100);
assert.equal((await client.getProductStock(productId)).data.stock_milli, 2000);

const id = sqlString(sale.id);
const [{ results: payments }] = JSON.parse(fixtureD1(`SELECT method,verification_state,amount_idr,tendered_idr,change_idr
  FROM payments WHERE transaction_id=${id} ORDER BY method`));
assert.deepEqual(payments, [
  { method: 'BANK_TRANSFER', verification_state: 'MANUALLY_CONFIRMED', amount_idr: 6000, tendered_idr: 6000, change_idr: 0 },
  { method: 'CASH', verification_state: 'PAID_VERIFIED', amount_idr: 5100, tendered_idr: 6000, change_idr: 900 },
]);
const [{ results: journal }] = JSON.parse(fixtureD1(`SELECT entry_type,account_code,debit_idr,credit_idr
  FROM journal_entries e JOIN journal_lines l ON l.journal_entry_id=e.id
  WHERE e.reference_id=${id} AND account_code IN ('1000','1100') ORDER BY entry_type,account_code`));
assert.deepEqual(journal, [
  { entry_type:'SPLIT_REFUND', account_code:'1000', debit_idr:0, credit_idr:5100 },
  { entry_type:'SPLIT_REFUND', account_code:'1100', debit_idr:0, credit_idr:6000 },
  { entry_type:'SPLIT_SALE', account_code:'1000', debit_idr:5100, credit_idr:0 },
  { entry_type:'SPLIT_SALE', account_code:'1100', debit_idr:6000, credit_idr:0 },
]);
const [{ results: audit }] = JSON.parse(fixtureD1(`SELECT action, COUNT(*) AS count
  FROM audit_events WHERE entity_type='sale' AND entity_id=${id} GROUP BY action ORDER BY action`));
assert.deepEqual(audit, [{ action:'CASH_SALE_ACCEPTED', count:1 }, { action:'SALE_REFUNDED', count:1 }]);
for (const method of ['QRIS_STATIC_MANUAL','BANK_TRANSFER','CARD','E_WALLET']) {
  const full = {...command, transaction_id:randomUUID(),idempotency_key:randomUUID(),
    cash_tendered_idr:0,bank_tender:{full_method:method,reference:randomUUID(),amount_idr:11100}};
  assert.equal((await api(saleRoute,token,{...full,cash_tendered_idr:1})).status,400);
  const paid = await client.commitCashSale(full);
  assert.equal(paid.data.transaction.payment_method,method);
  const detail=(await client.getTransactionDetails(full.transaction_id)).data;
  assert.equal(detail.bank_tender.full_method,method);
  assert.equal(detail.payment_verification,'MANUALLY_CONFIRMED');
  assert.equal((await client.getCashierShift(shift.data.id)).data.shift.sales_idr,5100);
  await client.refundSale(full.transaction_id,{...refund,idempotency_key:randomUUID(),bank_refund_reference:randomUUID()});
  assert.equal((await client.getCashierShift(shift.data.id)).data.shift.refunds_idr,5100);
  assert.equal((await client.getProductStock(productId)).data.stock_milli,2000);
  console.log(method,'posted and reversed');
}
const report = (await client.getSalesSummary()).data;
assert.equal(report.trial_balance_balanced, true);
assert.equal(report.inventory_ledger_reconciled, true);

const rust = await promisify(execFile)('cargo', ['test', '--locked', '-p', 'newsystem-pos-sdk', '--test', 'merchant_contract', 'split_payment_contract'], {
  env: { ...process.env, NEWSYSTEM_POS_BASE_URL: base.origin, NEWSYSTEM_POS_TOKEN: token, NEWSYSTEM_POS_TEST_SPLIT_ID: sale.id },
});
process.stdout.write(rust.stdout);
process.stderr.write(rust.stderr);
console.log('Mixed cash and bank tender, manual authorization, replay, full refund, stock, drawer and bank ledger passed.');
