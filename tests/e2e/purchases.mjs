import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { chromium } from 'playwright-core';
import { testTarget } from '../support/test-target.mjs';

const target = await testTarget('http://127.0.0.1:8797');
const email = `purchases-chrome-${randomUUID()}@newsystem-pos.test`;
const password = `QA-${randomUUID()}!a`;

async function post(path, input, token) {
  return target.request(path, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', ...(token && { Authorization: 'Bearer ' + token }) },
    body: JSON.stringify(input),
  });
}

const owner = await post('/api/v1/auth/register', {
  merchant_name: 'Pembelian Browser QA', outlet_name: 'Cabang', sector: 'retail',
  owner_name: 'Pemilik', email, password, device_name: 'Fixture',
});
assert.equal(owner.status, 201);
const { token } = await owner.json();
const supplier = await post('/api/v1/inventory/suppliers', {
  idempotency_key: randomUUID(), code: 'LOCAL-QA', name: 'Pemasok Kertas',
}, token);
assert.equal(supplier.status, 200);
const product = await post('/api/v1/catalog/products', {
  idempotency_key: randomUUID(), sku: 'KERTAS', name: 'Kertas Nota',
  unit: 'rim', category: 'Persediaan', price_idr: 9000, cost_idr: 4000, opening_stock_milli: 2000, min_stock_milli: 0,
}, token);
assert.equal(product.status, 201);
const { product: { id: productId } } = await product.json();

const browser = await chromium.launch({
  executablePath: process.env.CHROME_PATH || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  headless: true,
});
try {
  const context = await browser.newContext({ viewport: { width: 390, height: 844 } });
  await target.grantBrowserAccess(context);
  const page = await context.newPage();
  await page.goto(new URL('/app', target.base).href);
  await page.getByTestId('auth-tab-login').click();
  await page.getByTestId('input-email').fill(email);
  await page.getByTestId('input-password').fill(password);
  await page.getByTestId('input-device-name').fill('Chrome Pembelian');
  await page.getByTestId('btn-auth-submit').click();
  await page.locator('.desk-toggle').click();
  await page.getByTestId('tab-purchases').click();
  await page.getByTestId('purchase-supplier').selectOption((await supplier.json()).id);
  await page.getByLabel('Catatan pesanan').fill('Restok kertas');
  await page.getByTestId('purchase-product').selectOption(productId);
  await page.getByLabel('Kuantitas', { exact: true }).fill('1,5');
  await page.getByLabel('Biaya satuan (Rp)', { exact: true }).fill('6000');
  await page.getByRole('button', { name: 'Simpan draf' }).click();
  await page.getByTestId('purchase-status').filter({ hasText: /^Draf$/ }).waitFor();
  await page.getByRole('button', { name: 'Setujui pesanan' }).click();
  await page.getByTestId('purchase-status').filter({ hasText: /^Disetujui$/ }).waitFor();
  await page.getByLabel('Referensi surat jalan atau faktur').fill('SJ-CHROME-01');
  await page.getByRole('button', { name: 'Terima semua barang' }).click();
  await page.getByTestId('purchase-status').filter({ hasText: /^Barang diterima$/ }).waitFor();
  await page.getByText('SJ-CHROME-01', { exact: true }).waitFor();
  const updated = await target.request('/api/v1/inventory/products/' + productId, {
    headers: { Authorization: 'Bearer ' + token },
  });
  assert.equal(updated.status, 200);
  assert.equal((await updated.json()).stock_milli, 3500);
  console.log('Chrome mobile viewport verified supplier selection, decimal purchase, approval, receipt reference and inventory.');
} finally {
  await browser.close();
}
