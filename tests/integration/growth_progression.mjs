import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { chromium } from 'playwright-core';
import { fixtureD1, sqlString } from '../support/local-d1.mjs';
import { testTarget } from '../support/test-target.mjs';

const target = await testTarget('http://127.0.0.1:8799');
const progression = '/api/v1/growth/progression';
const goals = '/api/v1/growth/financial-goals';
const expenses = '/api/v1/finance/expenses';

async function api(status, method, path, token, body) {
  const result = await target.request(path, {
    method,
    headers: { ...(token && {Authorization: 'Bearer ' + token}),
      ...(body !== undefined && {'Content-Type': 'application/json'}) },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const payload = await result.json();
  assert.equal(result.status, status, method + ' ' + path + ' ' + (payload.code ?? '') + ' ' + (payload.message ?? ''));
  return payload;
}

async function register(sector) {
  const password = 'QA-Progress-' + randomUUID() + '!';
  const email = 'growth-progression-' + randomUUID() + '@newsystem-pos.test';
  const auth = await api(201, 'POST', '/api/v1/auth/register', null, {
    merchant_name: 'Growth QA ' + sector, outlet_name: 'Cabang QA', owner_name: 'Pemilik QA',
    sector, email, password, device_name: 'QA',
  });
  return {...auth, email, password};
}

const owner = await register('retail');
const service = await register('salon');
const cashier = await api(201, 'POST', '/api/v1/auth/devices/pair', owner.token, {
  role: 'cashier', name: 'Kasir QA', email: 'growth-progression-cashier-' + randomUUID() + '@newsystem-pos.test',
  password: 'QA-Staff-' + randomUUID() + '!', device_name: 'Kasir QA',
});
await api(401, 'GET', progression);
await api(403, 'GET', progression, cashier.token);
await api(403, 'POST', progression + '/refresh', cashier.token);
const overview = token => api(200, 'GET', progression, token);
const refresh = token => api(200, 'POST', progression + '/refresh', token);
const fresh = await overview(owner.token);
assert.equal(fresh.highest_level, null);
assert.equal(fresh.current_level, null);
assert.equal(fresh.next_level.level, 'starter');
assert.equal(fresh.total_xp, 0);
assert.ok(fresh.missions.some(mission => mission.code === 'catalog-costed'));
assert.ok(!(await overview(service.token)).missions.some(mission => mission.code === 'catalog-costed'));
const getDate = (offset = 0) => new Date(Date.parse(fresh.today + 'T04:00:00Z') + offset * 86_400_000).toISOString().slice(0,10);
const baselineDate = getDate(-1);
const command = (metric, target_value, label) => ({
  idempotency_key: randomUUID(), label, metric, target_value, starts_on: fresh.today, due_on: getDate(1),
});
const marginCommand = command('gross_margin', 5000, 'Margin uji e2e');
await api(400, 'POST', goals, owner.token, {...marginCommand, target_value: 10001});
await api(400, 'POST', goals, owner.token, {...marginCommand, due_on: getDate(-2)});
const margin = await api(201, 'POST', goals, owner.token, marginCommand);
assert.equal(margin.baseline_end, baselineDate);
assert.equal(margin.baseline_start, getDate(-2));
assert.equal(margin.progress.value, null);
assert.equal(margin.baseline.value, null);
assert.equal((await api(200, 'POST', goals, owner.token, marginCommand)).id, margin.id);
await api(409, 'POST', goals, owner.token, {...marginCommand, target_value: 5100});
const cash = await api(201, 'POST', goals, owner.token, command('cash_reserve', 60000, 'Kas uji e2e'));
assert.equal(cash.progress.value, null);
assert.equal(cash.baseline_start, baselineDate);
const future = await api(201, 'POST', goals, owner.token, {
  ...command('gross_margin', 4500, 'Margin terjadwal'), starts_on: getDate(2), due_on: getDate(5),
});
assert.equal(future.measured_through, null);
assert.equal(future.baseline.value, null);
await api(404, 'POST', goals + '/' + margin.id + '/archive', service.token);
await api(403, 'POST', goals, cashier.token, marginCommand);

async function product(token, sku, price, cost) {
  const created = await api(201, 'POST', '/api/v1/catalog/products', token, {
    idempotency_key: randomUUID(), sku, name: sku, category: 'QA', unit: 'pcs',
    opening_stock_milli: 100000, min_stock_milli: 0, price_idr: price, cost_idr: cost,
  });
  return created.product;
}
async function sale(token, item) {
  const command = { transaction_id: randomUUID(), idempotency_key: randomUUID(), client_created_at: new Date().toISOString(),
    was_offline: false, items: [{product_id: item.id,quantity_milli:1000}], order_discount_idr:0,
    tax_bps:0, cash_tendered_idr:item.price_idr };
  const saved = await api(201, 'POST', '/api/v1/sync/push', token, command);
  assert.equal(saved.transaction.id, command.transaction_id);
  return command.transaction_id;
}
const refund = (token, saleId) => api(200, 'POST', '/api/v1/sales/' + saleId + '/refund', token, {
  idempotency_key:randomUUID(), reason:'Koreksi fixture QA',
});
const bank = (token, amount_idr) => api(200, 'POST', expenses, token, {
  idempotency_key:randomUUID(), amount_idr, category:'UTILITIES', funding:'BANK',
  description:'Biaya listrik QA', document_reference:'KAS-' + randomUUID(),
});
const known = await product(owner.token,'BENDA-HPP',100000,40000);
const unknown = await product(owner.token,'BENDA-TANPA-HPP',35000,0);
await sale(owner.token,known);
const unknownSale = await sale(owner.token,unknown);
assert.deepEqual((await overview(owner.token)).financial_goals.find(row => row.id === margin.id).progress,
  {value:null,verified_records:1,total_records:2});
await refund(owner.token,unknownSale);
await bank(owner.token,20000);
const readOnly = await overview(owner.token);
assert.deepEqual(readOnly.financial_goals.find(row => row.id === margin.id).progress,
  {value:6000,verified_records:1,total_records:1});
assert.equal(readOnly.financial_goals.find(row => row.id === cash.id).progress.value,80000);
assert.ok(readOnly.financial_goals.every(row=>row.completion===null));
assert.equal(readOnly.total_xp,50);
const [saved, replay] = await Promise.all([refresh(owner.token), refresh(owner.token)]);
assert.equal(saved.total_xp,replay.total_xp);
assert.equal(saved.total_xp,170);
assert.equal(saved.level_history.length,1);
assert.equal(saved.highest_level,'starter');
assert.equal(saved.mission_history.filter(item=>item.mission_code.endsWith('-target-met')).length,2);
const shownMargin = saved.financial_goals.find(row=>row.id===margin.id);
const shownCash = saved.financial_goals.find(row=>row.id===cash.id);
assert.equal(shownMargin.completion.measured_value,6000);
assert.equal(shownCash.completion.measured_value,80000);
await bank(owner.token,35000);
const adjusted = await refresh(owner.token);
const adjustedCash = adjusted.financial_goals.find(row=>row.id===cash.id);
assert.equal(adjustedCash.progress.value,45000);
assert.deepEqual(adjustedCash.completion,shownCash.completion);
assert.equal(adjusted.total_xp,saved.total_xp);
await api(200,'POST',goals+'/'+cash.id+'/archive',owner.token);
await api(200,'POST',goals+'/'+cash.id+'/archive',owner.token);
const afterArchive = await overview(owner.token);
assert.ok(!afterArchive.financial_goals.some(row=>row.id===cash.id));
assert.equal(afterArchive.archived_financial_goals.find(row=>row.id===cash.id).completion.measured_value,80000);
assert.equal((await overview(service.token)).financial_goals.length,0);

const serviceItem = await product(service.token,'LAYANAN-QA',10000,2500);
const saleIds = [];
for (let index=0; index<8; index++) saleIds.push(await sale(service.token,serviceItem));
const quotedMerchant = sqlString(service.merchant_id);
const resetDates = saleIds.map((id,index) =>
  'UPDATE sales_transactions SET accepted_at=' + sqlString(getDate(-1-index%5)+'T04:00:00+00:00') +
  ' WHERE id=' + sqlString(id) + ' AND merchant_id=' + quotedMerchant + ';').join('\n');
fixtureD1(`
  ${resetDates}
  DELETE FROM growth_daily_sales WHERE merchant_id=${quotedMerchant};
  INSERT INTO growth_daily_sales (merchant_id,sale_day,sale_count,net_sales_idr)
  SELECT merchant_id,date(accepted_at,'+7 hours'),COUNT(*),SUM(grand_total_idr-tax_idr)
  FROM sales_transactions WHERE merchant_id=${quotedMerchant} AND status='COMPLETED'
   AND payment_method='CASH' AND payment_verification='PAID_VERIFIED' AND reconciliation_required=0
  GROUP BY merchant_id,date(accepted_at,'+7 hours');`);
const comparable = await api(201, 'POST', goals, service.token, {
  ...command('gross_margin', 9000, 'Margin pembanding QA'), starts_on: getDate(-3), due_on: getDate(-2),
});
assert.equal(comparable.baseline_start,getDate(-5));
assert.equal(comparable.baseline_end,getDate(-4));
assert.equal(comparable.measured_through,getDate(-2));
assert.equal(comparable.baseline.value,7500);
assert.equal(comparable.progress.value,7500);
const builder = await refresh(service.token);
assert.equal(builder.current_level,'builder');
assert.equal(builder.highest_level,'builder');
assert.equal(builder.next_level.level,'grower');
assert.deepEqual(builder.level_history.map(row=>row.level),['builder','starter']);
assert.equal(builder.total_xp,80);
assert.equal(builder.mission_history[0].mission_code,'sales-five-days');
assert.equal(builder.mission_history[0].actual,5);
await refund(service.token,saleIds.at(-1));
const declined = await refresh(service.token);
assert.equal(declined.highest_level,'builder');
assert.equal(declined.current_level,'starter');
assert.deepEqual(declined.level_history,builder.level_history);
assert.equal(declined.total_xp,80);
console.log('Financial goals use accepted sales, verified HPP and posted ledger balances. Completion, tenant isolation, refund, sector rules and XP retries passed.');

const browser = await chromium.launch({executablePath:process.env.CHROME_PATH ||
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
try {
  const context = await browser.newContext({viewport:{width:390,height:844}});
  await target.grantBrowserAccess(context);
  const page = await context.newPage();
  const errors=[];
  page.on('pageerror',error=>errors.push(error.message));
  await page.goto(new URL('/app/growth', target.base).href);
  await page.getByTestId('auth-tab-login').click();
  await page.getByTestId('input-email').fill(owner.email);
  await page.getByTestId('input-password').fill(owner.password);
  await page.getByTestId('input-device-name').fill('Browser QA Growth');
  await page.getByTestId('btn-auth-submit').click();
  await page.locator('.desk-toggle').click();
  if (await page.locator('.nav-more:not([open])').count()) await page.locator('.nav-more > summary').click();
  await page.getByTestId('tab-growth').click();
  await page.getByTestId('growth-current-level').filter({hasText:'Starter'}).waitFor();
  await page.getByTestId('growth-total-xp').filter({hasText:'170 XP'}).waitFor();
  await page.getByTestId('growth-mission-cash-reserve-target-met').getByText(/Terverifikasi/).waitFor();
  await page.getByLabel('Nama target keuangan').fill('Margin Chrome QA');
  await page.getByLabel('Margin target (%)').fill('30,50');
  await page.getByLabel('Mulai target keuangan').fill(fresh.today);
  await page.getByLabel('Batas target keuangan').fill(getDate(1));
  await page.getByRole('button',{name:'Simpan target keuangan'}).click();
  const row = page.getByTestId('growth-financial-goal').filter({hasText:'Margin Chrome QA'});
  await row.getByText('30,50%',{exact:true}).waitFor();
  await row.getByText(/Pencapaian tercatat 60,00%/).waitFor();
  await row.getByRole('button',{name:'Arsipkan target keuangan'}).click();
  await page.getByText('Target keuangan diarsipkan.',{exact:true}).waitFor();
  await page.getByText('Arsip target keuangan',{exact:true}).click();
  await page.getByTestId('growth-financial-archive').getByText('Margin Chrome QA',{exact:true}).waitFor();
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth <= innerWidth),true);
  assert.deepEqual(errors,[]);
} finally {
  await browser.close();
}
console.log('Chrome mobile verified level and mission XP, percentage entry with a comma, a verified margin goal and archive history.');
