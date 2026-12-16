import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { mkdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { chromium } from 'playwright-core';
import { testTarget } from '../support/test-target.mjs';

const target = await testTarget('http://127.0.0.1:8799');
const chapterIds = ['beginning','starter','builder','grower','scaler','expander','academy','investment','purpose','future'];
const evidence = process.env.NEWSYSTEM_POS_CINEMATIC_EVIDENCE;
const eventsPath = '/api/v1/public/journey-events';
const browser = await chromium.launch({
  executablePath: process.env.CHROME_PATH || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  args: ['--enable-unsafe-swiftshader','--use-angle=swiftshader'],
  headless: true,
});
const problems = [];
const trackErrors = (page) => {
  page.on('pageerror', error => problems.push(error.message));
  page.on('response', response => {
    const path = new URL(response.url()).pathname;
    if ((path === eventsPath || path.startsWith('/site/journey/')) && response.status() >= 400) {
      problems.push(path + ' → ' + response.status());
    }
  });
};
const report = { chapters: {}, simulator: {}, fallback: {} };

async function scrollChapter(page, id, offset = .12) {
  await page.evaluate(({ id, offset }) => {
    const rows = [...document.querySelectorAll('[data-chapter]')];
    const index = rows.findIndex(row => row.dataset.chapter === id);
    const pivot = row => {
      const {top, height} = row.getBoundingClientRect();
      return top + scrollY + Math.min(130, height * .27);
    };
    const top = pivot(rows[index]);
    const next = rows[index + 1] ? pivot(rows[index + 1]) : top + rows[index].offsetHeight;
    const line = innerHeight * (matchMedia('(max-width: 700px)').matches ? .44 : .48);
    scrollTo({top: Math.max(0, top - line + (next - top) * offset), behavior:'instant'});
  },{id,offset});
  await page.waitForFunction(id => document.querySelector('[data-cinematic]').dataset.activeChapter === id, id);
}

async function worldInfo(page) {
  return page.locator('.world-stage').evaluate(stage => ({
    scene: stage.dataset.world,
    outlets: Number(stage.dataset.outletModels),
    triangles: Number(stage.dataset.triangles),
    progress: Number(stage.closest('[data-cinematic]').dataset.sceneProgress),
    visible: stage.getBoundingClientRect().top < innerHeight && getComputedStyle(stage.parentElement).visibility === 'visible',
  }));
}

async function open(options) {
  const ctx = await browser.newContext(options);
  await target.grantBrowserAccess(ctx);
  const page = await ctx.newPage();
  trackErrors(page);
  return {page, ctx};
}

try {
  if (evidence) await mkdir(join(evidence, 'screenshots'), {recursive:true});
  for (const width of evidence ? [1440,390,768,1920] : [1440,390]) {
    const {page, ctx} = await open({viewport:{width,height: width === 390 ? 844 : 930}});
    await page.goto(target.base.origin);
    const root = page.locator('[data-cinematic]');
    await page.waitForFunction(() => document.querySelector('[data-cinematic]').dataset.view === 'live', null, {timeout:25000});
    assert.equal(await page.locator('[data-chapter]').count(), 10);
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
    const id = (await worldInfo(page)).scene;
    assert.match(id, /^[0-9a-f-]{36}$/);
    report.chapters[width] = {};
    const keys = [768,1920].includes(width) ? ['beginning'] : chapterIds;
    for (const chapter of keys) {
      await scrollChapter(page, chapter);
      const frame = await worldInfo(page);
      assert.equal(frame.visible,true, chapter);
      assert.equal(frame.scene,id,'The same scene must persist through all anchors');
      if (chapter === 'beginning') assert.equal(frame.outlets,1);
      if (chapter === 'expander') assert.equal(frame.outlets,4);
      assert.ok(frame.triangles > 40_000, chapter);
      assert.equal(await page.locator('[data-chapter-link="' + chapter + '"]').getAttribute('aria-current'),'location');
      report.chapters[width][chapter] = frame;
      if (evidence) await page.screenshot({path:join(evidence,'screenshots',width+'-'+chapter+'.png')});
    }
    if (keys.length === 1) {
      await ctx.close();
      continue;
    }
    await scrollChapter(page,'beginning');
    assert.equal((await worldInfo(page)).outlets,1);
    const next = page.locator('[data-chapter-link="builder"]');
    await next.focus();
    await page.keyboard.press('Enter');
    await page.waitForURL('**/#bab-builder');
    await page.waitForFunction(() => document.querySelector('[data-cinematic]').dataset.activeChapter === 'builder');

    if (width === 1440) {
      await page.locator('#journey-simulator-form').scrollIntoViewIfNeeded();
      const simulator = page.locator('.simulator-visual');
      await page.locator('select[name="sector"]').selectOption('carwash');
      await page.locator('input[name="targetOutlets"]').fill('14');
      await page.locator('input[name="targetRevenue"]').fill('125000000');
      await page.waitForFunction(() => document.querySelector('.simulator-visual').dataset.outlets === '14');
      assert.match(await page.locator('[data-result="growth"]').innerText(), /150%/);
      assert.match(await page.locator('[data-result="milestone"]').innerText(), /Multi-Outlet/);
      assert.equal(await simulator.getAttribute('data-sector'),'carwash');
      if(evidence)await page.screenshot({path:join(evidence,'screenshots','1440-simulator.png')});
      report.simulator.desktop = {sector:'carwash', models:14, desiredGrowth:150};

      const reduce = page.getByRole('button', {name:'Kurangi Animasi',exact:true});
      await reduce.click();
      assert.equal(await root.getAttribute('data-view'),'static');
      assert.equal(await reduce.getAttribute('aria-pressed'),'true');
      await page.reload();
      assert.equal(await root.getAttribute('data-motion'),'reduced');
      await reduce.click();
      await scrollChapter(page,'beginning');
      await page.waitForFunction(() => document.querySelector('[data-cinematic]').dataset.view === 'live', null, {timeout:25000});
      // Simulate the browser's context-loss event and verify the static chapter stays readable.
      await page.locator('.world-canvas').evaluate(canvas => canvas.dispatchEvent(new Event('webglcontextlost',{cancelable:true})));
      assert.equal(await root.getAttribute('data-view'),'static');
      assert.equal(await page.getByRole('heading',{level:1}).isVisible(), true);
      report.fallback.contextLoss=true;
    }
    await ctx.close();
  }

  const {page,ctx} = await open({viewport:{width:390,height:844}, reducedMotion:'reduce'});
  const writes = [];
  page.on('request', req => {
    if(req.method()==='POST' && ['/api/v1/growth/targets','/api/v1/growth/operation-goals'].includes(new URL(req.url()).pathname)) {
      writes.push(req);
    }
  });
  await page.goto(target.base.origin);
  await page.waitForFunction(() => document.querySelector('[data-cinematic]').dataset.motion === 'reduced');
  assert.equal(await page.locator('[data-cinematic]').getAttribute('data-view'),'static');
  await page.locator('select[name="sector"]').selectOption('laundry');
  await page.locator('select[name="objective"]').selectOption('expansion');
  await page.locator('input[name="targetOutlets"]').fill('4');
  await page.locator('input[name="targetRevenue"]').fill('75000000');
  assert.equal(await page.locator('[data-simulator-branches] i').count(),4);
  if(evidence){
    await page.locator('.simulator-visual').scrollIntoViewIfNeeded();
    await page.screenshot({path:join(evidence,'screenshots','390-simulator-static.png')});
  }
  await page.locator('[data-plan-submit]').click();
  await page.waitForURL('**/app/growth?perjalanan=1');
  const sector = page.getByTestId('select-sector');
  await sector.waitFor({timeout:20000});
  assert.equal(await sector.inputValue(), 'laundry');
  await page.getByTestId('input-merchant-name').fill('Laundry Simulasi QA');
  await page.getByTestId('input-owner-name').fill('Pemilik QA');
  await page.getByTestId('input-email').fill('journey-qa-'+randomUUID()+'@newsystem-pos.test');
  await page.getByTestId('input-password').fill('QA example only! '+randomUUID());
  const [registration] = await Promise.all([
    page.waitForResponse(res => new URL(res.url()).pathname === '/api/v1/auth/register'),
    page.getByTestId('btn-auth-submit').click(),
  ]);
  assert.equal(registration.status(),201);
  const panel = page.getByTestId('journey-plan');
  await panel.waitFor({timeout:25000});
  assert.match(await panel.innerText(),/75\.000\.000/);
  assert.equal(writes.length,0);
  const {token} = await registration.json();
  const auth = {headers:{Authorization:'Bearer '+token}};
  const oldProfile = await target.request('/api/v1/growth/profile',auth).then(x=>x.json());
  assert.equal(oldProfile.targets.length,0);
  const date = new Date(Date.now()+(7+24*27)*3600000).toISOString().slice(0,10);
  await panel.getByLabel('Batas target (WIB)').fill(date);
  await panel.getByRole('button',{name:'Konfirmasi dan simpan target'}).click();
  await page.getByText('Target omzet dan ekspansi tersimpan.',{exact:true}).waitFor({timeout:15000});
  assert.equal(writes.length,2);
  const saved = await target.request('/api/v1/growth/profile',auth).then(x=>x.json());
  assert.equal(saved.targets[0].target_idr,75000000);
  const operations = await target.request('/api/v1/growth/operations',auth);
  assert.equal(operations.status,200);
  const goals = await operations.json();
  assert.ok(goals.goals.some(goal => goal.metric === 'outlet_expansion' && goal.target_value === 3));
  await page.reload();
  await page.getByText('Target omzet dari simulasi',{exact:true}).waitFor();
  assert.equal(await panel.count(),0);
  report.simulator.handoff = { signup: true, consent: true, revenuePersisted:true, outletPersisted:true };
  await ctx.close();

  const noWebGl = await open({viewport:{width:390,height:844}});
  await noWebGl.page.addInitScript(() => Object.defineProperty(window,'WebGL2RenderingContext',{value:undefined}));
  await noWebGl.page.goto(target.base.origin);
  await noWebGl.page.getByRole('button',{name:'Kurangi Animasi',exact:true}).waitFor();
  assert.equal(await noWebGl.page.locator('[data-cinematic]').getAttribute('data-view'),'static');
  assert.equal(await noWebGl.page.locator('.chapter-beginning img').evaluate(img=>img.naturalWidth>0),true);
  report.fallback.noWebGl=true;
  await noWebGl.ctx.close();
  assert.deepEqual(problems,[]);
  if(evidence)await writeFile(join(evidence,'browser-results.json'), JSON.stringify(report,null,2)+'\n');
  console.log('One live scene across ten chapters, expansion and reversal, keyboard navigation, three fallbacks, simulator and confirmed signup handoff passed.');
} finally {
  await browser.close();
}
