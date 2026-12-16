import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { promisify } from 'node:util';
import { PosClient } from '../../sdk/typescript/dist/index.js';
import { fixtureD1, sqlString } from '../support/local-d1.mjs';
import { apiFixture, registerMerchantFixture } from '../support/merchant-fixtures.mjs';
import { approveSupplierPurchase, receiveSupplierPurchase } from '../support/supplier-payable.mjs';
import { testTarget } from '../support/test-target.mjs';

const { base, request } = await testTarget('http://127.0.0.1:8797');
const api = apiFixture(request);
const route = '/api/v1/finance/supplier-payables';
const { token: owner } = await registerMerchantFixture(api, 'Merchant pembayar');
const { token: outsider } = await registerMerchantFixture(api, 'Merchant lain');
async function staff(role) {
  const result = await api('/api/v1/auth/devices/pair', owner, {
    name: role, role, email: `payable-staff-${randomUUID()}@newsystem-pos.test`,
    password: `QA-${randomUUID()}!a`, device_name: 'QA',
  });
  assert.equal(result.status, 201);
  return result.data.token;
}
const finance = await staff('finance');
const warehouse = await staff('warehouse');
const client = new PosClient({ baseUrl: base.origin, accessToken: finance, fetch: request, maxRetries: 0 });
const id = await approveSupplierPurchase(api, owner);
const paymentPath = `${route}/${id}/payments`;
const start = { idempotency_key: randomUUID(), amount_idr: 6000, bank_reference: 'QA-TRANSFER-01' };
assert.equal((await api(paymentPath, finance, start)).status, 404, 'Approval precedes receipt and payable');
await receiveSupplierPurchase(api, owner, id);
assert.equal((await client.getSupplierPayable(id)).data.payable.outstanding_idr, 15000);
assert.equal((await api(route + '/' + id, outsider)).status, 404);
assert.equal((await api(route, warehouse)).status, 403);
assert.equal((await api(paymentPath, warehouse, start)).status, 403);
assert.equal((await api(paymentPath, finance, { ...start, amount_idr: 0 })).status, 400);

const part = await Promise.all([client.recordSupplierPayment(id, start), client.recordSupplierPayment(id, start)]);
assert.ok(part.every(({ data }) => data.payable.outstanding_idr === 9000 && data.entries.length === 1));
const duplicateRef = await api(paymentPath, finance, { ...start, idempotency_key: randomUUID(), bank_reference: 'qa-transfer-01' });
assert.equal(duplicateRef.status, 409);
assert.match(duplicateRef.data.message, /Referensi bank/);
const tooHigh = await api(paymentPath, finance, { ...start, idempotency_key: randomUUID(), amount_idr: 9001, bank_reference: 'QA-OVER' });
assert.equal(tooHigh.status, 409);
assert.match(tooHigh.data.message, /melebihi sisa utang/);

const competitors = ['QA-TRANSFER-02','QA-TRANSFER-03'].map(bank_reference => ({
  idempotency_key: randomUUID(), bank_reference, amount_idr: 9000,
}));
const applied = await Promise.all(competitors.map(input => api(paymentPath, finance, input)));
assert.deepEqual(applied.map(row => row.status).sort(), [200, 409]);
const winner = competitors[applied.findIndex(row => row.status === 200)];
const paid = (await client.getSupplierPayable(id)).data;
assert.deepEqual([paid.payable.paid_idr, paid.payable.outstanding_idr, paid.entries.length], [15000, 0, 2]);

const correction = { idempotency_key: randomUUID(), reason: 'Pembayaran salah dicatat' };
const reversed = await Promise.all([
  client.reverseSupplierPayment(id, winner.idempotency_key, correction),
  client.reverseSupplierPayment(id, winner.idempotency_key, correction),
]);
assert.ok(reversed.every(({ data }) => data.payable.outstanding_idr === 9000 && data.entries.length === 3));
assert.ok(reversed[0].data.entries.find(row => row.id === winner.idempotency_key).reversed_at);
assert.equal((await api(`${paymentPath}/${winner.idempotency_key}/reverse`, finance, {
  ...correction, idempotency_key: randomUUID(),
})).status, 409);
assert.equal((await api(`${paymentPath}/${correction.idempotency_key}/reverse`, finance, {
  ...correction, idempotency_key: randomUUID(),
})).status, 404);
const corrected = { ...winner, idempotency_key: randomUUID() };
const final = (await client.recordSupplierPayment(id, corrected)).data;
assert.deepEqual([final.payable.paid_idr, final.payable.outstanding_idr, final.entries.length], [15000, 0, 4]);
assert.equal((await client.listSupplierPayables()).data.payables.length, 1);
const newest = final.entries[0];
assert.equal((await client.getSupplierPayable(id, newest.recorded_at + '|' + newest.id)).data.entries.length, 3);

const journal = JSON.parse(fixtureD1(`SELECT l.account_code,SUM(l.debit_idr) AS debit,SUM(l.credit_idr) AS credit
  FROM journal_entries e JOIN journal_lines l ON l.journal_entry_id=e.id
  JOIN supplier_payment_entries p ON p.id=e.reference_id WHERE p.order_id=${sqlString(id)}
  GROUP BY l.account_code ORDER BY l.account_code`))[0].results;
assert.deepEqual(journal, [{ account_code:'1100', debit:9000, credit:24000 }, { account_code:'2000', debit:24000, credit:9000 }]);
const audit = JSON.parse(fixtureD1(`SELECT COUNT(*) AS n FROM audit_events
  WHERE entity_type='supplier_payable' AND entity_id=${sqlString(id)}`))[0].results[0];
assert.equal(audit.n, 4);
assert.equal((await api('/api/v1/reports/summary', owner)).data.trial_balance_balanced, true);
const rust = await promisify(execFile)('cargo', ['test', '--locked', '-p', 'newsystem-pos-sdk', '--test', 'merchant_contract', 'supplier_payable_contract'], {
  env: { ...process.env, NEWSYSTEM_POS_BASE_URL: base.origin, NEWSYSTEM_POS_TOKEN: finance, NEWSYSTEM_POS_TEST_PAYABLE_ID: id },
});
process.stdout.write(rust.stdout);
process.stderr.write(rust.stderr);
console.log('Supplier payable subledger, partial payment, overpayment race, bank reference controls, reversal journals and both SDKs passed.');
