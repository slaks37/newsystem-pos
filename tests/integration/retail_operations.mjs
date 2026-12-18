import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { testTarget } from '../support/test-target.mjs';

const { request } = await testTarget('http://127.0.0.1:8799');
const purchases = '/api/v1/inventory/purchases';
const codes = '/api/v1/inventory/supplier-product-codes';
const customers = '/api/v1/crm/customers';
const receivables = '/api/v1/crm/receivables';

async function api(status, path, token, body, method = body === undefined ? 'GET' : 'POST') {
  const response = await request(path, {
    method,
    headers: { ...(token && { Authorization: `Bearer ${token}` }), ...(body && { 'Content-Type': 'application/json' }) },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const data = await response.json();
  assert.equal(response.status, status, `${method} ${path} ${data.message ?? ''}`);
  return data;
}

async function register(sector) {
  const email = `retail-${randomUUID()}@newsystem-pos.test`;
  const password = `QA-${randomUUID()}!a`;
  const auth = await api(201, '/api/v1/auth/register', null, {
    merchant_name: 'Retail Operations QA', outlet_name: 'Toko QA',
    sector, owner_name: 'Pemilik', email, password, device_name: 'Fixture',
  });
  assert.equal(auth.sector, sector);
  const login = await api(200, '/api/v1/auth/login', null, { email, password, device_name: 'Fixture Login' });
  assert.equal(login.sector, sector);
  return login.token;
}

const owner = await register('retail');
const minimarket = await register('minimarket');
const laundry = await register('laundry');
const cashier = (await api(201, '/api/v1/auth/devices/pair', owner, {
  role: 'cashier', name: 'Kasir', email: `cashier-${randomUUID()}@newsystem-pos.test`,
  password: `QA-${randomUUID()}!a`, device_name: 'Kasir fixture',
})).token;
const visionPath = '/api/v1/vision';
const sample = { task:'catalog', jpeg:'/9j/2Q==' };
await api(403, visionPath, cashier, sample);
await api(400, visionPath, owner, { ...sample, jpeg:'invalid' });
await api(400, visionPath, owner, { ...sample, url:'https://example.invalid' });
const productRoute = '/api/v1/catalog/products';
const createProduct = (token, sku, brand, item_code, barcode, status = 201) => api(status, productRoute, token, {
  idempotency_key: randomUUID(), sku, name: 'Semen 50 kg', brand, item_code, barcode, category: 'Semen',
  price_idr: 60000, cost_idr: 30000, unit: 'sak', opening_stock_milli: 1000, min_stock_milli: 0,
});
const a = (await createProduct(owner, 'SEMEN-A', 'Merek A', 'SKU-100', '899111')).product;
const b = (await createProduct(owner, 'SEMEN-B', 'Merek B', 'SKU-200', '899112')).product;
await createProduct(owner, 'SEMEN-C', 'Merek C', 'sku-100', '899113', 409);
const externalProduct = (await createProduct(minimarket, 'EXT', null, 'EXT-1', '000001')).product;
const catalog = await api(200, productRoute, owner);
assert.deepEqual(new Set(catalog.products.map((p) => p.brand)), new Set(['Merek A', 'Merek B']));
assert.ok(catalog.products.every((p) => p.category === 'Semen'));
const supplierRoute = '/api/v1/inventory/suppliers';
const supplier = await api(200, supplierRoute, owner, { idempotency_key: randomUUID(), code: 'SEM-QA', name: 'Distributor QA' });
const otherSupplier = await api(200, supplierRoute, minimarket, { idempotency_key: randomUUID(), code: 'EXT-QA', name: 'Distributor lain' });
const mapping = { supplier_id: supplier.id, supplier_sku: 'PABRIK001', product_id: a.id };
await api(404, codes, owner, { ...mapping, supplier_id: otherSupplier.id }, 'PUT');
await api(404, codes, owner, { ...mapping, product_id: externalProduct.id }, 'PUT');
await api(403, codes, cashier, mapping, 'PUT');
await api(200, codes, owner, mapping, 'PUT');
await api(200, codes, owner, { ...mapping, supplier_sku: 'SEMEN-B' }, 'PUT');
const lookup = ['pabrik001', 'SKU-100', '899111', 'SEMEN-B', 'sku-200', 'EXT-1'];
const matches = await api(200, codes + '/match', owner, { supplier_id: supplier.id, codes: lookup });
const ids = (code) => matches.filter((match) => match.code === code).map((match) => match.product_id).sort();
assert.deepEqual(ids('pabrik001'), [a.id]);
assert.deepEqual(ids('SKU-100'), [a.id]);
assert.deepEqual(ids('899111'), [a.id]);
assert.deepEqual(ids('SEMEN-B'), [a.id, b.id].sort(), 'Ambiguous codes must surface both products');
assert.deepEqual(ids('sku-200'), [b.id]);
assert.deepEqual(ids('EXT-1'), []);
await api(404, codes + '/match', minimarket, { supplier_id: supplier.id, codes: lookup });

const stock = () => api(200, '/api/v1/inventory/products/' + a.id, owner);
const order = async () => {
  const draft = await api(200, purchases, owner, {
    idempotency_key: randomUUID(), supplier_id: supplier.id, note: 'Barang terima QA',
    lines: [{ product_id: a.id, quantity_milli: 2000, unit_cost_idr: 30000 }],
  });
  return api(200, `${purchases}/${draft.summary.id}/approve`, owner, { idempotency_key: randomUUID(), revision: 1 });
};
const first = await order();
const receive = (status, doc, body) => api(status, `${purchases}/${doc.summary.id}/receive`, owner, body);
const receipt = {
  idempotency_key: randomUUID(), revision: 2, document_reference: 'NOTA-QA-12',
  due_on: '2026-12-27', prevent_duplicate_reference: true,
};
await receive(400, first, { ...receipt, due_on: '2026-02-30' });
assert.equal((await stock()).stock_milli, 1000);
const results = await Promise.all([receive(200, first, receipt), receive(200, first, receipt)]);
assert.ok(results.every(({ summary }) => summary.status === 'RECEIVED' && summary.due_on === receipt.due_on));
await receive(409, first, { ...receipt, due_on: '2026-12-28' });
const second = await order();
await receive(409, second, { ...receipt, idempotency_key: randomUUID(), document_reference: 'nota-qa-12', prevent_duplicate_reference: false });
assert.equal((await stock()).stock_milli, 3000);
const dated = await api(200, purchases + '?sort=due_on', owner);
assert.deepEqual(dated.orders.map((item) => item.id), [first.summary.id]);

const customerInput = {
  idempotency_key: randomUUID(), name: 'Pelanggan QA', phone: '081234567890',
  member_code: 'MEMBER-01', note: 'Ambil di toko',
};
await api(401, customers, null);
await api(403, customers, cashier);
const original = await api(201, customers, laundry, customerInput);
assert.equal((await api(201, customers, laundry, customerInput)).id, original.id);
assert.deepEqual((await api(200, customers + '?q=member-01', laundry)).customers.map((item) => item.id), [original.id]);
assert.deepEqual((await api(200, customers + '?q=member-01', minimarket)).customers, []);
await api(409, customers, laundry, { ...customerInput, idempotency_key: randomUUID(), member_code: 'member-01' });
const edited = { ...customerInput, idempotency_key: randomUUID(), revision: 1, note: 'Catatan diperbarui' };
await api(404, `${customers}/${original.id}`, owner, edited, 'PUT');
assert.equal((await api(200, `${customers}/${original.id}`, laundry, edited, 'PUT')).revision, 2);
assert.equal((await api(200, `${customers}/${original.id}`, laundry, edited, 'PUT')).note, edited.note);
await api(409, `${customers}/${original.id}`, laundry, { ...edited, idempotency_key: randomUUID() }, 'PUT');

const debt = { idempotency_key: randomUUID(), customer_id: original.id, reference: 'INV-01', amount_idr: 125000, due_on: '2026-12-29' };
await api(404, receivables, minimarket, debt);
await api(400, receivables, laundry, { ...debt, due_on: '2026-13-19' });
const billing = await api(201, receivables, laundry, debt);
assert.equal((await api(201, receivables, laundry, debt)).id, billing.id);
await api(409, receivables, laundry, { ...debt, idempotency_key: randomUUID(), reference: 'inv-01' });
const earlier = await api(201, receivables, laundry, { ...debt, idempotency_key: randomUUID(), reference: 'INV-02', due_on: '2026-12-25' });
const listed = await api(200, `${receivables}?customer_id=${original.id}&status=open`, laundry);
assert.deepEqual(listed.receivables.map((item) => item.id), [earlier.id, billing.id]);
await api(404, `${receivables}/paid`, laundry, undefined, 'POST');
const pay = `${receivables}/${billing.id}/paid`;
await api(404, pay, owner, undefined, 'POST');
const settlements = await Promise.all([api(200, pay, laundry, undefined, 'POST'), api(200, pay, laundry, undefined, 'POST')]);
assert.ok(settlements[0].paid_at);
assert.equal(settlements[0].paid_at, settlements[1].paid_at);
assert.deepEqual((await api(200, receivables + '?status=paid', laundry)).receivables.map((item) => item.id), [billing.id]);

console.log('Retail/minimarket login, brands, exact/ambiguous supplier matches, atomic receipt and duplicate note, customer membership and scoped receivables passed.');

const promos='/api/v1/crm/promos';
const deal={code:'HEMAT',amount:2500,minimum:5000,first_product:null,second_product:null};
await api(403,promos,cashier,deal);
assert.deepEqual(await api(200,promos,owner,deal),[deal]);
await api(409,promos,owner,deal);
assert.deepEqual(await api(200,promos,minimarket),[]);
const pair={...deal,code:'PAKET',first_product:a.id,second_product:b.id};
await api(400,promos,minimarket,pair);
await api(400,promos,owner,{...pair,second_product:a.id});
assert.equal((await api(200,promos,owner,pair)).length,2);
assert.deepEqual(await api(200,promos,owner,'HEMAT','PUT'),[pair]);
const history='/api/v1/crm/history/'+original.id;
const follow='/api/v1/crm/follow-ups';
const log={id:randomUUID(),message:'Minta penawaran baru',follow_up:'2027-01-01'};
await api(403,history,cashier,log);
await api(404,history,owner,log);
await api(400,history,laundry,{...log,follow_up:'2027-02-30'});
await api(200,history,laundry,log);
assert.equal((await api(200,history,laundry,log)).contacts.length,1);
assert.equal((await api(200,follow,laundry))[0].customer_id,original.id);
assert.deepEqual(await api(200,follow,owner),[]);
await api(200,history,laundry,{id:randomUUID(),message:'Selesai',follow_up:null});
assert.deepEqual(await api(200,follow,laundry),[]);
console.log('Promotions, contact history, scheduling, deduplication and outlet isolation passed.');

const saleProduct=(await createProduct(laundry,'HISTORY','QA','HIS-1','899977')).product;
const saleId=randomUUID();
await api(201,'/api/v1/sync/push',laundry,{
  transaction_id:saleId,idempotency_key:randomUUID(),client_created_at:new Date().toISOString(),was_offline:false,
  customer_id:original.id,items:[{product_id:saleProduct.id,quantity_milli:1000}],
  order_discount_idr:5000,tax_bps:0,cash_tendered_idr:55000
});
assert.equal((await api(200,history,laundry)).sales[0].grand_total_idr,55000);
await api(200,'/api/v1/sales/'+saleId+'/refund',laundry,{idempotency_key:randomUUID(),reason:'Retur pengujian'});
assert.deepEqual((await api(200,history,laundry)).sales,[]);
console.log('CRM records net purchase value and excludes refunded purchases.');
