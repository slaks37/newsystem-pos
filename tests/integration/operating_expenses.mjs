import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { promisify } from 'node:util';
import { PosClient } from '../../sdk/typescript/dist/index.js';
import { fixtureD1, sqlString } from '../support/local-d1.mjs';
import { testTarget } from '../support/test-target.mjs';

const { base, request } = await testTarget('http://127.0.0.1:8797');
const route = '/api/v1/finance/expenses';

async function api(path, token, body) {
  const response = await request(path, {
    method: body === undefined ? 'GET' : 'POST',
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
    merchant_name, outlet_name: 'Cabang QA', sector: 'retail', owner_name: 'Pemilik',
    email: `expenses-${randomUUID()}@newsystem-pos.test`, password: `QA-${randomUUID()}!a`, device_name: 'QA',
  });
  assert.equal(result.status, 201);
  return result.data.token;
}

async function staff(token, role) {
  const result = await api('/api/v1/auth/devices/pair', token, {
    name: role, role, email: `expense-staff-${randomUUID()}@newsystem-pos.test`,
    password: `QA-${randomUUID()}!a`, device_name: 'QA',
  });
  assert.equal(result.status, 201);
  return result.data.token;
}

const owner = await register('Merchant biaya');
const foreign = await register('Merchant terpisah');
const finance = await staff(owner, 'finance');
const cashier = await staff(owner, 'cashier');
const client = new PosClient({ baseUrl: base.origin, accessToken: finance, fetch: request, maxRetries: 0 });
const product = await api('/api/v1/catalog/products', owner, {
  idempotency_key: randomUUID(), sku: 'CASH-TEST', name: 'Produk uji', category: 'QA',
  unit: 'pcs', cost_idr: 4000, price_idr: 12000, opening_stock_milli: 1000, min_stock_milli: 0,
});
assert.equal(product.status, 201);
assert.equal((await api('/api/v1/sync/push', owner, {
  transaction_id: randomUUID(), idempotency_key: randomUUID(), client_created_at: new Date().toISOString(),
  items: [{ product_id: product.data.product.id, quantity_milli: 1000 }], was_offline: false,
  order_discount_idr: 0, tax_bps: 0, cash_tendered_idr: 12000,
})).status, 201);

const example = {
  idempotency_key: randomUUID(), amount_idr: 3000, category: 'UTILITIES', funding: 'BANK',
  description: ' Tagihan listrik ', document_reference: ' QA-BANK-01 ',
};
assert.equal((await api(route, cashier, example)).status, 403);
assert.equal((await api(route, cashier)).status, 403);
assert.equal((await api(route, finance, { ...example, amount_idr: 0 })).status, 400);
assert.equal((await api(route, finance, { ...example, document_reference: ' ' })).status, 400);
const recorded = await Promise.all([client.createExpense(example), client.createExpense(example)]);
const entry = recorded[0].data;
assert.ok(recorded.every(result => result.data.id === entry.id && result.data.amount_idr === 3000));
assert.deepEqual([entry.description, entry.document_reference, entry.reversed_at], ['Tagihan listrik', 'QA-BANK-01', null]);
assert.equal((await api(route + '/' + entry.id, foreign)).status, 404);
assert.equal((await api(route + '/' + entry.id + '/reverse', foreign, { idempotency_key: randomUUID(), reason: 'Uji' })).status, 404);
assert.equal((await api(route, finance, { ...example, amount_idr: 3001 })).status, 409);
assert.equal((await client.getExpense(entry.id)).data.funding, 'BANK');
const payable = (await client.createExpense({
  idempotency_key: randomUUID(), amount_idr: 2500, category: 'SERVICES', funding: 'PAYABLE',
  description: 'Utang servis mesin', document_reference: 'QA-FKT-01',
})).data;
assert.equal(payable.funding, 'PAYABLE');

