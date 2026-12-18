import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { chromium } from 'playwright-core';
import { testTarget } from '../support/test-target.mjs';

const target = await testTarget('http://127.0.0.1:8797');
const email = `suppliers-chrome-${randomUUID()}@newsystem-pos.test`;
const password = `QA-${randomUUID()}!a`;
const owner = await target.request('/api/v1/auth/register', {
  method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({
    merchant_name: 'Pemasok Browser QA', outlet_name: 'Cabang', sector: 'retail', owner_name: 'Pemilik',
    email, password, device_name: 'Fixture',
  }),
});
assert.equal(owner.status, 201);
const browser = await chromium.launch({
  executablePath: process.env.CHROME_PATH || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', headless: true,
});
try {
  const context = await browser.newContext({ viewport: { width: 390, height: 844 } });
  await target.grantBrowserAccess(context);
  const page = await context.newPage();
  await page.goto(new URL('/app', target.base).href);
  await page.getByTestId('auth-tab-login').click();
  await page.getByTestId('input-email').fill(email);
  await page.getByTestId('input-password').fill(password);
  await page.getByTestId('input-device-name').fill('Chrome Supplier');
  await page.getByTestId('btn-auth-submit').click();
  await page.locator('.desk-toggle').click();
  if (await page.locator('.nav-more:not([open])').count()) await page.locator('.nav-more > summary').click();
  await page.getByTestId('tab-suppliers').click();
  await page.getByLabel('Kode pemasok', { exact: true }).fill('qa-coffee');
  await page.getByLabel('Nama pemasok', { exact: true }).fill('Pemasok Kopi Browser');
  await page.getByLabel('Nama kontak', { exact: true }).fill('Kontak Browser');
  await page.getByTestId('supplier-save').click();
  await page.getByRole('heading', { name: 'Detail pemasok' }).waitFor();
  assert.equal(await page.getByLabel('Kode pemasok', { exact:true }).inputValue(), 'QA-COFFEE');
  assert.ok(await page.getByLabel('Kode pemasok', { exact:true }).getAttribute('readonly') !== null);
  await page.getByLabel('Telepon kontak').fill('+62 21 555 0101');
  await Promise.all([
    page.waitForResponse(response => response.url().includes('/inventory/suppliers/') && response.request().method() === 'PUT' && response.ok()),
    page.getByTestId('supplier-save').click(),
  ]);
  await page.getByRole('button', { name: /Pemasok Kopi Browser.*QA-COFFEE.*Aktif/ }).click();
  await page.waitForFunction(() => document.querySelector('#supplier-phone')?.value === '+62 21 555 0101');
  await page.getByTestId('supplier-toggle').click();
  await page.getByRole('button', { name:'Aktifkan kembali' }).waitFor();
  await page.getByLabel('Status pemasok').selectOption('archived');
  await page.getByRole('button', { name:/Pemasok Kopi Browser.*Diarsipkan/ }).click();
  await page.getByTestId('supplier-toggle').click();
  await page.getByRole('button', { name:'Arsipkan pemasok' }).waitFor();
  await page.getByLabel('Status pemasok').selectOption('active');
  await page.getByRole('button', { name:/Pemasok Kopi Browser.*Aktif/ }).waitFor();
  console.log('Mobile Chrome viewport verified supplier contact, editing, archive filter and reactivation.');
} finally {
  await browser.close();
}
