import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { chromium } from 'playwright-core';
import { fixtureD1, sqlString } from '../support/local-d1.mjs';
import { testTarget } from '../support/test-target.mjs';

const fixture = await testTarget('http://127.0.0.1:8799');
const workspace = '/api/v1/growth/business';
const baselinePath = '/api/v1/growth/baseline';
const goalPath = '/api/v1/growth/outcome-goals';
const retentionPath = '/api/v1/growth/customer-retention';
const expensePath = '/api/v1/finance/expenses';

async function send(status, method, route, token, body) {
  const response = await fixture.request(route, {
    method, headers: { ...(token && {Authorization:'Bearer ' + token}),
      ...(body !== undefined && {'Content-Type':'application/json'}) },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const payload = await response.json();
  assert.ok([status].flat().includes(response.status),
    method + ' ' + route + ' returned ' + response.status + ' ' + (payload.code ?? '') + ' ' + (payload.message ?? ''));
  return payload;
}

async function register(sector) {
  const email = 'growth-baseline-' + randomUUID() + '@newsystem-pos.test';
  const password = 'QA-Business-' + randomUUID() + '!';
  const account = await send(201,'POST','/api/v1/auth/register',null,{
    merchant_name:'Usaha Baseline QA',outlet_name:'Cabang QA',owner_name:'Pemilik QA',sector,email,password,device_name:'QA',
  });
  return {...account,email,password};
}

const [owner, neighbor] = await Promise.all([register('retail'), register('salon')]);
const cashier = await send(201,'POST','/api/v1/auth/devices/pair',owner.token,{
  role:'cashier',name:'Kasir QA',email:'qa-baseline-staff-'+randomUUID()+'@newsystem-pos.test',
  password:'QA-Staf-'+randomUUID()+'!',device_name:'Perangkat QA',
});
const read = (token=owner.token) => send(200,'GET',workspace,token);
const verify = () => send(200,'POST',workspace+'/verify',owner.token);
const fresh = await read();
const fromToday = offset => new Date(Date.parse(fresh.today+'T04:00:00Z')+offset*86_400_000).toISOString().slice(0,10);
const baselineInput = {
  idempotency_key:randomUUID(),period_end:fromToday(-1),
  owner_context:{priority:'customer_retention',note:'  Tingkatkan pembelian ulang  '},
};
assert.equal(fresh.baseline,null);
assert.equal(fresh.current.registered_outlets,1);
assert.equal(fresh.current.active_staff,1);
assert.equal(fresh.current.operating_profit.amount_idr,null);
assert.equal(fresh.current.retention.retention_bps,null);
await send(401,'GET',workspace);
await send(403,'GET',retentionPath,cashier.token);
await send(403,'POST',baselinePath,cashier.token,baselineInput);
await send(409,'POST',baselinePath,owner.token,baselineInput);

const target = (metric, target_value, label) => ({
  idempotency_key:randomUUID(),metric,target_value,label,starts_on:fromToday(-5),due_on:fresh.today,
});
const profitInput = target('operating_profit',180000,'Laba POS QA');
const retentionInput = target('customer_retention',6000,'Retensi pelanggan QA');
await send(400,'POST',goalPath,owner.token,{...retentionInput,target_value:10001});
await send(400,'POST',goalPath,owner.token,{...profitInput,due_on:fromToday(-6)});
const profit = await send(201,'POST',goalPath,owner.token,profitInput);
const returning = await send(201,'POST',goalPath,owner.token,retentionInput);
assert.equal(profit.baseline_start,fromToday(-11));
assert.equal(profit.baseline_end,fromToday(-6));
assert.equal(profit.progress.evidence.amount_idr,null);
assert.equal(returning.progress.evidence.retention_bps,null);
assert.equal((await send(200,'POST',goalPath,owner.token,profitInput)).id,profit.id);
await send(409,'POST',goalPath,owner.token,{...profitInput,target_value:181000});
await send(404,'POST',goalPath+'/'+profit.id+'/archive',neighbor.token);
await send(403,'POST',workspace+'/verify',cashier.token);
assert.equal((await read(neighbor.token)).goals.length,0);

const contacts = [];
for (let index=0; index<5; index++) {
  contacts.push(await send(201,'POST','/api/v1/crm/customers',owner.token,{
    idempotency_key:randomUUID(),name:'Profil QA '+index,member_code:'COHORT-'+index,
  }));
}
async function product(sku, price_idr, cost_idr) {
  return (await send(201,'POST','/api/v1/catalog/products',owner.token,{
    idempotency_key:randomUUID(),sku,name:sku,category:'QA',unit:'pcs',
    price_idr,cost_idr,opening_stock_milli:100000,min_stock_milli:0,
  })).product;
}
async function sale(item, customer) {
  const transaction_id=randomUUID();
  const result = await send(201,'POST','/api/v1/sync/push',owner.token,{
    transaction_id,idempotency_key:randomUUID(),client_created_at:new Date().toISOString(),was_offline:false,
    customer_id:customer?.id,items:[{product_id:item.id,quantity_milli:1000}],order_discount_idr:0,
    tax_bps:0,cash_tendered_idr:item.price_idr,
  });
  assert.equal(result.transaction.id,transaction_id);
  return transaction_id;
}
const refund = id => send(200,'POST','/api/v1/sales/'+id+'/refund',owner.token,{
  idempotency_key:randomUUID(),reason:'Retur skenario QA',
});
const bank = amount_idr => send(200,'POST',expensePath,owner.token,{
  idempotency_key:randomUUID(),amount_idr,category:'UTILITIES',funding:'BANK',
  description:'Pembayaran listrik QA',document_reference:'BIAYA-'+randomUUID(),
});
const known = await product('BARANG-HPP-QA',100000,40000);
const missing = await product('BARANG-TANPA-HPP-QA',30000,0);
const dates = [
  [-36,0],[-35,1],[-34,2],[-29,4],[-26,3],[-22,4],
  [-16,0],[-15,1],[-14,4],[-9,0],[-8,1],[-7,2],
  [-4,0],[-3,1],[-2,1],[-1,3],
];
const accepted = [];
for (const [date,index] of dates) {
  accepted.push({id:await sale(known,contacts[index]),date});
}
const merchant = sqlString(owner.merchant_id);
const records = accepted.map(({id,date}) => 'UPDATE sales_transactions SET accepted_at=' + sqlString(fromToday(date)+'T04:00:00+00:00')+
  ' WHERE id='+sqlString(id)+' AND merchant_id='+merchant+';').join('\n');
fixtureD1(`
 ${records}
 DELETE FROM growth_daily_sales WHERE merchant_id=${merchant};
 INSERT INTO growth_daily_sales(merchant_id,sale_day,sale_count,net_sales_idr)
 SELECT merchant_id,date(accepted_at,'+7 hours'),COUNT(*),SUM(grand_total_idr-tax_idr)
 FROM sales_transactions WHERE merchant_id=${merchant} AND status='COMPLETED' AND payment_method='CASH'
  AND payment_verification='PAID_VERIFIED' AND reconciliation_required=0
 GROUP BY merchant_id,date(accepted_at,'+7 hours');
 INSERT INTO operating_expenses(id,merchant_id,outlet_id,amount_idr,category,funding,description,document_reference,
  actor_id,device_id,recorded_at)
 VALUES (${sqlString(randomUUID())},${merchant},${sqlString(owner.outlet_id)},20000,'UTILITIES','BANK',
  'Biaya historis QA','HISTORY-BASELINE',${sqlString(owner.user_id)},${sqlString(owner.device_id)},${sqlString(fromToday(-8)+'T04:00:00+00:00')});`);

const before = await read();
assert.equal(before.current.operating_profit.confirmed_sales,13);
assert.equal(before.current.operating_profit.amount_idr,760000);
assert.equal(before.current.gross_margin_bps,6000);
assert.equal(before.current.retention.retention_bps,10000);
assert.equal(before.current.retention.followup_linked_sales,13);
assert.deepEqual(before.current.active_priorities,['operating_profit','customer_retention']);
const find = (state,id) => state.goals.find(goal=>goal.id===id);
assert.equal(find(before,profit.id).baseline.evidence.amount_idr,160000);
assert.equal(find(before,profit.id).progress.evidence.amount_idr,null);
const firstRetention = find(before,returning.id);
assert.equal(firstRetention.baseline.evidence.retention_bps,6666);
assert.equal(firstRetention.progress.evidence.cohort_customers,3);
assert.equal(firstRetention.progress.evidence.returning_customers,2);
assert.equal(firstRetention.progress.evidence.retention_bps,6666);
assert.equal(firstRetention.progress.evidence.followup_sales,4);

const paid = await bank(50000);
const incompleteHpp = await sale(missing);
assert.equal(find(await read(),profit.id).progress.evidence.amount_idr,null);
await refund(incompleteHpp);
const ready = await read();
assert.equal(find(ready,profit.id).progress.evidence.amount_idr,190000);
assert.ok(ready.goals.every(goal=>goal.achievement===null));
const verified = await Promise.all([verify(),verify()]);
for (const result of verified) {
  assert.equal(find(result,profit.id).achievement.evidence.evidence.amount_idr,190000);
  assert.equal(find(result,returning.id).achievement.evidence.evidence.retention_bps,6666);
}
assert.deepEqual(find(verified[0],profit.id).achievement,find(verified[1],profit.id).achievement);

const browser = await chromium.launch({executablePath:process.env.CHROME_PATH ||
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
try {
  const context = await browser.newContext({viewport:{width:390,height:844}});
  await fixture.grantBrowserAccess(context);
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror',error=>errors.push(error.message));
  await page.goto(new URL('/app/growth',fixture.base).href);
  await page.getByTestId('auth-tab-login').click();
  await page.getByTestId('input-email').fill(owner.email);
  await page.getByTestId('input-password').fill(owner.password);
  await page.getByTestId('input-device-name').fill('Chrome Business QA');
  await page.getByTestId('btn-auth-submit').click();
  await page.locator('.desk-toggle').click();
  if (await page.locator('.nav-more:not([open])').count()) await page.locator('.nav-more > summary').click();
  await page.getByTestId('tab-growth').click();
  await page.getByLabel('Prioritas usaha').selectOption('customer_retention');
  await page.getByLabel('Catatan kondisi usaha').fill(baselineInput.owner_context.note);
  const [baselineRequest] = await Promise.all([
    page.waitForRequest(request=>new URL(request.url()).pathname===baselinePath && request.method()==='POST'),
    page.getByRole('button',{name:'Simpan baseline awal',exact:true}).click(),
  ]);
  const actualInput = baselineRequest.postDataJSON();
  const saved = await send([200,201],'POST',baselinePath,owner.token,actualInput);
  await page.getByTestId('growth-baseline-saved').getByText('Tingkatkan pembelian ulang',{exact:true}).waitFor();
  assert.equal(saved.owner_context.note,'Tingkatkan pembelian ulang');
  assert.equal(saved.owner_context.priority,'customer_retention');
  assert.equal(saved.verified.retention.retention_bps,10000);
  assert.equal(saved.verified.operating_profit.amount_idr,760000);
  assert.deepEqual(await send(200,'POST',baselinePath,owner.token,actualInput),saved);
  await send(409,'POST',baselinePath,owner.token,{...actualInput,idempotency_key:randomUUID()});
  await send(409,'POST',baselinePath,owner.token,{...actualInput,owner_context:{note:'Ganti baseline',priority:null}});
  assert.equal((await read(neighbor.token)).baseline,null);

  await send(200,'POST',expensePath+'/'+paid.id+'/reverse',owner.token,{
    idempotency_key:randomUUID(),reason:'Pembalikan biaya QA',
  });
  assert.equal(find(await read(),profit.id).progress.evidence.amount_idr,null);
  await bank(150000);
  for (const receipt of accepted.filter(row=>[-4,-3,-2].includes(row.date))) await refund(receipt.id);
  const corrected = await read();
  assert.equal(find(corrected,profit.id).progress.evidence.amount_idr,-90000);
  assert.equal(find(corrected,returning.id).progress.evidence.retention_bps,0);
  assert.equal(find(corrected,profit.id).achievement.evidence.evidence.amount_idr,190000);
  assert.equal(find(corrected,returning.id).achievement.evidence.evidence.retention_bps,6666);
  assert.deepEqual(corrected.baseline,saved);
  await sale(known);
  await sale(known);
  const weaker = find(await read(),returning.id).progress.evidence;
  assert.equal(weaker.followup_linked_sales,1);
  assert.equal(weaker.followup_sales,3);
  assert.equal(weaker.retention_bps,null);
  assert.equal((await send(200,'GET',retentionPath,owner.token)).cohort_customers,3);

  await send(200,'POST',goalPath+'/'+profit.id+'/archive',owner.token);
  const archived = (await read()).archived_goals.find(item=>item.id===profit.id);
  assert.equal(archived.achievement.evidence.evidence.amount_idr,190000);
  assert.equal(archived.progress,null);
  console.log('Business baseline is immutable and tenant-scoped. Profit requires full HPP and posted expenses. Retention uses returning profiles and coverage, including a verified zero.');

  await page.getByRole('button',{name:'Perbarui kondisi dan target',exact:true}).click();
  await page.getByTestId('growth-business-status').filter({hasText:'Kondisi usaha diperbarui.'}).waitFor();
  await page.getByLabel('Jenis sasaran').selectOption('customer_retention');
  await page.getByLabel('Nama sasaran',{exact:true}).fill('Retensi Chrome QA');
  await page.getByLabel('Retensi yang ingin dicapai (%)').fill('58,25');
  await page.getByLabel('Mulai sasaran').fill(fromToday(-5));
  await page.getByLabel('Tenggat sasaran').fill(fresh.today);
  await page.getByRole('button',{name:'Simpan sasaran',exact:true}).click();
  await page.getByTestId('growth-outcome-goal').filter({hasText:'Retensi Chrome QA'}).getByText('58,25%',{exact:true}).waitFor();
  await page.getByText('Arsip laba dan retensi',{exact:true}).click();
  await page.getByTestId('growth-outcome-archive').getByTestId('growth-outcome-achievement').getByText(/190\.000/, {exact:false}).waitFor();
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
  await page.locator('.desk-toggle').click();
  await page.getByTestId('tab-customers').click();
  await page.getByText('Analisis pelanggan kembali',{exact:true}).click();
  await page.getByRole('heading',{name:'Retensi pelanggan',exact:true}).waitFor();
  await page.getByTestId('customer-retention-evidence').getByText(/periode pembanding kembali membeli/).waitFor();
  assert.deepEqual(errors,[]);
} finally {
  await browser.close();
}
console.log('Chrome mobile verified the saved baseline, decimal-percent form, archived profit evidence, and retention in CRM.');
