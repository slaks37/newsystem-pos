import assert from 'node:assert/strict';
import { createHash, randomBytes, randomUUID } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import Ajv2020 from 'ajv/dist/2020.js';
import addFormats from 'ajv-formats';
import { chromium } from 'playwright-core';
import { ApiError, PosClient } from '../../sdk/typescript/dist/index.js';
import { testTarget } from '../support/test-target.mjs';

const { base, request: fixtureFetch, grantBrowserAccess } = await testTarget('http://127.0.0.1:8797');
const spec = JSON.parse(await readFile(new URL('../../contracts/openapi.yaml', import.meta.url), 'utf8'));
const hostedSpec = await (await fixtureFetch('/api/v1/openapi.json')).json();
assert.deepEqual(hostedSpec, spec, "The Worker must serve the committed contract");
const schemas = spec.components.schemas;
const validator = new Ajv2020({ strict: false });
addFormats(validator);
validator.addSchema({ $id: 'https://pos.newsystem.space/schema', components: { schemas } });
const refs = JSON.parse(JSON.stringify(spec).replaceAll('"#/components/schemas/', '"https://pos.newsystem.space/schema#/components/schemas/'));
const operations = new Set();
for (const [path, methods] of Object.entries(refs.paths)) {
  for (const [method, operation] of Object.entries(methods)) {
    assert.ok(operation.operationId && !operations.has(operation.operationId), `${method} ${path} must have a unique operation ID`);
    operations.add(operation.operationId);
  }
}
assert.ok(Object.keys(spec.paths).every((path) => !path.startsWith('/api/v1/platform/')));

function validate(schema, payload, context) {
  const valid = validator.compile(schema);
  assert.equal(valid(payload), true, `${context} ${JSON.stringify(valid.errors)}`);
}

async function request(method, route, { token, body, parameters = {}, query = {}, status = 200 } = {}) {
  const operation = refs.paths[route][method.toLowerCase()];
  const path = route.replace(/\{([^}]+)\}/g, (_match, name) => encodeURIComponent(parameters[name]));
  const url = new URL(path, base);
  for (const [key, value] of Object.entries(query)) url.searchParams.set(key, value);
  const headers = token ? { Authorization: 'Bearer ' + token } : {};
  let data;
  if (body !== undefined) {
    const media = Object.keys(operation.requestBody.content)[0];
    validate(operation.requestBody.content[media].schema, body, 'Request ' + operation.operationId);
    headers['Content-Type'] = media;
    data = media === 'application/json' ? JSON.stringify(body) : new URLSearchParams(body);
  }
  const response = await fixtureFetch(url, { method, headers, body: data });
  assert.equal(response.status, status, `${operation.operationId} expected ${status}, received ${response.status}`);
  assert.ok(response.headers.get('X-Request-ID'));
  const value = await response.json();
  const declared = operation.responses[status];
  const contract = declared.$ref ? refs.components.responses[declared.$ref.split('/').pop()] : declared;
  validate(contract.content['application/json'].schema, value, 'Response ' + operation.operationId);
  return value;
}

