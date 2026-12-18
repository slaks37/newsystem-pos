import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { chromium } from 'playwright-core';
import { testTarget } from '../support/test-target.mjs';

const target = await testTarget('http://127.0.0.1:8797');
const email = `browser-stocktake-${randomUUID()}@newsystem-pos.test`;
const password = `QA-${randomUUID()}!a`;
async function api(path, body, token) {
  const response = await target.request(path, { method: 'POST', body: JSON.stringify(body),
    headers: { ...(token && { Authorization: 'Bearer ' + token }), 'Content-Type': 'application/json' } });
  assert.equal(response.status, 201, path);
  return response.json();
}
const auth = await api('/api/v1/auth/register', {
  merchant_name: 'Stok Opname Browser', outlet_name: 'Cabang', sector: 'retail', owner_name: 'Pemilik',
  email, password, device_name: 'Fixture',
});
for (const [sku, amount] of [['OPN-A', 4000], ['OPN-B', 5000]]) {
  await api('/api/v1/catalog/products', {
    idempotency_key: randomUUID(), sku, name: 'Produk ' + sku, unit: 'pcs', category: 'Umum',
    cost_idr: 3000, price_idr: 5000, opening_stock_milli: amount, min_stock_milli: 0,
  }, auth.token);
}

const browser = await chromium.launch({
  executablePath: process.env.CHROME_PATH || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', headless: true,
});
try {
  const ctx = await browser.newContext({ viewport: { width: 390, height: 844 } });
  await target.grantBrowserAccess(ctx);
  const page = await ctx.newPage();
  await page.goto(new URL('/app', target.base).href);
  await page.getByTestId('auth-tab-login').click();
  await page.getByTestId('input-email').fill(email);
  await page.getByTestId('input-password').fill(password);
  await page.getByTestId('input-device-name').fill('Chrome stok');
  await page.getByTestId('btn-auth-submit').click();
  await page.getByTestId('product-card-OPN-A').waitFor();
  await page.locator('.desk-toggle').click();
  if (await page.locator('.nav-more:not([open])').count()) await page.locator('.nav-more > summary').click();
  await page.getByTestId('tab-stocktake').click();
  await page.getByLabel(/OPN-A · Produk/).check();
  await page.getByLabel(/OPN-B · Produk/).check();
  await page.getByLabel('Catatan opname').fill('Opname browser bulanan');
  await page.getByTestId('stocktake-start').click();
  await page.getByLabel('Fisik OPN-A').fill('2,5');
  await page.getByTestId('stocktake-save').click();
  await page.getByText('Hasil hitung fisik disimpan.').waitFor();
  assert.ok(await page.getByTestId('stocktake-apply').isDisabled());
  await page.getByLabel('Fisik OPN-B').fill('7');
  await page.getByTestId('stocktake-save').click();
  await page.waitForFunction(() => !document.querySelector('[data-testid="stocktake-apply"]')?.disabled);
  await page.getByTestId('stocktake-apply').click();
  await page.locator('[data-testid="stocktake-status"]:text-is("Diterapkan")').waitFor();
  await page.locator('.desk-toggle').click();
  await page.getByTestId('tab-sell').click();
  await page.waitForFunction(() => document.querySelector('[data-testid="product-stock-OPN-A"]')?.textContent.includes('Stok: 2,5'));
  assert.match(await page.getByTestId('product-stock-OPN-B').textContent(), /Stok: 7/);
  await page.getByTestId('product-card-OPN-A').click();
  await page.getByText('Promo & diskon',{exact:true}).click();
  const total=page.getByTestId('cart-grand-total');
  await page.getByLabel('Diskon (%)',{exact:true}).fill('10');
  assert.match(await total.innerText(),/4\.500/);
  await page.getByText('Buat voucher atau paket').click();
  await page.getByLabel('Kode promo').fill('HEMAT');
  await page.getByLabel('Potongan (Rp)',{exact:true}).fill('1000');
  await page.getByText('Simpan promo',{exact:true}).click();
  await page.getByRole('button',{name:/HEMAT · Voucher/}).waitFor();
  await page.getByLabel('Kode voucher').fill('hemat');
  await page.getByRole('button',{name:'Pakai',exact:true}).click();
  assert.match(await total.innerText(),/4\.000/);
  await page.getByText('Batalkan promo').click();
  await page.getByLabel('Kode promo').fill('PAKET');
  await page.getByLabel(/Paket dua produk/).check();
  await page.getByLabel('Produk pertama').selectOption({label:'Produk OPN-A'});
  await page.getByLabel('Produk kedua').selectOption({label:'Produk OPN-B'});
  await page.getByText('Simpan promo',{exact:true}).click();
  const bundle=page.getByRole('button',{name:/PAKET · Produk/});
  await bundle.click();
  assert.match(await total.innerText(),/5\.000/);
  await page.getByTestId('product-card-OPN-B').click();
  await bundle.click();
  assert.match(await total.innerText(),/9\.000/);
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth <= innerWidth),true);
  console.log('Mobile discount, reusable voucher and bundle eligibility passed.');
  console.log('Chrome mobile viewport verified draft, decimal counts, partial save and confirmed inventory adjustment.');
} finally {
  await browser.close();
}
