import assert from 'node:assert/strict';
import { createHmac, randomUUID, timingSafeEqual } from 'node:crypto';
import { createServer } from 'node:http';
import { once } from 'node:events';
import { localD1, sqlString } from '../support/local-d1.mjs';

const base = new URL(process.env.NEWSYSTEM_POS_BASE_URL);
assert.ok(['localhost', '127.0.0.1', '[::1]'].includes(base.hostname), 'Use a disposable local Worker');
const port = Number(process.env.NEWSYSTEM_POS_TEST_WEBHOOK_PORT);
const destination = `http://127.0.0.1:${port}/subscribed`;
let signingSecret = '';
let behavior = 503;
let forbiddenRedirectCount = 0;
const received = [];
const failedAssertions = [];

const receiver = createServer(async (req, res) => {
  if (req.url === '/redirect-target') {
    forbiddenRedirectCount++;
    res.writeHead(204).end();
    return;
  }
  try {
    const pieces = [];
    for await (const part of req) pieces.push(part);
    const body = Buffer.concat(pieces);
    const data = JSON.parse(body.toString());
    const deliveryId = req.headers['x-newsystem-delivery'];
    const timestamp = req.headers['x-newsystem-timestamp'];
    const signature = req.headers['x-newsystem-signature'];
    const expected = 'v1=' + createHmac('sha256', signingSecret).update(`${timestamp}.${deliveryId}.`).update(body).digest('base64url');
    assert.ok(timingSafeEqual(Buffer.from(signature), Buffer.from(expected)));
    assert.ok(Math.abs(Number(timestamp) - Date.now() / 1_000) < 60);
    if (data.type === 'webhook.verification') {
      res.writeHead(204, { 'X-NewSystem-Verify': data.challenge }).end();
      return;
    }
    received.push({ data, deliveryId, signature });
    if (behavior === 302) res.writeHead(302, { Location: `http://127.0.0.1:${port}/redirect-target` }).end();
    else res.writeHead(behavior).end();
  } catch (err) {
    failedAssertions.push(err.message);
    res.writeHead(400).end();
  }
});
receiver.listen(port, '127.0.0.1');
await once(receiver, 'listening');

async function api(method, path, token, body) {
  const response = await fetch(new URL(path, base), {
    method,
    headers: { ...(token && { Authorization: 'Bearer ' + token }), ...(body && { 'Content-Type': 'application/json' }) },
    body: body && JSON.stringify(body),
  });
  return { status: response.status, data: await response.json() };
}

async function tick() {
  const response = await fetch(new URL('/__scheduled?cron=*+*+*+*+*', base));
  assert.equal(response.status, 200, await response.text());
  assert.deepEqual(failedAssertions, []);
}

try {
  const account = await api('POST', '/api/v1/auth/register', null, {
    merchant_name: 'Uji webhook', outlet_name: 'Cabang uji', sector: 'retail', owner_name: 'Penguji',
    email: `webhook-${randomUUID()}@newsystem-pos.test`, password: 'Test-only-pass-2026!', device_name: 'Fixture',
  });
  assert.equal(account.status, 201);
  const token = account.data.token;
  const managerUrl = '/api/v1/webhooks';
  assert.equal((await api('POST', managerUrl, token, {
    url: 'https://unapproved.example.com/incoming', events: ['transaction.completed'],
  })).status, 403);
  assert.equal((await api('POST', managerUrl, token, {
    url: destination, events: ['payment.settled'],
  })).status, 400);
  const created = await api('POST', managerUrl, token, { url: destination, events: ['transaction.completed'] });
  assert.equal(created.status, 201, JSON.stringify(created.data));
  signingSecret = created.data.signing_secret;
  const id = created.data.id;
  const path = managerUrl + '/' + id;
  const verified = await api('POST', path + '/verify', token);
  assert.equal(verified.status, 200, JSON.stringify(verified.data));
  assert.equal((await api('POST', path + '/verify', token)).status, 429);
  const product = await api('POST', '/api/v1/catalog/products', token, {
    idempotency_key: randomUUID(), sku: 'WEBHOOK-1', name: 'Barang uji webhook',
    category: 'Test', unit: 'pcs', price_idr: 5000, cost_idr: 1000, opening_stock_milli: 3000, min_stock_milli: 0,
  });
  assert.equal(product.status, 201);
  const sale = () => api('POST', '/api/v1/sync/push', token, {
    transaction_id: randomUUID(), idempotency_key: randomUUID(), client_created_at: new Date().toISOString(),
    was_offline: false, items: [{ product_id: product.data.product.id, quantity_milli: 1000 }],
    order_discount_idr: 0, tax_bps: 0, cash_tendered_idr: 5000, note: 'Fixture internal note',
  });
  const first = await sale();
  assert.equal(first.status, 201);
  const history = async () => {
    const result = await api('GET', path + '/history', token);
    assert.equal(result.status, 200);
    assert.equal(result.data.subscription.secret_cipher, undefined);
    return result.data.deliveries;
  };
  await tick();
  assert.equal(received.length, 1);
  assert.deepEqual(received[0].data, {
    schema_version: 1, type: 'transaction.completed', event_id: received[0].data.event_id,
    entity_id: first.data.transaction.id, merchant_id: account.data.merchant_id, outlet_id: account.data.outlet_id,
    outlet_seq: first.data.outlet_seq, occurred_at: first.data.transaction.accepted_at,
  });
  assert.equal((await history())[0].status, 'pending');
  assert.equal((await history())[0].last_http_status, 503);
  await tick();
  assert.equal(received.length, 1);
  behavior = 204;
  localD1(`UPDATE webhook_deliveries SET due_at=0 WHERE subscription_id=${sqlString(id)}`);
  await tick();
  assert.equal(received.length, 2);
  assert.equal(received[0].deliveryId, received[1].deliveryId);
  assert.equal((await history())[0].status, 'delivered');
  assert.equal((await history())[0].attempts, 2);

  const rotation = await api('POST', path + '/rotate', token);
  assert.equal(rotation.status, 200);
  assert.notEqual(rotation.data.signing_secret, signingSecret);
  signingSecret = rotation.data.signing_secret;
  const second = await sale();
  assert.equal(second.status, 201);
  behavior = 302;
  localD1(`UPDATE webhook_subscriptions SET scan_after=0 WHERE id=${sqlString(id)}`);
  await tick();
  assert.equal(forbiddenRedirectCount, 0);
  const dead = (await history()).find((delivery) => delivery.status === 'dead');
  assert.equal(dead.last_http_status, 302);
  behavior = 204;
  assert.equal((await api('POST', path + '/deliveries/' + dead.id + '/retry', token)).status, 200);
  await tick();
  assert.equal((await history()).find((delivery) => delivery.id === dead.id).status, 'delivered');
  assert.equal((await api('POST', path + '/disable', token)).status, 200);
  assert.equal((await api('POST', path + '/rotate', token)).status, 409);
  console.log('Webhook allowlist, signed verification and payload, retry, stable IDs, redirect blocking, rotation and redelivery passed.');
} finally {
  await new Promise((resolve, reject) => receiver.close((error) => error ? reject(error) : resolve()));
}