const email = `contract-${randomUUID()}@newsystem-pos.test`;
const password = 'Test-only-pass-2026!';
const merchant = await request('POST', '/api/v1/auth/register', {
  body: { merchant_name: 'Usaha kontrak API', outlet_name: 'Uji kontrak', sector: 'retail',
    owner_name: 'Penguji', email, password,
    device_name: 'Perangkat kontrak' },
  status: 201,
});
const token = merchant.token;
const other = await request('POST', '/api/v1/auth/register', {
  body: { merchant_name: 'Usaha berbeda', outlet_name: 'Cabang berbeda', sector: 'retail',
    owner_name: 'Penguji lain', email: `other-${randomUUID()}@newsystem-pos.test`, password: 'Test-only-pass-2026!',
    device_name: 'Perangkat lain' },
  status: 201,
});
const productInput = {
  idempotency_key: randomUUID(), sku: 'KONTRAK-1', barcode: null, name: 'Kopi kontrak',
  category: 'Minuman', unit: 'gelas', price_idr: 25_000, cost_idr: 10_000,
  opening_stock_milli: 5000, min_stock_milli: 2000,
};
const product = await request('POST', '/api/v1/catalog/products', { token, body: productInput, status: 201 });
const saleIds = [];
for (let index = 0; index < 2; index++) {
  const transaction_id = randomUUID();
  await request('POST', '/api/v1/sync/push', { token, status: 201, body: {
    transaction_id, idempotency_key: randomUUID(), client_created_at: new Date().toISOString(),
    was_offline: false, items: [{ product_id: product.product.id, quantity_milli: 1000 }],
    order_discount_idr: 0, tax_bps: 0, cash_tendered_idr: 25_000,
  } });
  saleIds.push(transaction_id);
}
const growth = await request('GET', '/api/v1/growth/progression', { token });
const financeGoal = await request('POST', '/api/v1/growth/financial-goals', {
  token, status: 201,
  body: { idempotency_key: randomUUID(), label: 'Margin kontrak API', metric: 'gross_margin',
    target_value: 3000, starts_on: growth.today, due_on: growth.today },
});
const evaluated = await request('POST', '/api/v1/growth/progression/refresh', { token });
assert.equal(evaluated.financial_goals[0].completion.measured_value, 6000);
await request('POST', '/api/v1/growth/financial-goals/{id}/archive', {
  token, parameters: { id: financeGoal.id },
});
const business = await request('GET','/api/v1/growth/business',{token});
assert.equal(business.baseline,null);
assert.equal(business.current.operating_profit.amount_idr,null);
assert.equal((await request('GET','/api/v1/growth/customer-retention',{token})).retention_bps,null);
await request('POST','/api/v1/growth/baseline',{
  token,status:409,body:{idempotency_key:randomUUID(),period_end:business.current.period_end,
    owner_context:{priority:'operating_profit',note:null}},
});
const outcome = await request('POST','/api/v1/growth/outcome-goals',{
  token,status:201,body:{idempotency_key:randomUUID(),label:'Laba kontrak QA',
    metric:'operating_profit',target_value:1000,starts_on:business.today,due_on:business.today},
});
assert.equal(outcome.progress.metric,'operating_profit');
assert.equal((await request('POST','/api/v1/growth/business/verify',{token})).goals[0].id,outcome.id);
await request('POST','/api/v1/growth/outcome-goals/{id}/archive',{token,parameters:{id:outcome.id}});
const operational = await request('GET','/api/v1/growth/operations',{token});
const outlet = await request('POST','/api/v1/growth/outlets',{
  token,status:201,body:{idempotency_key:randomUUID(),name:'Outlet kontrak Growth'},
});
assert.ok((await request('GET','/api/v1/growth/outlets',{token})).some(item=>item.id===outlet.id));
const operation = await request('POST','/api/v1/growth/operation-goals',{
  token,status:201,body:{idempotency_key:randomUUID(),label:'Ekspansi kontrak QA',
    metric:'outlet_expansion',target_value:1,starts_on:operational.today,due_on:operational.today},
});
assert.equal(operation.progress.evidence.new_outlets,0);
assert.equal((await request('POST','/api/v1/growth/operations/verify',{token})).goals[0].id,operation.id);
await request('POST','/api/v1/growth/operation-goals/{id}/archive',{token,parameters:{id:operation.id}});
assert.ok((await request('GET','/api/v1/team-training/lessons',{token})).some(item=>item.id==='starter-pos-shift'));
const scopes = 'products:read inventory:read finance:read sales:read reports:read';
const app = await request('POST', '/api/v1/integrations/apps', {
  token, status: 201, body: { display_name: 'Pengujian SDK', redirect_uri: 'https://example.com/pos-callback', scope: scopes },
});
const code_verifier = randomBytes(32).toString('base64url');
const authorizePayload = {
  client_id: app.id, redirect_uri: app.redirect_uri, response_type: 'code', code_challenge_method: 'S256',
  code_challenge: createHash('sha256').update(code_verifier).digest('base64url'), state: randomUUID(), scope: scopes,
};
const chrome = await chromium.launch({ executablePath: process.env.CHROME_PATH
  || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', headless: true });
try {
  const page = await chrome.newPage();
  await grantBrowserAccess(page.context());
  await page.route(app.redirect_uri + '**', (route) => route.fulfill({ status: 200, body: 'Callback fixture' }));
  const consent = new URL('/integrations/authorize', base);
  consent.search = new URLSearchParams({ ...authorizePayload, state: randomUUID() });
  await page.goto(consent.href);
  await page.getByLabel('Email').fill(email);
  await page.getByLabel('Kata sandi').fill(password);
  await page.getByRole('button', { name: 'Masuk dan periksa izin' }).click();
  await page.getByRole('heading', { name: app.display_name }).waitFor();
  await page.getByText('Membaca transaksi penjualan').waitFor();
  await page.getByRole('button', { name: 'Izinkan aplikasi' }).click();
  await page.waitForURL(app.redirect_uri + '**');
  const callback = new URL(page.url());
  assert.equal(callback.searchParams.get('state'), consent.searchParams.get('state'));
  assert.ok(callback.searchParams.get('code'));
} finally {
  await chrome.close();
}

await request('POST', '/api/v1/integrations/oauth/authorize', { token: other.token, body: authorizePayload, status: 404 });
await request('POST', '/api/v1/integrations/oauth/authorize', {
  token, body: { ...authorizePayload, redirect_uri: 'https://example.com/wrong-callback' }, status: 403,
});
const auth = await request('POST', '/api/v1/integrations/oauth/authorize', { token, body: authorizePayload, status: 201 });
assert.equal(auth.state, authorizePayload.state);
const form = { grant_type: 'authorization_code', client_id: app.id, redirect_uri: app.redirect_uri, code: auth.code, code_verifier };
await request('POST', '/api/v1/integrations/oauth/token', { body: { ...form, code_verifier: randomBytes(32).toString('base64url') }, status: 400 });

const anonymous = new PosClient({ baseUrl: base.origin, maxRetries: 0, fetch: fixtureFetch });
const replays = await Promise.allSettled(Array.from({ length: 2 }, () => anonymous.exchangeCode(app.id, auth.code, app.redirect_uri, code_verifier)));
const fulfilled = replays.filter((value) => value.status === 'fulfilled');
assert.equal(fulfilled.length, 1);
const denied = replays.find((value) => value.status === 'rejected');
assert.ok(denied.reason instanceof ApiError && denied.reason.code === 'invalid_grant');
const initial = fulfilled[0].value.data;
validate(refs.components.schemas.IntegrationTokenResponse, initial, 'Initial token');
const rotated = (await anonymous.refreshToken(app.id, initial.refresh_token)).data;
await assert.rejects(anonymous.refreshToken(app.id, initial.refresh_token), { status: 400 });
await request('GET', '/api/v1/catalog/products', { token: initial.access_token, status: 401 });
const connectionToken = rotated.access_token;
await request('POST', '/api/v1/catalog/products', { token: connectionToken, body: productInput, status: 403 });

const client = new PosClient({ baseUrl: base.origin, accessToken: connectionToken, maxRetries: 0, fetch: fixtureFetch });
const result = await client.listProducts();
assert.equal(result.data.products[0].id, product.product.id);
assert.ok(result.requestId);
assert.equal((await client.getProductStock(product.product.id)).data.stock_milli, 3000);
assert.equal((await client.getInventorySummary()).data.counts.active_products, 1);
assert.ok((await client.getStockMovements()).data.movements.length);
assert.equal((await client.getProfitSummary()).data.gross_profit_idr, 30_000);
assert.ok((await client.listFinancialJournals()).data.journals.length);
const paged = [];
for await (const tx of client.iterateTransactions(1)) paged.push(tx.id);
assert.deepEqual(paged, [...saleIds].reverse());
const detail = await client.getTransactionDetails(saleIds[0]);
assert.equal(detail.data.items[0].quantity_milli, 1000);
validate(refs.components.schemas.SaleTransactionDto, detail.data, 'Transaction detail');
await request('GET', '/api/v1/sales/{sale_id}', { token: other.token, parameters: { sale_id: saleIds[0] }, status: 404 });
await request('GET', '/api/v1/inventory/summary', { token });
await request('GET', '/api/v1/finance/journals', { token });
await request('GET', '/api/v1/reports/summary', { token });
await request('GET', '/api/v1/inventory/ledger', { token });

const rust = await promisify(execFile)('cargo', ['test', '--locked', '-p', 'newsystem-pos-sdk', '--test', 'merchant_contract'], {
  env: { ...process.env, NEWSYSTEM_POS_BASE_URL: base.origin, NEWSYSTEM_POS_TOKEN: connectionToken, NEWSYSTEM_POS_TEST_SALE_ID: saleIds[0] },
});
process.stdout.write(rust.stdout);
process.stderr.write(rust.stderr);

const connections = await request('GET', '/api/v1/integrations/connections', { token });
assert.ok(connections.connections[0].last_used_at);
await request('POST', '/api/v1/integrations/connections/{connection_id}/revoke', {
  token, parameters: { connection_id: connections.connections[0].id },
});
await assert.rejects(client.listProducts(), { status: 401 });
await request('POST', '/api/v1/integrations/apps/{app_id}/revoke', { token, parameters: { app_id: app.id } });

const supplier = await request('POST', '/api/v1/inventory/suppliers', {
  token, body: { idempotency_key: randomUUID(), code: 'CONTRACT', name: 'Pemasok kontrak' },
});
const purchaseRoute = '/api/v1/inventory/purchases';
const purchase = await request('POST', purchaseRoute, { token, body: {
  idempotency_key: randomUUID(), supplier_id: supplier.id, note: 'Uji kontrak pembelian',
  lines: [{ product_id: product.product.id, quantity_milli: 1500, unit_cost_idr: 12000 }],
} });
const purchaseId = { id: purchase.summary.id };
await request('GET', purchaseRoute, { token });
await request('GET', purchaseRoute + '/{id}', { token, parameters: purchaseId });
const approval = await request('POST', purchaseRoute + '/{id}/approve', {
  token, parameters: purchaseId, body: { idempotency_key: randomUUID(), revision: 1 },
});
await request('POST', purchaseRoute + '/{id}/receive', {
  token, parameters: purchaseId,
  body: { idempotency_key: randomUUID(), revision: approval.summary.revision, document_reference: 'QA-CONTRACT' },
});
await request('POST', purchaseRoute + '/{id}/cancel', {
  token, parameters: purchaseId, body: { idempotency_key: randomUUID(), revision: 1 }, status: 409,
});

const expensesRoute = '/api/v1/finance/expenses';
const expense = await request('POST', expensesRoute, { token, body: {
  idempotency_key: randomUUID(), amount_idr: 2000, category: 'SUPPLIES', funding: 'BANK',
  description: 'Biaya kontrak', document_reference: 'CONTRACT-FIN',
} });
const expenseId = { id: expense.id };
await request('GET', expensesRoute, { token });
await request('GET', expensesRoute + '/{id}', { token, parameters: expenseId });
await request('POST', expensesRoute + '/{id}/reverse', {
  token, parameters: expenseId, body: { idempotency_key: randomUUID(), reason: 'Uji jurnal pembalik' },
});
const recordedWib = new Date(Date.parse(expense.recorded_at) + 25200000).toISOString().slice(0, 10);
await request('GET', '/api/v1/finance/period-summary', { token, query: { from: recordedWib, through: recordedWib } });

const payablesRoute = '/api/v1/finance/supplier-payables';
await request('GET', payablesRoute, { token });
await request('GET', payablesRoute + '/{id}', { token, parameters: purchaseId });
const paymentId = randomUUID();
await request('POST', payablesRoute + '/{id}/payments', {
  token, parameters: purchaseId, body: { idempotency_key: paymentId, amount_idr: 700, bank_reference: 'CONTRACT-BANK-PAY' },
});
await request('POST', payablesRoute + '/{id}/payments/{payment_id}/reverse', {
  token, parameters: { ...purchaseId, payment_id: paymentId },
  body: { idempotency_key: randomUUID(), reason: 'Bukti kontrak pembalik pembayaran' },
});

const mixedSaleId = randomUUID();
await request('POST', '/api/v1/sync/push', { token, status: 201, body: {
  transaction_id: mixedSaleId, idempotency_key: randomUUID(), client_created_at: new Date().toISOString(),
  was_offline: false, items: [{ product_id: product.product.id, quantity_milli: 1000 }],
  order_discount_idr: 0, tax_bps: 0, cash_tendered_idr: 22000,
  bank_tender: { amount_idr: 3000, reference: 'CONTRACT-IN' },
} });
await request('POST', '/api/v1/sales/{sale_id}/refund', {
  token, parameters: { sale_id: mixedSaleId }, body: {
    idempotency_key: randomUUID(), reason: 'Bukti pembalik kontrak', bank_refund_reference: 'CONTRACT-OUT',
  },
});

let attempts = 0;
const retryClient = new PosClient({
  baseUrl: base.origin,
  fetch: async () => {
    attempts++;
    return attempts === 1
      ? new Response('{}', { status: 429, headers: { 'Retry-After': '0' } })
      : Response.json({ products: [] });
  },
});
await retryClient.listProducts();
assert.equal(attempts, 2);
attempts = 0;
const tokenClient = new PosClient({
  baseUrl: base.origin,
  fetch: async () => {
    attempts++;
    return new Response('{}', { status: 503 });
  },
});
await assert.rejects(tokenClient.refreshToken('example', 'test-only'), { status: 503 });
assert.equal(attempts, 1);
console.log(`OpenAPI: ${operations.size} operation IDs. Worker schemas, browser consent, PKCE single-use, refresh, scopes, revocation and Rust/TypeScript SDK checks passed.`);
