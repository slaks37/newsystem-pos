import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { chromium } from 'playwright-core';
import { enrollPlatform, totp } from '../support/platform-auth.mjs';
import { apiFixture, registerMerchantFixture } from '../support/merchant-fixtures.mjs';
import { testTarget } from '../support/test-target.mjs';

const {base, request, grantBrowserAccess} = await testTarget('http://127.0.0.1:8797');
assert.equal((await (await request('/api/v1/health')).json()).environment, 'development');
const bootstrapSecret = process.env.KARSA_TEST_BOOTSTRAP_SECRET;
assert.ok(bootstrapSecret, 'Use a disposable local D1 with a bootstrap secret');

async function api(method, path, token, body) {
  const response = await request(path, {
    method,
    headers: { ...(token && {Authorization: 'Bearer ' + token}), ...(body && {'Content-Type': 'application/json'}) },
    body: body && JSON.stringify(body),
  });
  return {status: response.status, json: await response.json()};
}

function staffCredentials(name) {
  return {email: name + '-' + randomUUID() + '@karsa.test', password: 'QA-' + randomUUID() + '!a'};
}

const owner = staffCredentials('owner');
const invite = await api('POST', '/api/v1/platform/auth/bootstrap', bootstrapSecret, {...owner, name: 'Platform Owner QA'});
assert.equal(invite.status, 201);
const ownerSession = await enrollPlatform(api, owner, invite.json.enrollment_code);
const writer = staffCredentials('writer');
const writerInvite = await api('POST', '/api/v1/platform/auth/users', ownerSession.token, {...writer, name: 'Penulis QA', role: 'content_writer'});
assert.equal(writerInvite.status, 201);
const writerSession = await enrollPlatform(api, writer, writerInvite.json.enrollment_code);
const merchant = await registerMerchantFixture(apiFixture(request), 'Merchant QA');
assert.equal((await api('GET', '/api/v1/platform/console/access', merchant.token)).status, 401);
assert.equal((await api('GET', '/api/v1/auth/me', ownerSession.token)).status, 401);

const browser = await chromium.launch({
  executablePath: process.env.CHROME_PATH || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  headless: true,
});
try {
  const page = await browser.newPage({viewport: {width: 390, height: 844}});
  await grantBrowserAccess(page.context());
  const errors = [];
  let logins = 0;
  page.on('pageerror', error => errors.push(error.message));
  page.on('request', sent => {
    if (sent.url().endsWith('/api/v1/platform/auth/login')) logins += 1;
  });
  async function login(credentials, seed, path) {
    await page.goto(new URL(path, base).href);
    assert.equal(await page.locator('#platform-login-form').count(), 1);
    await page.locator('#platform-email').fill(credentials.email);
    await page.locator('#platform-password').fill(credentials.password);
    await page.locator('#platform-mfa-code').fill(totp(seed, 1));
    await page.getByRole('button', {name: 'Masuk', exact: true}).click();
  }

  await login(owner, ownerSession.seed, '/admin');
  await page.waitForFunction(() => document.querySelector('#overview-json').textContent.length > 0);
  await page.getByRole('link', {name: 'CMS & Blog'}).click();
  await page.locator('#portal-cms').waitFor({state: 'visible'});
  await page.getByRole('link', {name: 'Kemitraan', exact: true}).click();
  await page.locator('#portal-kemitraan').waitFor({state: 'visible'});
  await page.getByRole('link', {name: 'Platform', exact: true}).click();
  await page.locator('#portal-platform').waitFor({state: 'visible'});
  assert.equal(logins, 1);
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 390);
  assert.equal(await page.evaluate(() => localStorage.length + sessionStorage.length), 0);
  await page.getByRole('button', {name: 'Keluar', exact: true}).click();
  await page.locator('#platform-email').waitFor();

  await login(writer, writerSession.seed, '/studio');
  await page.locator('#portal-cms').waitFor({state: 'visible'});
  assert.equal(new URL(page.url()).hash, '#cms');
  assert.equal(await page.getByRole('link', {name: 'Platform', exact: true}).count(), 0);
  assert.equal(await page.getByRole('link', {name: 'Kemitraan', exact: true}).count(), 0);
  assert.deepEqual(errors, []);
  console.log('PASS one MFA login, three modules, CMS-only role, merchant isolation, mobile layout and logout');
} finally {
  await browser.close();
}
