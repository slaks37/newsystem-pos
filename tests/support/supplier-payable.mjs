import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';

export const purchasesRoute = '/api/v1/inventory/purchases';
export function apiFixture(request) {
  return async (path, token, body) => {
    const response = await request(path, {
      method: body === undefined ? 'GET' : 'POST',
      headers: {
        ...(token && { Authorization: 'Bearer ' + token }),
        ...(body && { 'Content-Type': 'application/json' }),
      },
      body: body && JSON.stringify(body),
    });
    return { status: response.status, data: await response.json() };
  };
}

export async function registerSupplierFixture(api, merchant_name) {
  const email = `supplier-payable-${randomUUID()}@karsa.test`;
  const password = `QA-${randomUUID()}!a`;
  const owner = await api('/api/v1/auth/register', null, {
    merchant_name, outlet_name: 'Cabang QA', sector: 'retail',
    owner_name: 'Pemilik', email, password, device_name: 'Fixture',
  });
  assert.equal(owner.status, 201);
  return { email, password, token: owner.data.token };
}

export async function approveSupplierPurchase(api, token) {
  const supplier = await api('/api/v1/inventory/suppliers', token, {
    idempotency_key: randomUUID(), code: 'PAYABLE-QA', name: 'Pemasok Toko QA',
  });
  assert.equal(supplier.status, 200);
  const product = await api('/api/v1/catalog/products', token, {
    idempotency_key: randomUUID(), sku: 'STOK-QA', name: 'Barang toko QA',
    unit: 'pcs', category: 'Persediaan', price_idr: 9000, cost_idr: 4000, opening_stock_milli: 0, min_stock_milli: 0,
  });
  assert.equal(product.status, 201);
  const order = await api(purchasesRoute, token, {
    idempotency_key: randomUUID(), supplier_id: supplier.data.id, note: 'Restok pemasok QA',
    lines: [{ product_id: product.data.product.id, quantity_milli: 5000, unit_cost_idr: 3000 }],
  });
  assert.equal(order.status, 200);
  const id = order.data.summary.id;
  const approved = await api(`${purchasesRoute}/${id}/approve`, token, {
    idempotency_key: randomUUID(), revision: 1,
  });
  assert.equal(approved.status, 200);
  return id;
}

export async function receiveSupplierPurchase(api, token, id) {
  const result = await api(`${purchasesRoute}/${id}/receive`, token, {
    idempotency_key: randomUUID(), document_reference: 'SJ-UTANG-QA', revision: 2,
  });
  assert.equal(result.status, 200);
  assert.equal(result.data.summary.total_idr, 15000);
}
