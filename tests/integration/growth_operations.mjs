import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { chromium } from 'playwright-core';
import { testTarget } from '../support/test-target.mjs';

const fixture = await testTarget('http://127.0.0.1:8799');
const growth = '/api/v1/growth';
const outlets = growth + '/outlets';
const goals = growth + '/operation-goals';
const operations = growth + '/operations';
const courses = '/api/v1/team-training/lessons';

async function send(status, method, path, token, body) {
  const response = await fixture.request(path, {
    method,
    headers: {
      ...(token && {Authorization: 'Bearer ' + token}),
      ...(body !== undefined && {'Content-Type': 'application/json'}),
    },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const data = await response.json();
  assert.ok([status].flat().includes(response.status),
    method + ' ' + path + ' returned ' + response.status + ' ' + (data.message ?? ''));
  return data;
}

async function register(name) {
  const email = 'growth-operations-' + randomUUID() + '@newsystem-pos.test';
  const password = 'QA-Ops-' + randomUUID() + '!';
  const account = await send(201, 'POST', '/api/v1/auth/register', null, {
    merchant_name: name, outlet_name: 'Outlet pertama', owner_name: 'Pemilik QA', sector: 'retail',
    email, password, device_name: 'POS Growth QA',
  });
  return {...account, email, password};
}

async function product(token, sku) {
  const created = await send(201, 'POST', '/api/v1/catalog/products', token, {
    idempotency_key: randomUUID(), sku, name: sku, category: 'QA', unit: 'pcs',
    price_idr: 10000, cost_idr: 4500, opening_stock_milli: 20000, min_stock_milli: 0,
  });
  return created.product;
}

async function sale(token, id) {
  const transaction_id = randomUUID();
  const result = await send(201, 'POST', '/api/v1/sync/push', token, {
    idempotency_key: randomUUID(), transaction_id,
    client_created_at: new Date().toISOString(), was_offline: false,
    items: [{product_id: id, quantity_milli: 1000}],
    order_discount_idr: 0, tax_bps: 0, cash_tendered_idr: 10000,
  });
  assert.equal(result.transaction.id, transaction_id);
  return transaction_id;
}

async function stocktake(token, counts, post = true) {
  const path = '/api/v1/inventory/stocktakes';
  const sheet = await send(200, 'POST', path, token, {
    idempotency_key: randomUUID(), note: 'Pemeriksaan stok QA',
    product_ids: counts.map(count => count.product_id),
  });
  const current = await send(200, 'POST', path + '/' + sheet.summary.id + '/counts', token, {
    idempotency_key: randomUUID(), revision: sheet.summary.revision, counts,
  });
  if (post) {
    await send(200, 'POST', path + '/' + sheet.summary.id + '/apply', token, {
      idempotency_key: randomUUID(), revision: current.summary.revision,
    });
  }
}

const [owner, neighbor] = await Promise.all([register('Usaha Operasional QA'), register('Tetangga QA')]);
const read = () => send(200, 'GET', operations, owner.token);
const verify = () => send(200, 'POST', operations + '/verify', owner.token);
const {today} = await read();
const date = shift => new Date(Date.parse(today + 'T04:00:00Z') + shift * 86400000).toISOString().slice(0,10);
const command = (metric, label, target_value) => ({
  idempotency_key: randomUUID(), metric, label, target_value, starts_on: today, due_on: date(6),
});
const expansionInput = command('outlet_expansion','Pembukaan cabang QA',1);
const expansion = await send(201,'POST',goals,owner.token,expansionInput);
const training = await send(201,'POST',goals,owner.token,command('team_training','Staf lulus QA',1));
const find = (workspace, id) => workspace.goals.find(item => item.id === id);
assert.equal(expansion.baseline_start,date(-7));
assert.equal(expansion.baseline_end,date(-1));
assert.equal(expansion.baseline.evidence.registered_outlets,0);
assert.equal(expansion.progress.evidence.new_outlets,0);
assert.equal(training.progress.evidence.eligible_staff,0);
await send(401,'GET',operations);
await send(401,'GET',courses);
await send(400,'POST',goals,owner.token,{...expansionInput,target_value:0});
await send(400,'POST',goals,owner.token,{...expansionInput,due_on:date(-1)});
assert.equal((await send(200,'POST',goals,owner.token,expansionInput)).id,expansion.id);
await send(409,'POST',goals,owner.token,{...expansionInput,target_value:2});
await send(404,'POST',goals+'/'+expansion.id+'/archive',neighbor.token);
assert.equal((await send(200,'GET',operations,neighbor.token)).goals.length,0);

const plannedInput = {idempotency_key:randomUUID(),name:'Outlet belum buka',address:'Jl. Uji 30'};
const planned = await Promise.all([
  send([200,201],'POST',outlets,owner.token,plannedInput),
  send([200,201],'POST',outlets,owner.token,plannedInput),
]);
assert.equal(planned[0].id,planned[1].id);
await send(409,'POST',outlets,owner.token,{...plannedInput,name:'Outlet berbeda'});
assert.equal((await send(200,'GET',outlets,owner.token)).length,2);

const browser = await chromium.launch({
  executablePath:process.env.CHROME_PATH || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  headless:true,
});
const errors = [];
async function pageFor(route,email,password) {
  const context = await browser.newContext({viewport:{width:390,height:844}});
  await fixture.grantBrowserAccess(context);
  const page = await context.newPage();
  page.on('pageerror',error=>errors.push(error.message));
  await page.goto(new URL(route,fixture.base).href);
  await page.getByTestId('auth-tab-login').click();
  await page.getByTestId('input-email').fill(email);
  await page.getByTestId('input-password').fill(password);
  await page.getByTestId('input-device-name').fill('Chrome operasional QA');
  await page.getByTestId('btn-auth-submit').click();
  return page;
}

try {
  const page = await pageFor('/app/growth',owner.email,owner.password);
  const panel = page.locator('#growth-operations');
  await panel.getByRole('heading',{name:'Target outlet, stok, dan tim'}).waitFor();
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth <= innerWidth),true);
  await panel.getByRole('button',{name:'Kelola outlet dan staf'}).click();
  await page.getByLabel('Nama outlet baru').fill('Outlet Taman QA');
  await page.getByLabel('Alamat (opsional)').fill('Jalan Taman QA');
  await page.getByRole('button',{name:'Tambah outlet',exact:true}).click();
  await page.getByTestId('outlet-setup-status').filter({hasText:/Outlet Taman QA tersimpan/}).waitFor();
  const created = (await send(200,'GET',outlets,owner.token)).find(item=>item.name==='Outlet Taman QA');
  assert.ok(created);
  const assigned = page.getByLabel('Outlet penempatan');
  await assigned.locator('option',{hasText:'Outlet Taman QA'}).waitFor({state:'attached'});
  assert.equal(await assigned.inputValue(),created.id);
  const managerEmail = 'qa-outlet-manager-' + randomUUID() + '@newsystem-pos.test';
  const managerPassword = 'QA-Branch-' + randomUUID() + '!';
  await page.getByPlaceholder('Nama Karyawan',{exact:false}).fill('Manajer Taman QA');
  await page.getByPlaceholder('Email Karyawan').fill(managerEmail);
  await page.getByPlaceholder('Kata Sandi (min. 8 karakter)').fill(managerPassword);
  await page.getByLabel('Peran staf').selectOption('outlet_manager');
  await page.getByRole('button',{name:'Buat Akun Karyawan Outlet'}).click();
  await page.getByText(/Manajer Taman QA .* siap masuk di Outlet Taman QA/).waitFor();

  const manager = await send(200,'POST','/api/v1/auth/login',null,{
    email:managerEmail,password:managerPassword,device_name:'POS cabang baru QA',
  });
  assert.equal(manager.merchant_id,owner.merchant_id);
  assert.equal(manager.outlet_id,created.id);
  assert.equal(manager.role,'outlet_manager');
  await send(403,'GET',operations,manager.token);
  await send(403,'GET',outlets,manager.token);
  await send(403,'POST',outlets,manager.token,plannedInput);
  await send(404,'POST','/api/v1/auth/devices/pair',neighbor.token,{
    outlet_id:created.id,role:'cashier',name:'Kasir usaha lain',email:'neighbor-'+randomUUID()+'@newsystem-pos.test',
    password:'QA-Neighbour-'+randomUUID()+'!',device_name:'QA',
  });
  assert.equal((await send(200,'GET',outlets,neighbor.token)).length,1);
  assert.equal(find(await read(),training.id).progress.evidence.eligible_staff,1);
  assert.equal(find(await read(),training.id).progress.evidence.trained_staff,0);

  const worker = await pageFor('/app/training',managerEmail,managerPassword);
  const lesson = worker.locator('[data-lesson-id="starter-pos-shift"]');
  await lesson.getByText('Buka dan tutup shift kasir',{exact:true}).click();
  await lesson.getByLabel('Apa sumber saldo awal shift?').selectOption('1');
  await lesson.getByLabel('Apa yang dilakukan jika kas fisik dan catatan POS berbeda?').selectOption('0');
  await lesson.getByRole('button',{name:'Kirim jawaban'}).click();
  await lesson.getByTestId('training-quiz-status').filter({hasText:'Lulus · Nilai 100%'}).waitFor();

  const graded = await send(200,'GET',courses,manager.token);
  assert.ok(!graded.some(item=>item.questions.some(question=>Object.hasOwn(question,'correct_index'))));
  const firstPass = graded.find(item=>item.id==='starter-pos-shift').first_passed_at;
  assert.ok(firstPass);
  const quiz = lessonId => '/api/v1/learning/lessons/'+lessonId+'/quiz';
  assert.equal((await send(200,'POST',quiz('starter-pos-shift'),manager.token,{answers:[0,2]})).passed,false);
  assert.equal((await send(200,'POST',quiz('starter-pos-stock'),manager.token,{answers:[2,0]})).passed,true);
  assert.equal((await send(200,'POST',quiz('starter-pos-shift'),owner.token,{answers:[1,0]})).passed,true);
  assert.equal((await send(200,'GET',courses,manager.token)).find(item=>item.id==='starter-pos-shift').first_passed_at,firstPass);
  assert.equal(find(await read(),training.id).progress.evidence.trained_staff,1);

  const originProduct = await product(owner.token,'OP-HEAD');
  await sale(owner.token,originProduct.id);
  const branchProduct = await product(manager.token,'OP-BRANCH');
  const newerSale = await sale(manager.token,branchProduct.id);
  assert.deepEqual(find(await read(),expansion.id).progress.evidence,{
    new_outlets:1,operating_outlets:2,registered_outlets:3,
  });
  const second = await product(owner.token,'OP-SECOND');
  const third = await product(owner.token,'OP-THIRD');

  await page.locator('.desk-toggle').click();
  if (await page.locator('.nav-more:not([open])').count()) await page.locator('.nav-more > summary').click();
  await page.getByTestId('tab-growth').click();
  const form = panel.locator('form');
  await form.getByLabel('Jenis target').selectOption('stock_accuracy');
  await form.getByLabel('Nama sasaran operasional').fill('Akurasi produk QA');
  await form.getByLabel('Akurasi stok (%)').fill('75,25');
  await form.getByLabel('Tenggat operasional').fill(date(6));
  await form.getByRole('button',{name:'Simpan target operasional'}).click();
  const stockCard = panel.getByTestId('operation-goal').filter({hasText:'Akurasi produk QA'});
  await stockCard.getByText('75,25%',{exact:true}).waitFor();
  const stock = (await read()).goals.find(item=>item.metric==='stock_accuracy');
  assert.equal(stock.target_value,7525);
  assert.equal(stock.progress.evidence.accuracy_bps,null);

  await stocktake(owner.token,[{product_id:originProduct.id,counted_milli:19000}]);
  const check = async () => find(await read(),stock.id).progress.evidence;
  assert.equal((await check()).checked_products,1);
  assert.equal((await check()).accuracy_bps,null);
  const counts = [
    {product_id:originProduct.id,counted_milli:18000},
    {product_id:second.id,counted_milli:20000},
    {product_id:third.id,counted_milli:19500},
  ];
  await stocktake(owner.token,counts,false);
  assert.equal((await check()).checked_products,1);
  await stocktake(owner.token,counts);
  assert.deepEqual(await check(),{
    eligible_products:4,checked_products:3,matching_products:1,minimum_products:3,accuracy_bps:3333,
  });
  await stocktake(owner.token,counts);
  assert.equal((await check()).accuracy_bps,10000);

  const proofs = await Promise.all([verify(),verify()]);
  for (const item of [stock,training,expansion]) {
    assert.deepEqual(find(proofs[0],item.id).achievement,find(proofs[1],item.id).achievement);
    assert.ok(find(proofs[0],item.id).achievement);
  }
  await send(200,'POST','/api/v1/sales/'+newerSale+'/refund',manager.token,{
    idempotency_key:randomUUID(),reason:'Retur skenario operasional QA',
  });
  assert.equal(find(await read(),expansion.id).progress.evidence.new_outlets,0);
  assert.equal(find(await read(),expansion.id).achievement.evidence.evidence.new_outlets,1);
  const expansionCard=panel.getByTestId('operation-goal').filter({hasText:'Pembukaan cabang QA'});
  await expansionCard.getByRole('button',{name:'Arsipkan target operasional',exact:true}).click();
  const archive=panel.getByTestId('operation-archive');
  await archive.getByText('Arsip target operasional').click();
  await archive.getByTestId('operation-achievement').getByText(/Capaian pertama 1 outlet/).waitFor();
  assert.deepEqual(errors,[]);
  console.log('Browser verified outlet registration, branch staff placement, Academy quiz, decimal stock target and the archived expansion proof at 390px.');
  console.log('First confirmed sales, tenant isolation, first quiz passes, posted stock coverage, refunds and concurrent achievement verification passed.');
} finally {
  await browser.close();
}
