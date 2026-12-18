import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { chromium } from 'playwright-core';
import { testTarget } from '../support/test-target.mjs';

const target = await testTarget('http://127.0.0.1:8797');
const email = `expense-chrome-${randomUUID()}@newsystem-pos.test`;
const password = `QA-${randomUUID()}!a`;
const owner = await target.request('/api/v1/auth/register', {
  method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({
    merchant_name: 'Biaya Chrome QA', outlet_name: 'Cabang', sector: 'retail',
    owner_name: 'Pemilik', email, password, device_name: 'Fixture',
  }),
});
assert.equal(owner.status, 201);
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
  await page.getByTestId('input-device-name').fill('Chrome Keuangan');
  await page.getByTestId('btn-auth-submit').click();
  await page.locator('.desk-toggle').click();
  if (await page.locator('.nav-more:not([open])').count()) await page.locator('.nav-more > summary').click();
  await page.getByTestId('tab-expenses').click();
  await page.getByLabel('Deskripsi', { exact: true }).fill('Perawatan etalase');
  await page.getByLabel('Nominal (Rp)', { exact: true }).fill('2400');
  await page.getByTestId('expense-category').selectOption('SERVICES');
  await page.getByTestId('expense-funding').selectOption('PAYABLE');
  await page.getByLabel('Referensi bukti', { exact: true }).fill('FKT-E2E-01');
  await page.getByRole('button', { name: 'Simpan biaya' }).click();
  const expense = page.getByRole('listitem').filter({ hasText: 'Perawatan etalase' });
  await expense.getByText('Utang operasional', { exact: true }).waitFor();
  const report = page.getByRole('region', { name: 'Ringkasan periode' });
  await report.getByText('Rp2.400', { exact: true }).waitFor();
  await expense.getByRole('button', { name: 'Balik biaya' }).click();
  await page.getByLabel('Alasan pembalik').fill('Salah memasukkan faktur');
  await page.getByRole('button', { name: 'Simpan jurnal pembalik' }).click();
  await expense.getByText('Dibalik · Salah memasukkan faktur').waitFor();
  await page.waitForFunction(() => [...document.querySelectorAll('dt')].some(label =>
    label.textContent === 'Biaya operasional' && label.nextElementSibling?.textContent === 'Rp0'));
  console.log('Mobile Chrome verified recording a payable expense, range summary and audited reversal.');
} finally {
  await browser.close();
}
