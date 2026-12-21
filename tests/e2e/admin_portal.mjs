import assert from 'node:assert/strict';
import { createHash, randomBytes, randomUUID } from 'node:crypto';
import { chromium } from 'playwright-core';
import { enrollPlatform, totp } from '../support/platform-auth.mjs';
import { apiFixture, registerMerchantFixture } from '../support/merchant-fixtures.mjs';
import { testTarget } from '../support/test-target.mjs';

const {base, request, grantBrowserAccess} = await testTarget('http://127.0.0.1:8797');
assert.equal((await (await request('/api/v1/health')).json()).environment, 'development');
for (const path of ['/admin', '/admin/cinematic-preview']) {
  const probe = await request(path, {method: 'HEAD'});
  assert.equal(probe.status, 200);
  assert.match(probe.headers.get('cache-control'), /no-store/);
  assert.equal(await probe.text(), '');
}
const bootstrapSecret = process.env.NEWSYSTEM_POS_TEST_BOOTSTRAP_SECRET;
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
  return {email: name + '-' + randomUUID() + '@newsystem-pos.test', password: 'QA-' + randomUUID() + '!a'};
}

const owner = staffCredentials('owner');
const invite = await api('POST', '/api/v1/platform/auth/bootstrap', bootstrapSecret, {...owner, name: 'Platform Owner QA'});
assert.equal(invite.status, 201);
const ownerSession = await enrollPlatform(api, owner, invite.json.enrollment_code);
for (const path of ['/api/v1/content', '/api/v1/content/']) {
  assert.equal((await api('GET', path, ownerSession.token)).status, 200);
  assert.equal((await api('GET', path)).status, 401);
  assert.equal((await api('POST', path, ownerSession.token, {})).status, 400);
}
const writer = staffCredentials('writer');
const writerInvite = await api('POST', '/api/v1/platform/auth/users', ownerSession.token, {...writer, name: 'Penulis QA', role: 'content_writer'});
assert.equal(writerInvite.status, 201);
const writerSession = await enrollPlatform(api, writer, writerInvite.json.enrollment_code);
const configPath='/api/v1/content/blog-automation';
assert.equal((await api('GET',configPath,writerSession.token)).status,403);
assert.equal((await api('GET',configPath)).status,401);
if(process.env.BLOG_MCP_CLIENT_SECRET){
  const config=async action=>(await api(action?'POST':'GET',configPath,ownerSession.token,action?{action}:undefined)).json;
  const client_id='new-system-blog-chatgpt';
  const redirect_uri='https://chatgpt.com/connector_platform_oauth_redirect';
  const proof=randomBytes(32).toString('base64url');
  const oauth='/api/blog-mcp/oauth/';
  const authorization=oauth+'authorize?'+new URLSearchParams({response_type:'code',client_id,redirect_uri,scope:'blog:draft',state:'test',code_challenge_method:'S256',code_challenge:createHash('sha256').update(proof).digest('base64url')});
  const form=data=>({method:'POST',body:new URLSearchParams(data),redirect:'manual'});
  const key=(await config('pair')).code;
  const consent=await request(authorization,form({key}));
  assert.equal(consent.status,302);
  assert.equal((await request(authorization,form({key}))).status,401);
  const code=new URL(consent.headers.get('location')).searchParams.get('code');
  const grant={client_id,code,code_verifier:proof,grant_type:'authorization_code',redirect_uri};
  assert.equal((await request(oauth+'token',form({...grant,code_verifier:'invalid'}))).status,400);
  const tokens=await (await request(oauth+'token',form(grant))).json();
  assert.ok(tokens.access_token && (await config()).connected_until);
  const tools=()=>api('POST','/api/blog-mcp',tokens.access_token,{jsonrpc:'2.0',id:1,method:'tools/list',params:{}});
  assert.equal((await tools()).status,200);
  await config('revoke');
  assert.equal((await tools()).status,401);
}
const merchant = await registerMerchantFixture(apiFixture(request), 'Merchant QA');
assert.equal((await api('GET', '/api/v1/platform/console/access', merchant.token)).status, 401);
assert.equal((await api('GET', '/api/v1/auth/me', ownerSession.token)).status, 401);

