import { copyFile, mkdir, readFile, readdir, writeFile } from 'node:fs/promises';
import { gzipSync } from 'node:zlib';
import { join, resolve } from 'node:path';
import { chromium } from 'playwright-core';
import { testTarget } from '../tests/support/test-target.mjs';

const target=await testTarget('http://127.0.0.1:8821');
const output=resolve(process.env.NEWSYSTEM_POS_CINEMATIC_EVIDENCE || '.wrangler/cinematic-evidence');
await mkdir(output,{recursive:true});
const browser=await chromium.launch({
  executablePath: process.env.CHROME_PATH || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  args: ['--enable-unsafe-swiftshader','--use-angle=swiftshader'],
});
try{
  if (!process.env.NEWSYSTEM_POS_SKIP_VIDEO) {
    for (const [name, viewport] of [['desktop',{width:1440,height:900}],['mobile',{width:390,height:844}]]) {
      const context=await browser.newContext({viewport, recordVideo:{
        dir:join(output,'raw-video'), size: name === 'desktop' ? {width:1152,height:720} : viewport,
      }});
      await target.grantBrowserAccess(context);
      const page=await context.newPage();
      await page.goto(target.base.origin);
      await page.waitForFunction(()=>document.querySelector('[data-cinematic]').dataset.view==='live',null,{timeout:25000});
      await page.waitForTimeout(850);
      const amount=await page.locator('.journey-shell').evaluate(shell=>shell.offsetHeight-innerHeight*.65);
      const steps=name==='desktop'?24:27;
      await page.mouse.move(viewport.width*.65,viewport.height*.70);
      for(let step=0;step<steps;step++){
        await page.mouse.wheel(0,Math.ceil(amount/steps));
        await page.waitForTimeout(230);
      }
      await page.waitForTimeout(700);
      for(let step=0;step<4;step++){
        await page.mouse.wheel(0,-Math.ceil(amount/steps));
        await page.waitForTimeout(230);
      }
      await page.waitForTimeout(400);
      const recorded=page.video();
      await context.close();
      await copyFile(await recorded.path(),join(output,'scroll-'+name+'.webm'));
    }
  }

  const runs=[];
  for(let repetition=0;repetition<3;repetition++){
    const context=await browser.newContext({
      viewport:{width:390,height:844},deviceScaleFactor:2,isMobile:true,hasTouch:true,
      reducedMotion:'no-preference',
    });
    await target.grantBrowserAccess(context);
    await context.addInitScript(()=>{
      window.journeyVitals={lcp:null,cls:0,events:[],longTasks:[]};
      new PerformanceObserver(list=>{
        const last=list.getEntries().at(-1);
        if(last)window.journeyVitals.lcp=last.startTime;
      }).observe({type:'largest-contentful-paint',buffered:true});
      new PerformanceObserver(list=>{
        for(const item of list.getEntries())if(!item.hadRecentInput)window.journeyVitals.cls+=item.value;
      }).observe({type:'layout-shift',buffered:true});
      new PerformanceObserver(list=>{
        for(const event of list.getEntries()){
          if(event.interactionId)window.journeyVitals.events.push({kind:event.name,duration:event.duration});
        }
      }).observe({type:'event',buffered:true,durationThreshold:16});
      new PerformanceObserver(list=>{
        for(const task of list.getEntries())window.journeyVitals.longTasks.push(Math.round(task.duration));
      }).observe({type:'longtask',buffered:true});
    });
    const page=await context.newPage();
    const session=await context.newCDPSession(page);
    await session.send('Network.enable');
    await session.send('Network.setCacheDisabled',{cacheDisabled:true});
    await session.send('Network.emulateNetworkConditions',{
      offline:false,latency:110,downloadThroughput:1600000/8,uploadThroughput:750000/8,
      connectionType:'cellular4g',
    });
    await session.send('Emulation.setCPUThrottlingRate',{rate:4});
    await page.goto(target.base.origin,{waitUntil:'load'});
    await page.waitForFunction(()=>{
      const root=document.querySelector('[data-cinematic]');
      return root.dataset.view==='live'||root.dataset.staticReason==='performance';
    },null,{timeout:18000}).catch(()=>{});
    const mode=await page.locator('[data-cinematic]').evaluate(root=>root.dataset.view);
    await page.waitForTimeout(800);
    const initial=await page.evaluate(()=>performance.getEntriesByType('resource')
      .filter(entry=>entry.name.includes('/site/journey/'))
      .map(({name,transferSize,encodedBodySize})=>({name:new URL(name).pathname,transferSize,encodedBodySize})));
    for (const chapter of ['starter','builder','expander','future']) {
      const anchor=page.locator('[data-chapter-link="'+chapter+'"]');
      await anchor.focus();
      await page.keyboard.press('Enter');
      await page.waitForTimeout(280);
    }
    await page.getByRole('button',{name:'Kurangi Animasi',exact:true}).click();
    await page.waitForTimeout(350);
    const vitals=await page.evaluate(()=>window.journeyVitals);
    runs.push({...vitals,mode,resources:initial});
    await context.close();
  }
  const resourceBase=resolve('apps/web/dist/site/journey');
  const fileNames=(await readdir(resourceBase,{recursive:true})).filter(name=>name.endsWith('.js'));
  const bytes={};
  for(const name of fileNames){
    const buffer=await readFile(join(resourceBase,name));
    bytes[name]={raw:buffer.byteLength,gzip:gzipSync(buffer).byteLength};
  }
  await writeFile(join(output,'performance.json'),JSON.stringify({
    test:'Chrome CDP, viewport 390×844 DPR 2, cold cache, network 1.6 Mbps down / 0.75 Mbps up, 110 ms RTT and 4× CPU',
    note:'Event Timing durations are a lab interaction measurement. They are not field INP. CLS sums non-recent-input shifts in this short lab session.',
    runs, javascript:bytes,
  },null,2)+'\n');
  console.log('Browser recordings and three mobile performance runs saved to '+output);
}finally{
  await browser.close();
}
