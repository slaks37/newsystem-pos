import assert from 'node:assert/strict';
import {chromium} from 'playwright-core';
import {randomUUID} from 'node:crypto';
const base='http://127.0.0.1:8806';
assert.equal((await (await fetch(base+'/api/v1/health')).json()).environment,'qa');
const browser=await chromium.launch({channel:'chrome'});
try{
 const p=await browser.newPage({viewport:{width:360,height:800},isMobile:true,hasTouch:true});
 await p.goto(base+'/app');
 for(const [key,value] of Object.entries({'merchant-name':'Simulasi toko','outlet-name':'QA','owner-name':'Uji',email:randomUUID()+'@newsystem-pos.test',password:'Qa-'+randomUUID()+'!a','device-name':'HP QA'}))await p.getByTestId('input-'+key).fill(value);
 await p.getByTestId('btn-auth-submit').click();
 await p.locator('.coach-tile details summary').filter({hasText:'Tanya AI'}).click();
 await p.getByLabel('Pertanyaan untuk AI').fill('Bagaimana mengurangi roti terbuang di toko kecil? Berikan dua langkah ringkas.');
 const response=p.waitForResponse(r=>r.url().endsWith('/api/v1/operations')&&r.request().method()==='POST',{timeout:60000});
 await p.locator('[data-cloud]').click();
 const result=await response;
 const data=await result.json();
 assert.equal(result.request().postDataJSON().summary,'');
 assert.equal(result.status(),200,JSON.stringify(data).slice(0,190));
 assert.match(data.answer,/roti/i);
 await p.locator('.coach-tile output').filter({hasText:/AI Coach online/}).waitFor();
 assert.equal(await p.evaluate(()=>document.documentElement.scrollWidth),360);
 console.log('PASS connected AI, 360px, no summary',data.answer.slice(0,420));
}finally{await browser.close()}