if (process.env.NEWSYSTEM_POS_TEST_SHARDS === '1') {
  await registerMerchantFixture(apiFixture(request), 'Kedai Teratai');
  const other = await registerMerchantFixture(apiFixture(request), 'Toko Nusantara');
  const product = await api('POST','/api/v1/catalog/products',other.token,{
    idempotency_key:randomUUID(),sku:'QA',name:'Produk QA',category:'Minuman',unit:'pcs',
    price_idr:25000,cost_idr:12000,opening_stock_milli:10000,min_stock_milli:0,
  });
  assert.equal(product.status,201);
  const sale = await api('POST','/api/v1/sync/push',other.token,{
    transaction_id:randomUUID(),idempotency_key:randomUUID(),client_created_at:new Date().toISOString(),
    was_offline:false,items:[{product_id:product.json.product.id,quantity_milli:2000,discount_idr:0}],
    tax_bps:0,order_discount_idr:0,cash_tendered_idr:50000,
  });
  assert.equal(sale.status,201);
  const {clients} = (await api('GET','/api/v1/platform/clients',ownerSession.token)).json;
  assert.ok(clients.some(client => !client.primary && client.name === 'Toko Nusantara'));
  const overview = (await api('GET','/api/v1/platform/overview',ownerSession.token)).json;
  assert.equal(overview.total_merchants,clients.length);
  assert.equal(overview.total_devices,clients.reduce((sum,c) => sum+c.devices,0));
  assert.equal(overview.total_outlets,clients.reduce((sum,c) => sum+c.outlets,0));
}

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
  await page.locator('#recent .client-row').first().waitFor();
  assert.equal((await api('GET','/api/v1/platform/clients',writerSession.token)).status,403);
  assert.equal((await api('GET','/api/v1/platform/clients',merchant.token)).status,401);
  assert.equal(await page.locator('[data-portal-section]:visible').count(),9);
  assert.equal((await api('GET','/api/v1/platform/staff',writerSession.token)).status,403);
  assert.equal((await api('GET','/api/v1/platform/audit-logs',writerSession.token)).status,403);
  if (process.env.PORTAL_SCREENSHOT) {
    await page.setViewportSize({width:1366,height:900});
    await page.screenshot({path:process.env.PORTAL_SCREENSHOT,fullPage:true});
    await page.setViewportSize({width:390,height:844});
  }
  await page.getByRole('link', {name:'Klien',exact:true}).click();
  await page.locator('#search-client').fill('Tidak ditemukan');
  assert.equal(await page.locator('#client-list .client-row').count(),0);
  await page.locator('#search-client').fill('Merchant QA');
  await page.locator('#client-list button').first().click();
  await page.locator('#exp-purpose').waitFor();
  assert.ok(await page.locator('#exp-merchant-id').inputValue());
  await page.locator('#exp-purpose').fill('Pemeriksaan transaksi lokal');
  await page.locator('#btn-explore-tx').click();
  await page.getByText('Belum ada transaksi yang sesuai.').waitFor();
  if (process.env.NEWSYSTEM_POS_TEST_SHARDS === '1') {
    await page.getByRole('link',{name:'Klien',exact:true}).click();
    await page.locator('#search-client').fill('Toko Nusantara');
    await page.locator('#client-list button').click();
    await page.locator('#exp-purpose').fill('Periksa penjualan lintas database');
    await page.locator('#btn-explore-tx').click();
    await page.locator('#explorer-results button').click();
    await page.locator('#explorer-summary').getByText('Total Rp 50.000',{exact:true}).waitFor();
  }
  // Exercise the UI after a long session without waiting for the MFA window to expire.
  await page.route('**/api/v1/platform/audit-logs*', route => route.fulfill({
    status: 403, json: {code: 'STEP_UP_REQUIRED', message: 'Verifikasi ulang diperlukan.'},
  }), {times: 2});
  await page.getByRole('link',{name:'Log audit'}).click();
  const dialog = page.getByRole('dialog', {name: 'Verifikasi ulang'});
  await dialog.getByText('Batal').click();
  await page.locator('#portal-retry').click();
  await dialog.getByLabel('Kode autentikator 6 digit').fill('012345');
  await page.route('**/api/v1/platform/auth/mfa/step-up', route => {
    assert.deepEqual(route.request().postDataJSON(), {totp_code: '012345'});
    return route.fulfill({json: {verified: true}});
  }, {times: 1});
  await dialog.getByText('Verifikasi', {exact:true}).click();
  await dialog.waitFor({state:'hidden'});
  await page.locator('#audit-list').getByText('Terverifikasi').first().waitFor();
  assert.equal(await page.locator('#step-up-code').inputValue(), '');
  await page.getByRole('link',{name:'Tren pasar'}).click();
  await page.locator('#btn-load-trends').click();
  await page.locator('#trends-summary p').waitFor();
  await page.getByRole('link',{name:'Aturan skor'}).click();
  await page.locator('#growth-rule-console').waitFor();
  await page.getByRole('link',{name:'Tim & akses'}).click();
  await page.locator('#staff-list').getByText(/Penulis QA/).waitFor();
  await page.locator('#staff-role').selectOption('content_writer');
  assert.match(await page.locator('#role-description').textContent(),/draf/);
  const staff = staffCredentials('tester');
  await page.locator('#staff-form [name=name]').fill('Staf QA');
  await page.locator('#staff-form [name=email]').fill(staff.email);
  await page.locator('#staff-form [name=password]').fill(staff.password);
  await page.getByRole('button',{name:'Buat akun staf'}).click();
  await page.locator('#clear-code').waitFor();
  await page.locator('#clear-code').click();
  assert.equal(await page.locator('#staff-result').textContent(),'');
  await page.getByRole('link', {name: 'CMS & Blog'}).click();
  await page.locator('#portal-cms').waitFor({state: 'visible'});
  await page.getByRole('button',{name:'Pengaturan MCP & Autopost'}).click();
  await page.getByRole('button',{name:'Aktifkan autopost'}).click();
  await page.getByRole('button',{name:'Jeda autopost'}).click();
  await page.getByRole('button',{name:'Aktifkan autopost'}).waitFor();
  await page.getByRole('button',{name:'Buat kode penghubung'}).click();
  await page.locator('#blog-key').waitFor();
  assert.equal((await page.locator('#blog-key').inputValue()).length,43);
  await page.getByRole('button',{name:'Beranda',exact:true}).click();
  assert.equal(await page.locator('#blog-key').inputValue(),'');
  await page.locator('#homepage-editor-title').waitFor();
  await page.getByRole('button',{name:'Panduan skor',exact:true}).click();
  await page.locator('#growth-guide-heading').waitFor();
  const publicGuide = page.getByRole('link',{name:'Buka halaman publik'});
  assert.equal(await publicGuide.getAttribute('href'),'https://pos.newsystem.space/growth/score');
  assert.equal(await publicGuide.getAttribute('target'),'_blank');
  await page.getByRole('link', {name: 'Kemitraan', exact: true}).click();
  await page.locator('#portal-kemitraan').waitFor({state: 'visible'});
  await page.getByRole('link', {name: 'Ringkasan', exact: true}).click();
  await page.locator('#portal-platform').waitFor({state: 'visible'});
  assert.equal(logins, 1);
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 390);
  assert.equal(await page.evaluate(() => localStorage.length + sessionStorage.length), 0);
  await page.getByRole('button', {name: 'Keluar', exact: true}).click();
  await page.locator('#platform-email').waitFor();

  await login(writer, writerSession.seed, '/studio');
  await page.locator('#portal-cms').waitFor({state: 'visible'});
  assert.equal(new URL(page.url()).hash, '#cms');
  assert.equal(await page.getByRole('link', {name: 'Ringkasan', exact: true}).count(), 0);
  assert.equal(await page.getByRole('link', {name: 'Kemitraan', exact: true}).count(), 0);
  await page.evaluate(() => location.hash = 'clients');
  await page.waitForFunction(() => location.hash === '#cms');
  assert.equal(await page.locator('#portal-clients').isVisible(),false);
  assert.deepEqual(errors, []);
  console.log('PASS MFA, dashboard, client search, transaction lookup, staff provisioning, CMS tabs, role isolation, mobile layout and logout');
} finally {
  await browser.close();
}