const wibDay = (offset = 0) => new Date(Date.parse(entry.recorded_at) + 25200000 + offset * 86400000).toISOString().slice(0, 10);
const oldPeriod = await client.getPeriodFinance(wibDay(-8), wibDay(-7));
assert.equal(oldPeriod.data.operating_expenses_idr, 0);
assert.equal(oldPeriod.data.net_sales_idr, 0);
const dates = [wibDay(-1), wibDay(1)];
const before = (await client.getPeriodFinance(...dates)).data;
assert.deepEqual(before, {
  from: dates[0], through: dates[1], net_sales_idr: 12000, cogs_idr: 4000, gross_profit_idr: 8000,
  operating_expenses_idr: 5500, profit_after_expenses_idr: 2500, cash_ledger_net_idr: 12000, bank_ledger_net_idr: -3000,
});
assert.equal((await api('/api/v1/finance/period-summary?from=2026-02-30&through=2026-03-01', finance)).status, 400);
assert.equal((await api('/api/v1/finance/period-summary?from=2024-01-01&through=2026-01-01', finance)).status, 400);

const correction = { idempotency_key: randomUUID(), reason: 'Bukti transaksi salah' };
const reversal = await Promise.all([client.reverseExpense(entry.id, correction), client.reverseExpense(entry.id, correction)]);
assert.ok(reversal.every(result => result.data.reversed_at && result.data.reversal_reason === correction.reason));
assert.equal((await api(route + '/' + entry.id + '/reverse', owner, { ...correction, idempotency_key: randomUUID() })).status, 409);
const after = (await client.getPeriodFinance(...dates)).data;
assert.deepEqual(after, { ...before, operating_expenses_idr: 2500, profit_after_expenses_idr: 5500, bank_ledger_net_idr: 0 });
assert.equal((await client.listExpenses()).data.expenses.length, 2);

const booked = JSON.parse(fixtureD1(`SELECT e.entry_type,l.account_code,l.debit_idr,l.credit_idr
  FROM journal_entries e JOIN journal_lines l ON l.journal_entry_id=e.id
  WHERE e.reference_id IN (${sqlString(entry.id)},${sqlString(payable.id)}) ORDER BY e.entry_type,e.reference_id,l.account_code`))[0].results;
assert.equal(booked.length, 6);
const lines = booked.map(row => [row.entry_type, row.account_code, row.debit_idr, row.credit_idr].join(':')).sort();
assert.deepEqual(lines, [
  'OPERATING_EXPENSE:1100:0:3000','OPERATING_EXPENSE:2000:0:2500',
  'OPERATING_EXPENSE:5100:2500:0','OPERATING_EXPENSE:5100:3000:0',
  'OPERATING_EXPENSE_REVERSAL:1100:3000:0','OPERATING_EXPENSE_REVERSAL:5100:0:3000',
].sort());
const logs = JSON.parse(fixtureD1(`SELECT action,COUNT(*) AS n FROM audit_events
  WHERE entity_type='operating_expense' AND entity_id=${sqlString(entry.id)} GROUP BY action ORDER BY action`))[0].results;
assert.deepEqual(logs, [{ action: 'EXPENSE_RECORDED', n: 1 }, { action: 'EXPENSE_REVERSED', n: 1 }]);
assert.equal((await api('/api/v1/reports/summary', owner)).data.trial_balance_balanced, true);
const rust = await promisify(execFile)('cargo', ['test', '--locked', '-p', 'newsystem-pos-sdk', '--test', 'merchant_contract', 'expense_contract'], {
  env: {
    ...process.env, NEWSYSTEM_POS_BASE_URL: base.origin, NEWSYSTEM_POS_TOKEN: finance, NEWSYSTEM_POS_TEST_EXPENSE_ID: entry.id,
    NEWSYSTEM_POS_TEST_PERIOD_FROM: dates[0], NEWSYSTEM_POS_TEST_PERIOD_THROUGH: dates[1],
  },
});
process.stdout.write(rust.stdout);
process.stderr.write(rust.stderr);
console.log('Operating expenses, payable and bank journals, financial permissions, concurrent reversal and WIB ledger reports passed.');
