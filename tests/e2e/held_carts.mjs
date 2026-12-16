import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { setTimeout as wait } from 'node:timers/promises';
import { chromium } from 'playwright-core';
import { apiFixture, registerMerchantFixture } from '../support/merchant-fixtures.mjs';
import { testTarget } from '../support/test-target.mjs';

const target = await testTarget('http://127.0.0.1:8797');
const api = apiFixture(target.request);
const buyer = await registerMerchantFixture(api, 'Keranjang browser');
const other = await registerMerchantFixture(api, 'Toko browser terpisah');
const product = await api('/api/v1/catalog/products', buyer.token, {
  idempotency_key: randomUUID(), sku: 'KERTAS-HELD', name: 'Kertas nota', unit: 'rim', category: 'Persediaan',
  price_idr: 10000, cost_idr: 4000, opening_stock_milli: 10000, min_stock_milli: 0,
});
assert.equal(product.status, 201);
const browser = await chromium.launch({
  executablePath: process.env.CHROME_PATH || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  headless: true,
});
const origin = new URL('/app', target.base).href;
const row = (page, name) => page.getByTestId('held-cart-row').filter({ hasText: name });
const productCard = (page) => page.getByTestId('product-card-KERTAS-HELD');

async function login(page, credentials) {
  await page.getByTestId('auth-tab-login').click();
  await page.getByTestId('input-email').fill(credentials.email);
  await page.getByTestId('input-password').fill(credentials.password);
  await page.getByTestId('input-device-name').fill('Kasir browser hold');
  await page.getByTestId('btn-auth-submit').click();
  await page.getByTestId('btn-logout').waitFor();
}

async function hold(page, label) {
  await page.getByLabel('Nama keranjang (opsional)', { exact: true }).fill(label);
  await page.getByTestId('btn-hold-cart').click();
  await row(page, label).waitFor();
}

try {
  const context = await browser.newContext({ viewport: { width: 390, height: 844 } });
  await target.grantBrowserAccess(context);
  const primary = await context.newPage();
  await primary.goto(origin);
  await login(primary, buyer);
  await productCard(primary).waitFor();
  await primary.evaluate(() => navigator.serviceWorker.ready.then(() => true));
  await primary.waitForFunction(() => Boolean(navigator.serviceWorker.controller));
  await context.setOffline(true);
  await productCard(primary).click();
  await primary.getByTestId('pos-apply-ppn').check();
  await hold(primary, 'Pesanan ditahan QA');
  assert.equal((await api('/api/v1/sales', buyer.token)).data.sales.length, 0);
  assert.equal((await api('/api/v1/inventory/products/' + product.data.product.id, buyer.token)).data.stock_milli, 10000);
  await primary.reload({ waitUntil: 'domcontentloaded' });
  await row(primary, 'Pesanan ditahan QA').getByRole('button', { name: 'Lanjutkan' }).click();
  await primary.getByTestId('held-cart-active').waitFor();
  assert.ok(await primary.getByTestId('pos-apply-ppn').isChecked());
  await productCard(primary).click();
  await hold(primary, 'Pesanan diperbarui QA');

  const secondary = await context.newPage();
  await secondary.goto(origin);
  for (const page of [primary, secondary]) {
    await row(page, 'Pesanan diperbarui QA').getByRole('button', { name: 'Lanjutkan' }).click();
    await page.getByTestId('held-cart-active').waitFor();
    await page.getByTestId('pos-cart-items').getByText('2 × Rp10.000').waitFor();
  }
  await Promise.all([primary, secondary].map((page) => page.getByTestId('btn-checkout-cash').click()));
  const winner = await Promise.any([primary, secondary].map(async (page) => {
    await page.getByTestId('receipt-modal').waitFor();
    return page;
  }));
  const rejected = winner === primary ? secondary : primary;
  await rejected.getByText(/Keranjang sudah berubah, dibayar, atau dibatalkan/).waitFor();
  await winner.getByTestId('receipt-modal').getByText('Rp22.200', { exact: true }).first().waitFor();
  await rejected.close();
  await winner.getByTestId('btn-close-receipt').click();
  await context.setOffline(false);
  await winner.evaluate(() => window.dispatchEvent(new Event('online')));
  let sale;
  for (let attempt = 0; attempt < 35; attempt += 1) {
    const response = await api('/api/v1/sales', buyer.token);
    if (response.data.sales?.length) {
      assert.equal(response.data.sales.length, 1);
      [sale] = response.data.sales;
      break;
    }
    await wait(1000);
  }
  assert.ok(sale, 'Expected one synchronized held sale');
  assert.equal(sale.id, sale.held_cart_id);
  assert.deepEqual([sale.items[0].quantity_milli, sale.tax_idr], [2000, 2200]);
  await winner.getByTestId('outbox-pending-badge').waitFor({ state: 'hidden' });
  await row(winner, 'Pesanan diperbarui QA').waitFor({ state: 'hidden' });

  await productCard(winner).click();
  await hold(winner, 'Draf pemilik awal');
  await winner.getByTestId('btn-logout').click();
  await login(winner, other);
  assert.equal(await row(winner, 'Draf pemilik awal').count(), 0);
  await winner.getByTestId('btn-logout').click();
  await login(winner, buyer);
  await row(winner, 'Draf pemilik awal').waitFor();
  winner.once('dialog', (dialog) => dialog.accept());
  await row(winner, 'Draf pemilik awal').getByRole('button', { name: 'Batalkan' }).click();
  await row(winner, 'Draf pemilik awal').waitFor({ state: 'hidden' });
  assert.equal((await api('/api/v1/sales', buyer.token)).data.sales.length, 1);
  console.log('Mobile Chrome verified offline hold, reload, updates, two-tab atomic checkout, sign-out isolation, cancellation and one cloud sale.');
} finally {
  await browser.close();
}
