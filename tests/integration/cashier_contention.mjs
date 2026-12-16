import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { performance } from 'node:perf_hooks';
import { setTimeout as wait } from 'node:timers/promises';
import { fixtureD1, sqlString } from '../support/local-d1.mjs';
import { apiFixture, registerMerchantFixture } from '../support/merchant-fixtures.mjs';
import { testTarget } from '../support/test-target.mjs';

const target = await testTarget('http://127.0.0.1:8797');
let requests = 0;
const request = (...args) => {
  requests += 1;
  return target.request(...args);
};
const api = apiFixture(request);
const { token: owner } = await registerMerchantFixture(api, 'Konkurensi kasir QA');
const product = await api('/api/v1/catalog/products', owner, {
  idempotency_key:randomUUID(), sku:'CONTENTION-QA', name:'Barang QA', unit:'pcs', category:'Uji',
  price_idr:10500, cost_idr:3200, opening_stock_milli:100000, min_stock_milli:0,
});
assert.equal(product.status,201);
const id = product.data.product.id;
const tokens = [];
const concurrency = 3;
const salesPerCashier = 12;
const count = concurrency * salesPerCashier;
for (let cashier = 1; cashier <= concurrency; cashier += 1) {
  const member = await api('/api/v1/auth/devices/pair',owner,{
    name:'Kasir QA '+cashier,role:'cashier',email:'contention-'+randomUUID()+'@newsystem-pos.test',
    password:'QA-'+randomUUID()+'!a',device_name:'Konkurensi kasir',
  });
  assert.equal(member.status,201);
  tokens.push(member.data.token);
}

const command = () => ({
  transaction_id:randomUUID(), idempotency_key:randomUUID(), client_created_at:new Date().toISOString(),
  was_offline:false, items:[{product_id:id,quantity_milli:1000}],
  order_discount_idr:0, tax_bps:0, cash_tendered_idr:10500,
});

async function submit(token, payload) {
  const response = await request('/api/v1/sync/push', {
    method:'POST', headers:{ Authorization:'Bearer '+token, 'Content-Type':'application/json' },
    body:JSON.stringify(payload),
  });
  return { status:response.status, retry:response.headers.get('retry-after'), data:await response.json() };
}

let clientRetries = 0;
const samples = [];
const observedStatuses = {};
const start = performance.now();
await Promise.all(tokens.map(async (token) => {
  for (let index = 0; index < salesPerCashier; index += 1) {
    const payload = command();
    const sent = performance.now();
    for (let attempt = 0; attempt < 4; attempt += 1) {
      const response = await submit(token,payload);
      observedStatuses[response.status] = (observedStatuses[response.status] ?? 0)+1;
      if (response.status === 201 || response.status === 200) {
        assert.equal(response.data.transaction.id,payload.transaction_id);
        assert.equal(response.data.transaction.grand_total_idr,10500);
        samples.push(performance.now()-sent);
        break;
      }
      assert.equal(response.status,503, JSON.stringify(response.data));
      assert.equal(response.data.code,'OUTLET_SYNC_BUSY');
      assert.equal(response.retry,'1');
      assert.ok(attempt < 3, 'POS contention exceeded bounded retry allowance');
      clientRetries += 1;
      await wait(1000);
    }
  }
}));
const elapsed = performance.now()-start;
const summary = await api('/api/v1/reports/summary',owner);
const inventory = await api('/api/v1/inventory/products/'+id,owner);
const sales = await api('/api/v1/sales?limit=50',owner);
assert.equal(summary.data.sales_count,count);
assert.equal(summary.data.trial_balance_balanced,true);
assert.equal(summary.data.inventory_ledger_reconciled,true);
assert.equal(inventory.data.stock_milli,100000-1000*count);
assert.equal(sales.data.sales.length,count);
assert.equal(new Set(sales.data.sales.map(sale=>sale.receipt_number)).size,count);
assert.equal(samples.length,count);
samples.sort((a,b)=>a-b);
const percentile = (p) => Math.round(samples[Math.ceil(samples.length*p)-1]);
console.log(JSON.stringify({
  synthetic_cashiers:concurrency, sales:count, api_requests:requests, http_sale_statuses:observedStatuses,
  client_retries:clientRetries, end_to_end_ms:{p50:percentile(.5),p95:percentile(.95),max:percentile(1)},
  window_ms:Math.round(elapsed), sales_per_second:+(1000*count/elapsed).toFixed(2),
}));

if (!target.hosted) {
  const outlet = (await api('/api/v1/auth/me',owner)).data.outlet_id;
  const trigger = 'qa_pos_busy_' + randomUUID().replaceAll('-','');
  const payload = command();
  fixtureD1(`CREATE TRIGGER ${trigger} BEFORE UPDATE OF last_seq ON outlet_sync_state
    WHEN OLD.outlet_id = ${sqlString(outlet)}
    BEGIN SELECT RAISE(ABORT,'outlet_sequence_conflict'); END;`);
  try {
    const busy = await submit(tokens[0],payload);
    assert.deepEqual([busy.status,busy.retry,busy.data.code],[503,'1','OUTLET_SYNC_BUSY']);
    assert.equal((await api('/api/v1/sales',owner)).data.sales.length,count);
  } finally {
    fixtureD1('DROP TRIGGER '+trigger);
  }
  const first = await submit(tokens[0],payload);
  const replay = await submit(tokens[0],payload);
  assert.equal(first.status,201);
  assert.equal(first.data.transaction.id,payload.transaction_id);
  assert.equal(replay.data.deduplicated,true);
  assert.equal((await api('/api/v1/sales',owner)).data.sales.length,count+1);
  console.log('Forced sequence contention mapped to 503 and a replay kept a single sale after the outlet recovered.');
}
