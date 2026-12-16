import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { chromium } from 'playwright-core';
import { testTarget } from '../support/test-target.mjs';

const target = await testTarget('http://127.0.0.1:8799');
const get = (path) => target.request(path, { redirect: 'manual' });
const home = await get('/');
assert.equal(home.status, 200);
assert.match(await home.text(), /<h1[^>]*>Semua bisnis besar pernah dimulai dari kecil\./);
for (const path of ['/pricing', '/pricing/']) {
  const oldPriceUrl = await get(path);
  assert.equal(oldPriceUrl.status, 301);
  assert.equal(oldPriceUrl.headers.get('location'), '/why-free');
}
const sitemap = await (await get('/sitemap.xml')).text();
assert.match(sitemap, /\/why-free<\/loc>/);
assert.doesNotMatch(sitemap, /\/pricing<\/loc>|\/app\//);
for (const [, path] of sitemap.matchAll(/<loc>[^<]*?:\/\/[^/<]+(\/[^<]*)<\/loc>/g)) {
  assert.equal((await get(path)).status, 200, path);
}

const browser = await chromium.launch({
  executablePath: process.env.CHROME_PATH || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  headless: true,
});
const errors = [];
const screenshotDir = process.env.NEWSYSTEM_POS_SCREENSHOTS;
try {
  for (const width of [390, 768, 1440]) {
    const context = await browser.newContext({
      viewport: { width, height: 960 },
      reducedMotion: 'reduce',
      javaScriptEnabled: false,
    });
    await target.grantBrowserAccess(context);
    const page = await context.newPage();
    page.on('pageerror', (error) => errors.push(error.message));
    await page.goto(target.base.origin, { waitUntil: 'networkidle' });
    assert.match(await page.getByRole('heading', { level: 1 }).innerText(), /Semua bisnis besar pernah dimulai dari kecil/);
    assert.equal(await page.locator('.chapter-beginning a[href="/app"]').first().isVisible(), true);
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true, 'No overflow at ' + width);
    assert.equal(await page.locator('.chapter-beginning img').evaluate((img) => img.complete && img.naturalWidth > 0), true);
    if (screenshotDir) {
      mkdirSync(screenshotDir, { recursive: true });
      await page.screenshot({ path: join(screenshotDir, 'beranda-' + width + '.png') });
    }
    await page.keyboard.press('Tab');
    assert.equal(await page.evaluate(() => document.activeElement.textContent), 'Lewati ke konten');
    await context.close();
  }

  const context = await browser.newContext({ viewport: { width: 390, height: 844 } });
  await target.grantBrowserAccess(context);
  const page = await context.newPage();
  page.on('pageerror', (error) => errors.push(error.message));
  const apiRequests = [];
  page.on('request', (request) => {
    const path = new URL(request.url()).pathname;
    if (path.startsWith('/api/') && path !== '/api/v1/public/journey-events') apiRequests.push(request.url());
  });
  await page.goto(new URL('/demo', target.base).href);
  const checkout = page.getByRole('button', { name: 'Simulasikan Pembayaran Tunai' });
  assert.equal(await checkout.isDisabled(), true);
  await page.getByLabel('Jenis usaha').selectOption('laundry');
  await page.getByRole('button', { name: 'Masukkan Cuci Sepatu ke keranjang' }).click();
  await page.getByRole('button', { name: 'Tambah Cuci Sepatu' }).click();
  await page.getByRole('button', { name: 'Kurangi Cuci Sepatu' }).click();
  await page.getByLabel('Uang diterima (Rp)').fill('30000');
  await checkout.click();
  assert.match(await page.getByRole('status').last().innerText(), /40\.000/);
  await page.getByLabel('Uang diterima (Rp)').fill('50000');
  await checkout.click();
  const receipt = page.getByRole('region', { name: 'Struk simulasi' });
  await receipt.waitFor();
  assert.match(await receipt.innerText(), /10\.000/);
  assert.equal(await receipt.getByRole('link').getAttribute('href'), '/app');
  assert.deepEqual(apiRequests, [], 'A demo may not call merchant APIs');
  await page.goto(new URL('/tools/kalkulator-target-omzet', target.base).href);
  const [calculation] = await Promise.all([
    page.waitForResponse((response) => new URL(response.url()).pathname === '/api/v1/public/tools/revenue-target'),
    page.getByRole('button', { name: 'Hitung Simulasi' }).click(),
  ]);
  assert.equal(calculation.status(), 200);
  const result = page.getByRole('region', { name: 'Hasil simulasi' });
  await result.waitFor();
  assert.match(await result.innerText(), /37\.500\.000/);
  assert.equal(apiRequests.length, 1);
  assert.equal(new URL(apiRequests[0]).pathname, '/api/v1/public/tools/revenue-target');

  assert.deepEqual(errors, []);
  await context.close();
} finally {
  await browser.close();
}
console.log('Homepage SSR, image, responsive widths, keyboard, pricing redirect, sitemap, and isolated cash demo passed.');
