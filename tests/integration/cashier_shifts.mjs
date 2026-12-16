import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { PosClient } from '../../sdk/typescript/dist/index.js';
import { testTarget } from '../support/test-target.mjs';
import { fixtureD1, sqlString } from '../support/local-d1.mjs';

const { base, request } = await testTarget('http://127.0.0.1:8797');
const shifts = '/api/v1/cashier/shifts';
const api = async (path, session, body, method = body === undefined ? 'GET' : 'POST') => {
  const response = await request(path, {
    method, headers: { ...(session && { Authorization: 'Bearer ' + session }), ...(body && { 'Content-Type': 'application/json' }) },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  return { status: response.status, data: await response.json() };
};

async function merchant(name) {
  const result = await api('/api/v1/auth/register', null, {
    merchant_name: name, outlet_name: 'Cabang uji', sector: 'retail', owner_name: 'Pemilik',
    email: `shift-${randomUUID()}@newsystem-pos.test`, password: 'TestDrawer2026!', device_name: 'Pemilik',
  });
  assert.equal(result.status, 201);
  return result.data;
}

const owner = await merchant('Kasir Shift QA');
const other = await merchant('Tenant lain QA');
async function staff(role) {
  const result = await api('/api/v1/auth/devices/pair', owner.token, {
    name: 'Petugas ' + role, role, email: `staff-${randomUUID()}@newsystem-pos.test`, password: 'TestDrawer2026!',
    device_name: 'Kasir ' + role,
  });
  assert.equal(result.status, 201, JSON.stringify(result.data));
  return result.data;
}
const cashier = await staff('cashier');
const supervisor = await staff('supervisor');
const product = (await api('/api/v1/catalog/products', owner.token, {
  idempotency_key: randomUUID(), sku: 'SHIFT-TEST', name: 'Produk Shift', category: 'Umum',
  unit: 'pcs', cost_idr: 1000, price_idr: 6000, opening_stock_milli: 10_000, min_stock_milli: 0,
})).data.product;

const client = new PosClient({ baseUrl: base.origin, accessToken: cashier.token, fetch: request, maxRetries: 0 });
const manager = new PosClient({ baseUrl: base.origin, accessToken: supervisor.token, fetch: request, maxRetries: 0 });
const opening = { idempotency_key: randomUUID(), opening_cash_idr: 30_000 };
const id = opening.idempotency_key;
const path = shifts + '/' + id;
const move = (kind, amount_idr, note) => ({ idempotency_key: randomUUID(), kind, amount_idr, note });
const sold = (overrides = {}) => ({
  transaction_id: randomUUID(), idempotency_key: randomUUID(), client_created_at: new Date().toISOString(),
  was_offline: false, items: [{ product_id: product.id, quantity_milli: 1000 }],
  order_discount_idr: 0, tax_bps: 0, cash_tendered_idr: 10_000, ...overrides,
});

const repeated = await Promise.all([client.openCashierShift(opening), client.openCashierShift(opening)]);
assert.deepEqual(repeated.map(({ data }) => [data.id, data.expected_cash_idr]), [[id, 30_000], [id, 30_000]]);
assert.equal((await client.listCashierShifts()).data.active_shift.id, id);
assert.equal((await api(shifts, cashier.token, { ...opening, idempotency_key: randomUUID() })).status, 409);
assert.equal((await api(path, other.token)).status, 404);
assert.equal((await api(shifts + '?before=invalid', cashier.token)).status, 400);
assert.equal((await api(path + '/movements', supervisor.token, move('DEPOSIT', 1000, 'Bukan kasir shift'))).status, 403);

const deposit = move('DEPOSIT', 10_000, 'Tambahan uang kembalian');
const deposits = await Promise.all([client.recordCashierMovement(id, deposit), client.recordCashierMovement(id, deposit)]);
assert.ok(deposits.every(({ data }) => data.deposits_idr === 10_000));
const withdrawal = move('WITHDRAWAL', 10_000, 'Pindah ke kas cadangan');
const withdrawn = await client.recordCashierMovement(id, withdrawal);
assert.equal(withdrawn.data.expected_cash_idr, 30_000);
assert.equal((await api(path + '/movements', cashier.token, move('WITHDRAWAL', 31_000, 'Di atas saldo'))).status, 409);
assert.equal((await api(path + '/movements', cashier.token, { ...withdrawal, amount_idr: 2000 })).status, 409);

const online = await api('/api/v1/sync/push', cashier.token, sold());
assert.equal(online.status, 201);
assert.equal((await client.getCashierShift(id)).data.shift.expected_cash_idr, 36_000);
const actual = { idempotency_key: randomUUID(), actual_cash_idr: 35_000 };
const closed = (await client.closeCashierShift(id, actual)).data;
assert.deepEqual([closed.status, closed.discrepancy_idr], ['REVIEW', -1000]);
assert.equal((await client.closeCashierShift(id, actual)).data.closed_at, closed.closed_at);
assert.equal((await api(path + '/close', cashier.token, { ...actual, idempotency_key: randomUUID() })).status, 409);
assert.equal((await api('/api/v1/sync/push', cashier.token, sold({ cashier_shift_id: id }))).status, 409);

const approval = { idempotency_key: randomUUID(), note: 'Selisih kas dihitung ulang' };
assert.equal((await api(path + '/approve', cashier.token, approval)).status, 403);
const approved = (await manager.approveCashierShift(id, approval)).data;
assert.equal(approved.status, 'CLOSED');
assert.equal(approved.discrepancy_idr, -1000);
assert.equal((await manager.approveCashierShift(id, approval)).data.approved_at, approved.approved_at);

const late = sold({ cashier_shift_id: id, was_offline: true });
const lateResults = await Promise.all([api('/api/v1/sync/push', cashier.token, late), api('/api/v1/sync/push', cashier.token, late)]);
assert.deepEqual(lateResults.map(result => result.status).sort(), [200, 201]);
assert.equal((await api('/api/v1/sync/push', cashier.token, sold({ was_offline: true }))).status, 201, 'Legacy queue with no shift');
const report = (await manager.getCashierShift(id)).data;
assert.deepEqual([report.shift.expected_cash_idr, report.shift.actual_cash_idr, report.shift.late_sales_idr], [36_000, 35_000, 6000]);
assert.equal(report.entries.length, 4);
assert.deepEqual(report.entries.filter(entry => entry.late).map(entry => entry.transaction_id), [late.transaction_id]);
assert.equal((await api(path + '/movements', cashier.token, move('DEPOSIT', 1000, 'Shift tutup'))).status, 409);

const managerId = randomUUID();
await manager.openCashierShift({ idempotency_key: managerId, opening_cash_idr: 10_000 });
const refund = await api('/api/v1/sales/' + online.data.transaction.id + '/refund', supervisor.token,
  { idempotency_key: randomUUID(), reason: 'Retur contoh' });
assert.equal(refund.status, 200);
const managerReport = (await manager.getCashierShift(managerId)).data;
assert.equal(managerReport.shift.refunds_idr, 6000);
assert.equal(managerReport.shift.expected_cash_idr, 4000);
assert.equal((await client.listCashierShifts()).data.shifts.length, 1);
await manager.closeCashierShift(managerId, { idempotency_key: randomUUID(), actual_cash_idr: 3999 });
assert.equal((await api(shifts + '/' + managerId + '/approve', supervisor.token, approval)).status, 403, 'No self approval');
assert.equal((await api(shifts + '/' + managerId + '/approve', owner.token, approval)).status, 200);

const racingId = randomUUID();
await client.openCashierShift({ idempotency_key: racingId, opening_cash_idr: 0 });
const [racingSale, racingClose] = await Promise.all([
  api('/api/v1/sync/push', cashier.token, sold({ cashier_shift_id: racingId })),
  api(shifts + '/' + racingId + '/close', cashier.token, { idempotency_key: randomUUID(), actual_cash_idr: 0 }),
]);
assert.equal(racingClose.status, 200);
assert.ok([201, 409].includes(racingSale.status));
assert.equal(racingClose.data.expected_cash_idr, racingSale.status === 201 ? 6000 : 0);
const financial = await api('/api/v1/reports/summary', owner.token);
assert.equal(financial.data.trial_balance_balanced, true);
assert.equal(financial.data.inventory_ledger_reconciled, true);
const audit = JSON.parse(fixtureD1(`SELECT action, COUNT(*) AS count FROM audit_events
  WHERE entity_type = 'cashier_shift' AND entity_id = ${sqlString(id)}
  GROUP BY action ORDER BY action`))[0].results;
assert.deepEqual(Object.fromEntries(audit.map(({ action, count }) => [action, count])), {
  DRAWER_DEPOSIT: 1, DRAWER_SALE: 2, DRAWER_WITHDRAWAL: 1,
  SHIFT_CLOSED: 1, SHIFT_DISCREPANCY_APPROVED: 1, SHIFT_OPENED: 1,
});

const rust = await promisify(execFile)('cargo', ['test', '--locked', '-p', 'newsystem-pos-sdk', '--test', 'merchant_contract', 'cashier_shift_contract'], {
  env: { ...process.env, NEWSYSTEM_POS_BASE_URL: base.origin, NEWSYSTEM_POS_TOKEN: supervisor.token, NEWSYSTEM_POS_TEST_SHIFT_ID: id },
});
process.stdout.write(rust.stdout);
process.stderr.write(rust.stderr);
console.log('Shift lifecycle, cash, supervisor, atomic closure, offline replays, journal and SDK checks passed.');
