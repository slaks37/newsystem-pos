import {chromium} from 'playwright-core';
import assert from 'node:assert/strict';
const browser = await chromium.launch({executablePath:process.env.CHROME_PATH || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
try {
  const page = await browser.newPage();
  await page.route('http://localhost/**',route=>{
    const path = new URL(route.request().url()).pathname;
    if(path==='/')return route.fulfill({contentType:'text/html',body:'<html></html>'});
    return route.fulfill({path:'apps/web/dist'+path});
  });
  await page.goto('http://localhost/');
  await page.addScriptTag({path:'apps/web/static/site/drive-import.js'});
  await page.addScriptTag({path:'apps/web/static/site/ocr.js'});
  const text = await page.evaluate(async()=>{
    const canvas=document.createElement('canvas');
    canvas.width=1000; canvas.height=240;
    const ctx=canvas.getContext('2d');
    ctx.fillStyle='white';ctx.fillRect(0,0,1000,240);
    ctx.fillStyle='black';ctx.font='bold 70px Arial';ctx.fillText('KUNCI PAGAR',60,130);
    const blob=await new Promise(resolve=>canvas.toBlob(resolve));
    window.fetch=async url=>url.endsWith('alt=media') ? new Response(blob) : Response.json({});
    function builder(){
      let cb;
      return new Proxy({}, {get:(_,name)=>function(value){
        if(name==='setCallback')cb=value;
        if(name==='setVisible')cb({action:'picked',docs:[{id:'test',name:'BGN-007.png',mimeType:'image/png'}]});
        return this;
      }});
    }
    window.gapi={load:(_,opts)=>opts.callback()};
    window.google={accounts:{oauth2:{initTokenClient:opts=>({requestAccessToken:()=>opts.callback({access_token:'test'})})}},
      picker:{DocsView:builder,PickerBuilder:builder,ViewId:{},DocsViewMode:{},Feature:{},Action:{PICKED:'picked'}}};
    await window.preparePosDrive('test');
    const [load]=await window.pickPosDrivePhotos(60);
    const file=await load();
    if(file.name!=='BGN-007.png')throw new Error('Wrong file');
    return window.readPosProductLabel(file);
  });
  assert.match(text,/KUNCI PAGAR/);
  console.log(text.trim());
  const labels = await page.evaluate(async()=>{
    const results=[];
    for (const dark of [false,true]) {
      const canvas=document.createElement('canvas');
      canvas.width=900; canvas.height=900;
      const ctx=canvas.getContext('2d');
      ctx.fillStyle='white'; ctx.fillRect(0,0,900,900);
      ctx.fillStyle=dark?'#112756':'#c19973'; ctx.fillRect(100,130,520,370);
      ctx.fillStyle=dark?'white':'black';ctx.font='bold 44px Arial';
      ctx.fillText('KOPI',130,220); ctx.fillText('SUSU',130,274);
      ctx.fillStyle='black';ctx.font='bold 23px Arial';
      ctx.fillText('Keterangan tambahan',130,560);
      const blob=await new Promise(resolve=>canvas.toBlob(resolve));
      results.push(await window.readPosProductLabel(new File([blob],'test.png',{type:'image/png'})));
    }
    return results;
  });
  console.log(labels);
  for (const label of labels) assert.match(label,/KOPI SUSU/i);
} finally {await browser.close();}
