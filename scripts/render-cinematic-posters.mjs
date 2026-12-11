import { execFileSync } from 'node:child_process';
import { createServer } from 'node:http';
import { mkdtemp, mkdir, readFile, writeFile, rm, stat } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { chromium } from 'playwright-core';
import { build } from 'esbuild';

const working = await mkdtemp(join(tmpdir(), 'pos-world-posters-'));
const output = resolve('apps/web/static/site/journey');
await mkdir(output, {recursive:true});
const entry = resolve('apps/web/cinematic/world.js');
await build({entryPoints:[entry],outfile:join(working,'world.js'),bundle:true,minify:true,format:'esm'});
const script = String.raw`
import {createWorld} from '/world.js';
const canvas=document.querySelector('canvas'), world=createWorld(canvas);
window.renderPoster=(w,h,p,settings)=>{
  world.setSize(w,h,1);
  world.frame(p,settings);
  return world.info();
};
`;
const html = '<!doctype html><meta charset=utf-8><style>body {margin:0;background:#f1e7d5} canvas {display:block}</style><canvas></canvas><script type=module>' + script + '</script>';
const server=createServer(async (req,res)=>{
  if(req.url==='/world.js'){
    res.setHeader('Content-Type','application/javascript');
    res.end(await readFile(join(working,'world.js')));
  }else{
    res.setHeader('Content-Type','text/html; charset=utf-8');
    res.end(html);
  }
});
await new Promise(done=>server.listen(0,'127.0.0.1',done));
const origin='http://127.0.0.1:'+server.address().port;
let browser;
const stats={};
try{
  browser=await chromium.launch({
    executablePath:process.env.CHROME_PATH||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    args:['--enable-unsafe-swiftshader','--use-angle=swiftshader'],
  });
  const page=await browser.newPage({deviceScaleFactor:1});
  await page.goto(origin);
  await page.waitForFunction(()=>typeof window.renderPoster==='function');
  const keys=['beginning','starter','builder','grower','scaler','expander','academy','investment','purpose','future'];
  const moments=[.14,1.04,2.13,3.02,4.01,5.06,6.05,7.03,8.02,9];
  const formats=[[1080,810,'wide'],[600,630,'portrait']];
  const worlds=['food_beverage','retail','laundry','carwash','salon'];
  async function render(key, w,h,format,p,params={}){
    await page.setViewportSize({width:w,height:h});
    const info=await page.evaluate(args=>window.renderPoster(...args),[w,h,p,params]);
    if(info.triangles<=0) throw Error('No geometry in '+key);
    const png=join(working,'frame.png');
    await page.locator('canvas').screenshot({path:png,timeout:25000});
    const name=key+'-'+format+'.webp';
    const path=join(output,name);
    execFileSync('cwebp',['-quiet','-q',format==='wide'?'83':'81','-m','6',png,'-o',path]);
    stats[name]={bytes:(await stat(path)).size,...info};
    console.log(name,stats[name].bytes,stats[name].triangles);
  }
  for(const [w,h,ratio] of formats){
    for(const [i,scene] of keys.entries()) await render(scene,w,h,ratio,moments[i]);
    for(const sector of worlds) await render(sector,w,h,ratio,0,{scenario:{sector,outlets:1,growthRatio:1,currentRevenue:0}});
  }
  const awards=[
    ['first-sale','FIRST'], ['thirty-days','30 HARI'], ['profit-master','LABA'],
    ['customer-champion','RETENSI'], ['team-builder','TIM'], ['hundred-million','100 JT'],
    ['second-store','CABANG'], ['multi-outlet','4 TOKO'], ['expansion-ready','EKSPANSI'],
    ['investment-ready','SIAP'],
  ];
  for(const [slug,code] of awards) await render('badge-'+slug,360,360,'square',0,{badgePortrait:code});
  const manifest=Object.fromEntries(Object.entries(stats).map(([name,{scene,...values}])=>[name,values]));
  await mkdir('.wrangler/cinematic-evidence',{recursive:true});
  await writeFile('.wrangler/cinematic-evidence/poster-metrics.json',JSON.stringify(manifest,null,2)+'\n');
}finally{
  if(browser)await browser.close();
  await new Promise(done=>server.close(done));
  await rm(working,{recursive:true,force:true});
}
