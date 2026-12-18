import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { chromium } from 'playwright-core';
import { fixtureD1, sqlString } from '../support/local-d1.mjs';
import { enrollPlatform, totp } from '../support/platform-auth.mjs';

const growth = '/api/v1/growth/score';
const methodPath = '/api/v1/public/growth/score-method';
const rules = '/api/v1/platform/growth-score/rules';
const cases = '/api/v1/partnership/applications';
const reviewCases = '/api/v1/platform/partnership/applications';
const customers = '/api/v1/crm/customers';
const tag = randomUUID().slice(0, 8);

export async function verifyGrowthAndPartnership({
  request, base, grantBrowserAccess, platformOwner, writer, editor, publisher, quizPath,
}) {
  const send = async (status, method, path, token, body) => {
    const reply = await request(method, path, token, body);
    assert.equal(reply.status, status, method + ' ' + path + ': ' + (reply.json?.code ?? '') + ' ' + (reply.json?.message ?? ''));
    return reply.json;
  };
  const getMethod = () => send(200, 'GET', methodPath);
  const createPlatformUser = async role => {
    const credentials = {email: role + '-' + tag + '@newsystem-pos.test', password: 'QA-Only-Pass-' + randomUUID() + '!'};
    const invitation = await send(201, 'POST', '/api/v1/platform/auth/users', platformOwner, {
      ...credentials, role, name: 'Test peninjau ' + tag,
    });
    return {...await enrollPlatform(request, credentials, invitation.enrollment_code), credentials};
  };
  const [admin, reviewer] = await Promise.all([
    createPlatformUser('platform_admin'), createPlatformUser('finance_admin'),
  ]);

  const initial = await getMethod();
  assert.equal(initial.rules.criteria.length, 6);
  const invalid = structuredClone(initial.rules);
  invalid.criteria[0].weight_pct += 1;
  await send(400, 'POST', rules + '/preview', platformOwner, invalid);
  const simulation = await send(200, 'POST', rules + '/preview', platformOwner, initial.rules);
  assert.equal(simulation.source, 'synthetic');
  assert.equal(simulation.scenarios[0].active.coverage_pct, 100);
  assert.equal(simulation.scenarios[1].active.score, null);
  const draftInput = {request_id: randomUUID(), rules: initial.rules, change_note: 'Uji proses penelaahan'};
  const draft = await send(201, 'POST', rules, platformOwner, draftInput);
  assert.equal((await send(201, 'POST', rules, platformOwner, draftInput)).version, draft.version);
  const changeRule = (status, action, token, revision) => send(status, 'POST',
    rules + '/' + draft.version + '/' + action, token, {revision, change_note: 'Penelaahan fixture'});
  const submitted = await changeRule(200, 'submit', platformOwner, draft.revision);
  await changeRule(403, 'approve', platformOwner, submitted.revision);
  const approved = await changeRule(200, 'approve', admin.token, submitted.revision);
  await changeRule(403, 'publish', admin.token, approved.revision);
  assert.equal((await getMethod()).version, initial.version);
  await changeRule(200, 'publish', platformOwner, approved.revision);
  const live = await getMethod();
  assert.equal(live.version, draft.version);
  assert.ok(!Object.hasOwn(live, 'created_by'));

  const publicGuide = () => request('GET', '/growth/score');
  const loadGuide = () => send(200, 'GET', '/api/v1/content/growth-score-guide', writer);
  const originalGuide = (await loadGuide()).item;
  const guideCopy = {
    title: 'Panduan Growth QA ' + tag, excerpt: 'Panduan indikator',
    body_markdown: '<b>Penjelasan pengujian ' + tag + '</b>',
  };
  const persistGuide = async copy => {
    const item = (await loadGuide()).item;
    return item
      ? send(200, 'PUT', '/api/v1/content/' + item.id, writer, {...copy, expected_version: item.version})
      : send(201, 'POST', '/api/v1/content', writer, {
        ...copy, slug: 'growth-score-guide', category: 'Website', content_type: 'LANDING_PAGE',
      });
  };
  const editGuide = (status, token, guide, target_status) => send(status, 'POST',
    '/api/v1/content/' + guide.id + '/transition', token, {target_status, expected_version: guide.version});
  const guide = await persistGuide(guideCopy);
  assert.ok(!(await publicGuide()).text.includes(guideCopy.title));
  await editGuide(200, writer, guide, 'IN_REVIEW');
  await editGuide(200, editor, guide, 'APPROVED');
  await editGuide(403, writer, guide, 'PUBLISHED');
  await editGuide(200, publisher, guide, 'PUBLISHED');
  assert.match((await publicGuide()).text, new RegExp('&lt;b&gt;Penjelasan pengujian ' + tag));
  const secondGuide = await persistGuide({...guideCopy, title: 'Draf privat ' + tag});
  const publishedPage = await publicGuide();
  assert.ok(publishedPage.text.includes(guideCopy.title) && !publishedPage.text.includes(secondGuide.title));
  await editGuide(200, publisher, secondGuide, 'UNPUBLISHED');

  // Keep repeat runs able to edit this staging fixture.
  if (originalGuide?.status === 'PUBLISHED') {
    const restored = await persistGuide({
      title: originalGuide.title, excerpt: originalGuide.excerpt, body_markdown: originalGuide.body_markdown,
    });
    await editGuide(200, writer, restored, 'IN_REVIEW');
    await editGuide(200, editor, restored, 'APPROVED');
    await editGuide(200, publisher, restored, 'PUBLISHED');
  }

  const register = async purpose => {
    const credentials = {email: 'growth-' + purpose + '-' + tag + '@newsystem-pos.test', password: 'QA-Merchant-' + randomUUID() + '!'};
    const session = await send(201, 'POST', '/api/v1/auth/register', null, {
      ...credentials, merchant_name: 'Usaha ' + purpose + ' ' + tag, outlet_name: 'Cabang QA',
      owner_name: 'Pemilik QA', device_name: 'Browser QA', sector: 'retail',
    });
    return {...session, credentials};
  };
  const [owner, outsider] = await Promise.all([register('growth'), register('outsider')]);
  const staff = await send(201, 'POST', '/api/v1/auth/devices/pair', owner.token, {
    role: 'cashier', name: 'Kasir QA', email: 'growth-cashier-' + tag + '@newsystem-pos.test',
    password: 'QA-Cashier-' + randomUUID() + '!', device_name: 'Kasir QA',
  });
  const fresh = await send(200, 'GET', growth, owner.token);
  assert.equal(fresh.report.score, null);
  assert.equal(fresh.report.coverage_pct, 0);
  assert.equal(fresh.report.components.length, 6);
  assert.ok(fresh.report.components.every(item => item.score === null && item.action));
  assert.deepEqual(fresh.history, []);
  await send(403, 'GET', growth, staff.token);

  const membership = await Promise.all([1, 2, 3].map(index =>
    send(201, 'POST', customers, owner.token, {
      idempotency_key: randomUUID(), name: 'Nama privat QA ' + index, phone: '081234567890', member_code: 'GROWTH-' + index,
    })));
  const lookupPath = '/api/v1/crm/membership/lookup';
  const found = await send(200, 'POST', lookupPath, staff.token, {member_code: 'growth-1'});
  assert.deepEqual(found, {customer_id: membership[0].id, member_code: 'GROWTH-1'});
  await send(404, 'POST', lookupPath, outsider.token, {member_code: 'GROWTH-1'});
  await send(403, 'GET', customers, staff.token);

  const products = [];
  for (const sku of ['GROWTH-LARIS', 'GROWTH-A', 'GROWTH-B']) {
    const {product} = await send(201, 'POST', '/api/v1/catalog/products', owner.token, {
      idempotency_key: randomUUID(), sku, name: sku, unit: 'pcs', category: 'QA',
      cost_idr: 2000, price_idr: 10000, opening_stock_milli: 100000, min_stock_milli: 0,
    });
    products.push(product);
  }
  const product = products[0];
  const saleInput = (index, quantity = 1) => ({
    transaction_id: randomUUID(), idempotency_key: randomUUID(), client_created_at: new Date().toISOString(),
    customer_id: membership[index % 3].id, was_offline: false,
    items: [{product_id: product.id, quantity_milli: quantity * 1000}],
    order_discount_idr: 0, tax_bps: 0, cash_tendered_idr: quantity * 10000,
  });
  const chosen = saleInput(0);
  await send(201, 'POST', '/api/v1/sync/push', staff.token, chosen);
  assert.equal((await send(200, 'POST', '/api/v1/sync/push', staff.token, chosen)).deduplicated, true);
  await send(409, 'POST', '/api/v1/sync/push', staff.token, {...chosen, customer_id: membership[1].id});
  const foreign = await send(201, 'POST', customers, outsider.token, {
    idempotency_key: randomUUID(), name: 'Kontak beda tenant', member_code: 'FOREIGN',
  });
  await send(404, 'POST', '/api/v1/sync/push', staff.token, {...saleInput(0), customer_id: foreign.id});
  const sales = [chosen];
  for (let index = 1; index < 22; index++) {
    const sale = saleInput(index, index >= 11 ? 2 : 1);
    await send(201, 'POST', '/api/v1/sync/push', staff.token, sale);
    sales.push(sale);
  }
  await send(200, 'POST', '/api/v1/sales/' + sales.at(-1).transaction_id + '/refund', owner.token, {
    idempotency_key: randomUUID(), reason: 'Retur catatan QA',
  });
  await send(200, 'POST', quizPath, owner.token, {answers: [0, 1]});

  const stocktakes = '/api/v1/inventory/stocktakes';
  const sheet = await send(200, 'POST', stocktakes, owner.token, {
    idempotency_key: randomUUID(), note: 'Pengujian skor', product_ids: products.map(item => item.id),
  });
  const sheetPath = stocktakes + '/' + sheet.summary.id;
  const stock = await send(200, 'POST', sheetPath + '/counts', owner.token, {
    idempotency_key: randomUUID(), revision: sheet.summary.revision,
    counts: sheet.lines.map(line => ({product_id: line.product_id, counted_milli: line.book_milli})),
  });
  await send(200, 'POST', sheetPath + '/apply', owner.token, {
    idempotency_key: randomUUID(), revision: stock.summary.revision,
  });

  const merchantId = sqlString(owner.merchant_id);
  const userId = sqlString(owner.user_id);
  const daysAgo = days => new Date(Date.parse(fresh.report.evidence.period_end + 'T04:00:00Z') -
    (days - 1) * 86400000).toISOString();
  const date = sqlString(daysAgo(2));
  const salesDates = sales.map((sale, index) => {
    const when = daysAgo(1 + index % 5 + (index < 11 ? live.rules.window_days : 0));
    return 'UPDATE sales_transactions SET accepted_at=' + sqlString(when) + ' WHERE id=' +
      sqlString(sale.transaction_id) + ' AND merchant_id=' + merchantId + ';';
  }).join('\n');
  const refreshAggregate = `DELETE FROM growth_daily_sales WHERE merchant_id=${merchantId};
    INSERT INTO growth_daily_sales(merchant_id,sale_day,sale_count,net_sales_idr)
    SELECT merchant_id,date(accepted_at,'+7 hours'),COUNT(*),SUM(grand_total_idr-tax_idr)
    FROM sales_transactions WHERE merchant_id=${merchantId} AND status='COMPLETED'
      AND payment_method='CASH' AND payment_verification='PAID_VERIFIED' AND reconciliation_required=0
    GROUP BY merchant_id,date(accepted_at,'+7 hours');`;
  const ledger = JSON.parse(fixtureD1(`
    ${salesDates}
    ${refreshAggregate}
    UPDATE stocktake_postings SET created_at=${date}
    WHERE stocktake_id=${sqlString(sheet.summary.id)};
    UPDATE academy_progress SET updated_at=${date} WHERE learner_id=${userId};
    SELECT COUNT(*) AS linked FROM sales_transactions WHERE merchant_id=${merchantId} AND customer_id IS NOT NULL;
  `)).at(-1).results[0];
  assert.equal(ledger.linked, 22);
  const insufficient = await send(200, 'POST', growth + '/snapshot', owner.token);
  assert.equal(insufficient.report.score, null);
  assert.equal(insufficient.report.coverage_pct, 70);
  assert.equal(insufficient.report.evidence.expenses_idr, null);

  const expenseId = sqlString(randomUUID());
  fixtureD1(`INSERT INTO operating_expenses (id,merchant_id,outlet_id,amount_idr,category,funding,description,
    document_reference,actor_id,device_id,recorded_at)
    VALUES (${expenseId},${merchantId},${sqlString(owner.outlet_id)},10000,'UTILITIES',
      'BANK','Fixture periode Growth','GROWTH-QA',${userId},${sqlString(owner.device_id)},${date});`);
  const [complete, concurrent] = await Promise.all(Array.from({length: 2}, () =>
    send(200, 'POST', growth + '/snapshot', owner.token)));
  assert.deepEqual(complete, concurrent);
  assert.equal(complete.report.coverage_pct, 100);
  assert.equal(complete.report.score, 100);
  const evidence = complete.report.evidence;
  assert.deepEqual([evidence.net_sales_idr, evidence.baseline_sales_idr, evidence.cost_idr, evidence.expenses_idr],
    [200000, 110000, 40000, 10000]);
  assert.deepEqual([evidence.sales_count, evidence.baseline_count, evidence.recorded_sales, evidence.customer_sales,
    evidence.repeat_customers, evidence.stocktake_lines, evidence.academy_quizzes], [10, 11, 11, 10, 3, 3, 1]);
  assert.equal(complete.history.length, 2);
  assert.ok(complete.report.changes.some(text => text.includes('70%') && text.includes('100%')));
  assert.deepEqual((await send(200, 'GET', growth, outsider.token)).history, []);

  assert.equal((await send(200, 'GET', cases, owner.token)).intake_enabled, true);
  const createCase = token => send(201, 'POST', cases, token, {
    idempotency_key: randomUUID(), title: 'Pendampingan usaha ' + tag,
    goals: 'Mengevaluasi cara menyusun ulang jadwal stok.', aim: 'mentoring',
  });
  const application = await createCase(owner.token);
  const foreignCase = await createCase(outsider.token);
  const path = cases + '/' + application.id;
  const reviewPath = reviewCases + '/' + application.id;
  await send(404, 'GET', path, outsider.token);
  await send(403, 'GET', cases, staff.token);
  await send(404, 'GET', reviewPath, platformOwner);
  await send(200, 'POST', cases + '/' + foreignCase.id + '/submit', outsider.token, {revision: foreignCase.revision});
  const intake = await send(200, 'POST', path + '/submit', owner.token, {revision: application.revision});
  await send(404, 'GET', reviewPath, reviewer.token);
  await send(403, 'GET', reviewCases, writer);
  await send(401, 'GET', reviewCases, owner.token);
  const assignment = await send(200, 'POST', reviewPath + '/assign', platformOwner, {
    revision: intake.revision, reviewer_id: reviewer.platform_user_id,
  });
  await send(404, 'GET', reviewCases + '/' + foreignCase.id, reviewer.token);
  const readEvidence = (status, scope, token = reviewer.token) =>
    send(status, 'POST', reviewPath + '/evidence', token, {scope});
  await readEvidence(403, 'growth_summary');
  await readEvidence(403, 'growth_summary', platformOwner);
  const review = await send(200, 'POST', reviewPath + '/review', reviewer.token, {
    revision: assignment.revision, action: 'screen', public_message: 'Pengajuan diterima.',
    internal_note: 'Catatan tim privat ' + tag,
  });
  assert.equal(review.status, 'screening');
  assert.ok(!JSON.stringify(await send(200, 'GET', path, owner.token)).includes('Catatan tim privat'));

  const consentRequest = {idempotency_key: randomUUID(), recipient_id: reviewer.platform_user_id,
    scopes: ['growth_summary'], days: 14, policy_version: 'partnership-evaluation-v1'};
  await send(404, 'POST', path + '/consent', outsider.token, consentRequest);
  await send(400, 'POST', path + '/consent', owner.token, {...consentRequest, policy_version: 'old'});
  const granted = await send(200, 'POST', path + '/consent', owner.token, consentRequest);
  assert.equal(granted.consents.length, 1);
  assert.equal(granted.consents[0].active, true);
  assert.equal((await readEvidence(200, 'growth_summary')).summary.score, 100);
  await readEvidence(403, 'financial_summary');

  const browser = await chromium.launch({executablePath: process.env.CHROME_PATH ||
    '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', headless: true});
  try {
    const context = await browser.newContext({viewport: {width: 390, height: 844}});
    await grantBrowserAccess(context);
    const page = await context.newPage();
    const failures = [];
    page.on('pageerror', error => failures.push(error.message));
    await page.goto(new URL('/app', base).href);
    await page.getByTestId('auth-tab-login').click();
    await page.getByTestId('input-email').fill(owner.credentials.email);
    await page.getByTestId('input-password').fill(owner.credentials.password);
    await page.getByTestId('input-device-name').fill('Browser QA');
    await page.getByTestId('btn-auth-submit').click();
    await page.locator('.desk-toggle').click();
    if (await page.locator('.nav-more:not([open])').count()) await page.locator('.nav-more > summary').click();
    await page.getByTestId('tab-growth').click();
    await page.getByTestId('growth-score-value').filter({hasText: '100/100'}).waitFor();
    await page.locator('.desk-toggle').click();
    await page.getByTestId('tab-customers').click();
    await page.getByText('Analisis pelanggan kembali', {exact: true}).click();
    await page.getByRole('heading', {name: 'Pertumbuhan pelanggan', exact: true}).first().waitFor();
    await page.getByText('3 anggota dari 3 kontak', {exact: false}).waitFor();
    await page.locator('.desk-toggle').click();
    if (await page.locator('.nav-more:not([open])').count()) await page.locator('.nav-more > summary').click();
    await page.getByTestId('tab-partnership').click();
    await page.getByRole('button', {name: application.title, exact: false}).click();
    await page.getByRole('heading', {name: 'Persetujuan berbagi ringkasan'}).waitFor();

    const consoleResponse = await page.goto(new URL('/capital', base).href);
    assert.match((await consoleResponse.allHeaders())['cache-control'], /no-store/);
    await page.getByLabel('Email staf platform').fill(reviewer.credentials.email);
    await page.getByLabel('Kata sandi', {exact: true}).fill(reviewer.credentials.password);
    await page.getByLabel('Kode autentikator atau pemulihan').fill(totp(reviewer.seed, 1));
    await page.getByRole('button', {name: 'Masuk', exact: true}).click();
    await page.getByRole('button', {name: application.title, exact: true}).click();
    await page.getByRole('button', {name: 'Buka ringkasan Growth Score'}).click();
    await page.getByText('100 / 100', {exact: true}).waitFor();
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
    assert.deepEqual(failures, []);
  } finally {
    await browser.close();
  }

  const revoke = await send(200, 'POST', path + '/consent/revoke', owner.token, {consent_id: consentRequest.idempotency_key});
  assert.equal(revoke.consents[0].active, false);
  await readEvidence(403, 'growth_summary');
  const extra = await send(200, 'POST', path + '/consent', owner.token, {
    ...consentRequest, idempotency_key: randomUUID(), scopes: ['financial_summary'],
  });
  const financial = await readEvidence(200, 'financial_summary');
  assert.equal(financial.summary.net_sales_idr, 200000);
  assert.ok(!JSON.stringify(financial).includes('Nama privat'));
  await send(200, 'POST', path + '/withdraw', owner.token, {revision: extra.application.revision});
  await readEvidence(404, 'financial_summary');
  const finalDetail = await send(200, 'GET', path, owner.token);
  assert.ok(finalDetail.consents.every(consent => !consent.active && consent.revoked_at));
  const audited = JSON.parse(fixtureD1(`SELECT scope, COUNT(*) AS total FROM partnership_evidence_access
    WHERE application_id=${sqlString(application.id)} GROUP BY scope ORDER BY scope;`))[0].results;
  assert.deepEqual(audited, [{scope:'financial_summary', total:1}, {scope:'growth_summary', total:2}]);
  fixtureD1(`INSERT INTO expense_reversals (id,expense_id,reason,actor_id,device_id,recorded_at)
    VALUES (${sqlString(randomUUID())},${expenseId},'Pengeluaran dicatat ganda',${userId},${sqlString(owner.device_id)},${date});`);
  const reversed = await send(200, 'POST', growth + '/snapshot', owner.token);
  assert.equal(reversed.report.score, null);
  assert.deepEqual(reversed.history.map(snapshot => snapshot.coverage_pct), [70, 100, 70]);
  assert.ok(reversed.report.changes.some(text => text.includes('100%') && text.includes('70%')));
}
