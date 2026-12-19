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
  page.setDefaultTimeout(10000);
  const menu = async (id) => {
    await page.locator('.desk-toggle').click();
    if (['training','shifts'].includes(id) && await page.locator('.nav-more:not([open])').count()) await page.locator('.nav-more > summary').click();
    await page.getByTestId('tab-'+id).click();
  };
  await page.getByTestId('owner-home').waitFor();
  await menu('shifts');
  await page.getByTestId('shift-opening-cash').fill('100000');
  await page.getByTestId('shift-open').click();
  await page.getByTestId('shift-expected').waitFor();
  await menu('bundles');
  await page.getByLabel('Kode paket').fill('HEMAT-01');
  await page.getByLabel('Produk pertama').selectOption({index:1});
  await page.getByLabel('Produk kedua').selectOption({index:1});
  await page.getByLabel('Harga paket').fill('8500');
  const save = page.getByText('Simpan paket',{exact:true});
  assert.ok(await save.isDisabled());
  await page.getByLabel('Produk kedua').selectOption({index:2});
  await save.click();
  const add = page.getByText('Tambah paket ke keranjang');
  await add.waitFor();
  assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth <= innerWidth));
  await add.click();
  assert.match(await page.getByTestId('cart-grand-total').innerText(),/8\.500/);
  await page.getByTestId('input-cash-tendered').fill('8500');
  await page.getByTestId('btn-checkout-cash').click();
  await page.getByTestId('receipt-modal').waitFor();
  await page.waitForFunction(() => document.querySelector('[data-testid="receipt-number"]')?.textContent?.startsWith('NSP-'));
  await page.getByTestId('btn-close-receipt').click();
  assert.match(await page.getByTestId('product-stock-OPN-A').innerText(), /Stok: 3/);
  assert.match(await page.getByTestId('product-stock-OPN-B').innerText(), /Stok: 4/);
  await menu('bundles');
  await page.getByText('Akhiri paket',{exact:true}).click();
  await page.getByText('Ketuk lagi untuk mengakhiri').click();
  await add.waitFor({state:'detached'});
  await menu('training');
  const lessons = page.locator('[data-lesson-id^="umkm-"]');
  await lessons.first().waitFor();
  assert.equal(await lessons.count(),12);
  await page.getByLabel('Cari materi').fill('harga paket');
  const card = page.locator('[data-lesson-id="umkm-paket"]');
  await card.locator('summary').click();
  await card.locator('select').selectOption('1');
  await card.getByText('Kirim jawaban').click();
  await card.getByText(/Lulus · Nilai 100/).waitFor();
  await page.getByText(/1 dari \d+ materi lulus/).waitFor();
  await page.getByText('Muat ulang pelatihan').click();
  await card.locator('summary').filter({hasText:'Lulus'}).waitFor();
  console.log('Mobile bundles and UMKM quizzes passed');
} finally {
  await browser.close();
}
