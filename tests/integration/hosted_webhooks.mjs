import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { testTarget } from '../support/test-target.mjs';
import { fixtureD1, sqlString } from '../support/local-d1.mjs';

assert.equal(process.env.NEWSYSTEM_POS_QA_ENV, 'staging');
const staging = await testTarget();
const sandboxOrigin = 'https://sandbox-pos.newsystem.space';
const sandboxSecret = JSON.parse(readFileSync('.wrangler/qa/sandbox/secrets.json')).QA_ACCESS_SECRET;
const receiver = new URL('/__qa/webhook-receiver/' + randomUUID(), sandboxOrigin);
const targetHealth = await fetch(sandboxOrigin + '/api/v1/health', {
  headers: { 'X-NewSystem-QA-Token': sandboxSecret }, redirect: 'error', signal: AbortSignal.timeout(15_000),
});
assert.equal(targetHealth.status, 200);
const sandboxHealth = await targetHealth.json();
assert.equal(sandboxHealth.environment, 'sandbox');
assert.equal(sandboxHealth.git_commit, process.env.NEWSYSTEM_POS_QA_REVISION);

async function api(method, path, token, body, status = 200) {
  const response = await staging.request(path, {
    method, headers: { ...(token && { Authorization: 'Bearer ' + token }), ...(body && { 'Content-Type': 'application/json' }) },
    body: body && JSON.stringify(body),
  });
  assert.equal(response.status, status, method + ' ' + path + ' returned ' + response.status);
  return response.json();
}
async function receive(method, body) {
  const result = await fetch(receiver, {
    method, headers: { 'X-NewSystem-QA-Token': sandboxSecret, 'Content-Type': 'application/json' },
    body: body && JSON.stringify(body), redirect: 'error', signal: AbortSignal.timeout(15_000),
  });
  assert.equal(result.status, method === 'GET' ? 200 : 204);
  if (method === 'GET') return result.json();
}

const merchant = await api('POST', '/api/v1/auth/register', null, {
  merchant_name: 'Hosted webhook QA', outlet_name: 'Fixture', sector: 'retail', owner_name: 'Penguji',
  email: `qa-webhook-${randomUUID()}@newsystem-pos.test`, password: `Qa-${randomUUID()}!`, device_name: 'Sandbox',
}, 201);

const created = await api('POST', '/api/v1/webhooks', merchant.token,
  { url: receiver.href, events: ['transaction.completed'] }, 201);
const subscription = '/api/v1/webhooks/' + created.id;
try {
  await receive('PUT', { signing_key: created.signing_secret, response_code: 503 });
  const verified = await api('POST', subscription + '/verify', merchant.token);
  assert.equal(verified.verified, true);
  const product = (await api('POST', '/api/v1/catalog/products', merchant.token, {
    idempotency_key: randomUUID(), sku: 'HOSTED-HOOK', name: 'Barang sintetis', category: 'Umum',
    unit: 'pcs', price_idr: 5000, cost_idr: 1000, opening_stock_milli: 3000, min_stock_milli: 0,
  }, 201)).product;
  await api('POST', '/api/v1/sync/push', merchant.token, {
    transaction_id: randomUUID(), idempotency_key: randomUUID(), client_created_at: new Date().toISOString(),
    was_offline: false, items: [{ product_id: product.id, quantity_milli: 1000 }],
    order_discount_idr: 0, tax_bps: 0, cash_tendered_idr: 5000,
  }, 201);
  const tick = () => api('POST', '/__qa/webhooks/tick', null);
  const history = async () => (await api('GET', subscription + '/history', merchant.token)).deliveries[0];
  await tick();
  const first = await history();
  const captured = await receive('GET');
  assert.equal(first.status, 'pending');
  assert.equal(first.last_http_status, 503);
  assert.equal(captured.attempts, 1);
  assert.equal(captured.last_delivery, first.id);
  assert.equal(captured.last_event, 'transaction.completed');
  assert.equal(captured.signing_key, undefined);
  await tick();
  assert.equal((await receive('GET')).attempts, 1, 'Respect the durable backoff window');
  await receive('PUT', { signing_key: created.signing_secret, response_code: 204 });
  fixtureD1(`UPDATE webhook_deliveries SET due_at=0 WHERE subscription_id=${sqlString(created.id)}`);
  await tick();
  const second = await history();
  assert.equal(second.id, first.id);
  assert.equal(second.status, 'delivered');
  assert.equal(second.attempts, 2);
  assert.equal((await receive('GET')).attempts, 2);
  console.log('Hosted staging-to-sandbox webhook signature, challenge, failed delivery, durable backoff and stable-ID retry passed.');
} finally {
  await Promise.allSettled([api('POST', subscription + '/disable', merchant.token), receive('DELETE')]);
}
