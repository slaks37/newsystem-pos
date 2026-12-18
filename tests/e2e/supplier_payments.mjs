import { chromium } from 'playwright-core';
import { apiFixture, registerMerchantFixture } from '../support/merchant-fixtures.mjs';
import { approveSupplierPurchase, receiveSupplierPurchase } from '../support/supplier-payable.mjs';
import { testTarget } from '../support/test-target.mjs';

const target = await testTarget('http://127.0.0.1:8797');
const api = apiFixture(target.request);
const { email, password, token } = await registerMerchantFixture(api, 'Pembayaran Browser QA');
const id = await approveSupplierPurchase(api, token);
await receiveSupplierPurchase(api, token, id);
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
  await page.getByTestId('input-device-name').fill('Chrome Utang Pemasok');
  await page.getByTestId('btn-auth-submit').click();
  await page.locator('.desk-toggle').click();
  if (await page.locator('.nav-more:not([open])').count()) await page.locator('.nav-more > summary').click();
  await page.getByTestId('tab-supplier-payables').click();
  await page.getByRole('button', { name: /SJ-UTANG-QA/ }).click();
  const outstanding = page.getByTestId('payable-outstanding');
  await outstanding.filter({ hasText: /^Rp15\.000$/ }).waitFor();
  await page.getByLabel('Nominal pembayaran (Rp)', { exact: true }).fill('4000');
  await page.getByLabel('Referensi transfer yang sudah dilakukan').fill('BANK-CHROME-QA');
  await page.getByRole('button', { name: 'Catat pembayaran bank' }).click();
  await outstanding.filter({ hasText: /^Rp11\.000$/ }).waitFor();
  await page.getByRole('button', { name: 'Balik pembayaran' }).click();
  await page.getByLabel('Alasan pembalik pembayaran').fill('Salah referensi transfer');
  await page.getByRole('button', { name: 'Simpan pembalik pembayaran' }).click();
  await outstanding.filter({ hasText: /^Rp15\.000$/ }).waitFor();
  await page.getByText('Jurnal pembalik · Salah referensi transfer').waitFor();
  console.log('Mobile Chrome verified recording a partial supplier payment, remaining balance and audited reversal.');
} finally {
  await browser.close();
}
