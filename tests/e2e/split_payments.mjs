import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { chromium } from 'playwright-core';
import { apiFixture, registerMerchantFixture } from '../support/merchant-fixtures.mjs';
import { testTarget } from '../support/test-target.mjs';

const target = await testTarget('http://127.0.0.1:8797');
const api = apiFixture(target.request);
const owner = await registerMerchantFixture(api, 'Pembayaran gabungan Chrome QA');
const product = await api('/api/v1/catalog/products', owner.token, {
  idempotency_key: randomUUID(), sku: 'MIXED-CHROME', name: 'Barang Checkout', unit: 'pcs', category: 'Persediaan',
  cost_idr: 4000, price_idr: 15000, opening_stock_milli: 2000, min_stock_milli: 0,
});
assert.equal(product.status, 201);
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
  await page.getByTestId('input-email').fill(owner.email);
  await page.getByTestId('input-password').fill(owner.password);
  await page.getByTestId('input-device-name').fill('Chrome pembayaran gabungan');
  await page.getByTestId('btn-auth-submit').click();
  await page.getByTestId('product-card-MIXED-CHROME').click();
  await page.getByTestId('pos-bank-enabled').check();
  await page.getByLabel('Nominal transfer (Rp)').fill('7000');
  await page.getByLabel('Referensi pembayaran masuk').fill('BANK-CHROME-7000');
  await page.getByTestId('pos-bank-confirmed').check();
  await page.getByTestId('pos-cash-due').filter({ hasText: /Rp8\.000/ }).waitFor();
  await page.getByTestId('input-cash-tendered').fill('10000');
  await page.getByTestId('btn-checkout-cash').click();
  await page.getByTestId('receipt-modal').getByText('Transfer bank (manual)', { exact: true }).waitFor();
  await page.getByTestId('receipt-modal').getByText('BANK-CHROME-7000', { exact: true }).waitFor();
  await page.getByTestId('btn-close-receipt').click();
  await page.locator('.desk-toggle').click();
  await page.getByTestId('tab-transactions').click();
  const refund = page.getByRole('button', { name: 'Catat refund gabungan', exact: true });
  await refund.waitFor();
  page.on('dialog', async dialog => {
    if (dialog.message().startsWith('Refund seluruh')) return dialog.accept('Barang rusak');
    assert.equal(dialog.type(), 'prompt');
    assert.match(dialog.message(), /Rp8\.000 tunai dan Rp7\.000/);
    await dialog.accept('REFUND-CHROME-7000');
  });
  await refund.click();
  await page.getByText('Refund selesai; stok & jurnal otomatis dibalik').waitFor();
  const sales = (await api('/api/v1/sales', owner.token)).data.sales;
  assert.deepEqual([sales.length, sales[0].status, sales[0].bank_tender.amount_idr, sales[0].bank_refund_reference],
    [1, 'REFUNDED', 7000, 'REFUND-CHROME-7000']);
  await page.locator(".phone-dock").getByText("Kasir").click();
  await page.getByTestId('product-card-MIXED-CHROME').click();
  await page.getByTestId("pos-bank-enabled").check();
  await page.getByTestId("manual-method").selectOption("qris");
  await page.getByLabel("Referensi pembayaran masuk").fill("QRIS-12345");
  await page.getByTestId("pos-bank-confirmed").check();
  assert.equal(await page.getByTestId("input-cash-tendered").isVisible(),false);
  await page.getByTestId("btn-checkout-cash").click();
  await page.getByTestId("receipt-modal").getByText("QRIS (manual)",{exact:true}).waitFor();
  await page.waitForFunction(()=>document.querySelector('[data-testid=receipt-number]')?.innerText.startsWith('NSP-'));
  console.log('Mobile Chrome verified manual QRIS');
  console.log('Mobile Chrome verified cash plus bank, cash amount and recorded bank refund with reference.');
} finally {
  await browser.close();
}
