import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { PosClient } from '../../sdk/typescript/dist/index.js';
import { testTarget } from '../support/test-target.mjs';
import { fixtureD1, sqlString } from '../support/local-d1.mjs';

const { base, request } = await testTarget('http://127.0.0.1:8797');
const route = '/api/v1/inventory/suppliers';
async function api(path, token, body, method = body === undefined ? 'GET' : 'POST') {
  const response = await request(path, { method, headers: {
    ...(token && { Authorization: 'Bearer ' + token }), ...(body && { 'Content-Type': 'application/json' }),
  }, body: body && JSON.stringify(body) });
  return { status: response.status, data: await response.json() };
}
async function register(name) {
  const created = await api('/api/v1/auth/register', null, {
    merchant_name: name, outlet_name: 'Cabang uji', sector: 'retail', owner_name: 'Pemilik',
    email: `supplier-owner-${randomUUID()}@newsystem-pos.test`, password: `QA-${randomUUID()}!a`, device_name: 'QA',
  });
  assert.equal(created.status, 201);
  return created.data;
}
const owner = await register('Merchant pemasok');
const foreign = await register('Merchant lain');
const cashier = await api('/api/v1/auth/devices/pair', owner.token, {
  name: 'Kasir', role: 'cashier', email: `supplier-staff-${randomUUID()}@newsystem-pos.test`, password: `QA-${randomUUID()}!a`, device_name: 'QA',
});
assert.equal(cashier.status, 201);
const editor = new PosClient({ baseUrl: base.origin, accessToken: owner.token, fetch: request, maxRetries: 0 });
const opening = { idempotency_key: randomUUID(), code: 'sup-01', name: 'Pemasok Kopi', contact_name: 'Kontak QA', email: 'vendor@newsystem-pos.test' };
assert.equal((await api(route, cashier.data.token, opening)).status, 403);
assert.equal((await api(route, cashier.data.token)).status, 403);
assert.equal((await api(route, owner.token, { ...opening, email: 'bukan email' })).status, 400);
const same = await Promise.all([editor.createSupplier(opening), editor.createSupplier(opening)]);
const supplier = same[0].data;
assert.deepEqual(same.map(({ data }) => [data.id, data.code, data.revision]), [[supplier.id,'SUP-01',1],[supplier.id,'SUP-01',1]]);
assert.equal((await api(route, owner.token, { ...opening, idempotency_key: randomUUID() })).status, 409);
assert.equal((await api(route, foreign.token, { ...opening, idempotency_key: randomUUID() })).status, 200);
assert.equal((await api(route + '/' + supplier.id, foreign.token)).status, 404);

const edit = (revision, properties = {}) => ({
  idempotency_key: randomUUID(), revision, name: 'Pemasok Kopi', active: true, ...properties,
});
const edit1 = edit(1, { name: 'Pemasok Kopi Arabika', phone: '+62 21 555 0101' });
const edit2 = edit(1, { name: 'Pemasok Kopi Robusta', phone: '+62 21 555 0102' });
const results = await Promise.all([api(route + '/' + supplier.id, owner.token, edit1,'PUT'), api(route + '/' + supplier.id, owner.token, edit2,'PUT')]);
assert.deepEqual(results.map(result => result.status).sort(), [200, 409]);
const winner = results.find(result => result.status === 200).data;
const repeated = winner.name === edit1.name ? edit1 : edit2;
assert.equal((await editor.updateSupplier(supplier.id, repeated)).data.revision, 2);
assert.equal((await editor.listSuppliers({ query: 'kopi', status:'active' })).data.suppliers.length, 1);
assert.equal((await editor.listSuppliers({ afterCode:'SUP-01' })).data.suppliers.length, 0);
assert.equal((await api(route + '?status=invalid', owner.token)).status, 400);

const archive = (await editor.updateSupplier(supplier.id, edit(2, { name: winner.name, active:false }))).data;
assert.equal(archive.active, false);
assert.equal((await editor.listSuppliers({ status:'active' })).data.suppliers.length, 0);
assert.equal((await editor.listSuppliers({ status:'archived' })).data.suppliers[0].id, supplier.id);
const restored = (await editor.updateSupplier(supplier.id, edit(3, { name: winner.name }))).data;
assert.deepEqual([restored.active, restored.revision, restored.code], [true, 4, 'SUP-01']);
assert.equal((await editor.getSupplier(supplier.id)).data.id, supplier.id);

const audit = JSON.parse(fixtureD1(`SELECT action, COUNT(*) AS occurrences FROM audit_events
  WHERE entity_type = 'supplier' AND entity_id = ${sqlString(supplier.id)} GROUP BY action
`))[0].results;
assert.deepEqual(Object.fromEntries(audit.map(row => [row.action, row.occurrences])), {
  SUPPLIER_CREATED: 1, SUPPLIER_UPDATED: 1, SUPPLIER_ARCHIVED: 1, SUPPLIER_REACTIVATED: 1,
});
const rust = await promisify(execFile)('cargo', ['test', '--locked', '-p', 'newsystem-pos-sdk', '--test', 'merchant_contract', 'supplier_contract'], {
  env: { ...process.env, NEWSYSTEM_POS_BASE_URL: base.origin, NEWSYSTEM_POS_TOKEN: owner.token, NEWSYSTEM_POS_TEST_SUPPLIER_ID: supplier.id },
});
process.stdout.write(rust.stdout);
process.stderr.write(rust.stderr);
console.log('Supplier API and SDKs verified normalization, tenant isolation, history-preserving archive, optimistic updates and audit.');
