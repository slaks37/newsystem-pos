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
    return window.readPosImage(file);
  });
  assert.match(text,/KUNCI PAGAR/);
  console.log(text.trim());
} finally {await browser.close();}
