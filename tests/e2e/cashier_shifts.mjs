import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { chromium } from 'playwright-core';
import { testTarget } from '../support/test-target.mjs';

const target = await testTarget('http://127.0.0.1:8797');
const ownerEmail = `shift-browser-owner-${randomUUID()}@newsystem-pos.test`;
const cashierEmail = `shift-browser-cashier-${randomUUID()}@newsystem-pos.test`;
const password = `QA-${randomUUID()}!a`;
async function post(path, body, token) {
  const result = await target.request(path, {
    method: 'POST', headers: { 'Content-Type': 'application/json', ...(token && { Authorization: 'Bearer ' + token }) },
    body: JSON.stringify(body),
  });
  assert.equal(result.status, 201, path);
  return result.json();
}
const owner = await post('/api/v1/auth/register', {
  merchant_name: 'Kedai Shift Browser', outlet_name: 'Cabang Browser', sector: 'retail', owner_name: 'Pengelola',
  email: ownerEmail, password, device_name: 'Fixture owner',
});
await post('/api/v1/auth/devices/pair', {
  name: 'Kasir Shift Browser', role: 'cashier', email: cashierEmail, password, device_name: 'Fixture cashier',
}, owner.token);
await post('/api/v1/catalog/products', {
  idempotency_key: randomUUID(), sku: 'SHIFT-BROWSER', name: 'Barang Shift', category: 'Umum',
  unit: 'pcs', price_idr: 6000, cost_idr: 2000, opening_stock_milli: 3000, min_stock_milli: 0,
}, owner.token);

const browser = await chromium.launch({
  executablePath: process.env.CHROME_PATH || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', headless: true,
});
async function login(context, email) {
  await target.grantBrowserAccess(context);
  const page = await context.newPage();
  await page.goto(new URL('/app', target.base).href);
  await page.getByTestId('auth-tab-login').click();
  await page.getByTestId('input-email').fill(email);
  await page.getByTestId('input-password').fill(password);
  await page.getByTestId('input-device-name').fill('Chrome QA');
  await page.getByTestId('btn-auth-submit').click();
  await page.getByTestId('product-card-SHIFT-BROWSER').waitFor();
  return page;
}

try {
  const register = await browser.newContext({ viewport: { width: 900, height: 820 } });
  const cashier = await login(register, cashierEmail);
  await cashier.locator('.desk-toggle').click();
  if (await cashier.locator('.nav-more:not([open])').count()) await cashier.locator('.nav-more > summary').click();
  await cashier.getByTestId('tab-shifts').click();
  await cashier.getByTestId('shift-opening-cash').fill('20000');
  await cashier.getByTestId('shift-open').click();
  await cashier.getByText('Rp20.000', { exact: true }).first().waitFor();
  await cashier.getByLabel('Nominal (Rp)', { exact: true }).fill('5000');
  await cashier.getByLabel('Alasan', { exact: true }).fill('Setoran uang kecil');
  await cashier.getByTestId('drawer-submit').click();
  await cashier.locator('[data-testid="shift-expected"]:text-is("Rp25.000")').waitFor();
  await cashier.getByTestId('drawer-operation').selectOption('withdraw');
  await cashier.getByLabel('Nominal (Rp)', { exact: true }).fill('1000');
  await cashier.getByLabel('Alasan', { exact: true }).fill('Disimpan ke cadangan');
  await cashier.getByTestId('drawer-submit').click();
  await cashier.locator('[data-testid="shift-expected"]:text-is("Rp24.000")').waitFor();

  await cashier.locator('.desk-toggle').click();
  await cashier.getByTestId('tab-sell').click();
  await cashier.waitForFunction(() => navigator.serviceWorker.controller !== null);
  await register.setOffline(true);
  await cashier.reload({ waitUntil: 'domcontentloaded' });
  await cashier.getByTestId('product-card-SHIFT-BROWSER').click();
  await cashier.getByTestId('input-cash-tendered').fill('10000');
  await cashier.getByTestId('btn-checkout-cash').click();
  await cashier.getByTestId('receipt-number').waitFor();
  assert.match(await cashier.getByTestId('receipt-number').textContent(), /^LOKAL-/);
  await cashier.getByTestId('btn-close-receipt').click();
  await cashier.getByTestId('outbox-pending-badge').waitFor();
  await register.setOffline(false);
  await cashier.evaluate(() => window.dispatchEvent(new Event('online')));
  await cashier.getByTestId('outbox-pending-badge').waitFor({ state: 'hidden' });
  await cashier.locator('.desk-toggle').click();
  if (await cashier.locator('.nav-more:not([open])').count()) await cashier.locator('.nav-more > summary').click();
  await cashier.getByTestId('tab-shifts').click();
  await cashier.locator('[data-testid="shift-expected"]:text-is("Rp30.000")').waitFor();
  await cashier.getByLabel('Kas fisik saat tutup (Rp)').fill('29000');
  await cashier.getByTestId('shift-close').click();
  await cashier.locator('[data-testid="shift-report-status"]:text-is("Menunggu persetujuan")').waitFor();
  assert.match(await cashier.getByTestId('shift-discrepancy').textContent(), /1\.000/);

  const supervisor = await login(await browser.newContext({ viewport: { width: 390, height: 844 } }), ownerEmail);
  await supervisor.locator('.desk-toggle').click();
  if (await supervisor.locator('.nav-more:not([open])').count()) await supervisor.locator('.nav-more > summary').click();
  await supervisor.getByTestId('tab-shifts').click();
  await supervisor.getByRole('button', { name: /Kasir Shift Browser.*Menunggu persetujuan/ }).click();
  await supervisor.getByLabel('Alasan persetujuan selisih').fill('Kas fisik diverifikasi ulang.');
  await supervisor.getByTestId('shift-approve').click();
  await supervisor.locator('[data-testid="shift-report-status"]:text-is("Selesai")').waitFor();
  await supervisor.getByText('Catatan persetujuan · Kas fisik diverifikasi ulang.').waitFor();
  console.log('Chrome desktop and mobile viewport validated opening, movements, offline sale recovery, closing and second-user approval.');
} finally {
  await browser.close();
}
