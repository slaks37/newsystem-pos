import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {runInNewContext} from 'node:vm';
let handler;
const ctx={
 structuredClone,ImageData:class{},HTMLElement:class{},customElements:{define(){}},navigator:{userAgent:'Android'},
 location:{},confirm:()=>true,btoa,
 document:{
  getElementById:id=>id==='newsystem-pos-printable-receipt'?{innerText:'Toko QA\nNSP-000001\n'+('A'.repeat(43))+'\n2 × Rp5.000\nTOTAL Rp10.000\n\x1b\x1d'}:null,
  addEventListener:(type,callback)=>{if(type==='click')handler=callback;}
 }
};
runInNewContext(readFileSync('node_modules/@point-of-sale/receipt-printer-encoder/dist/receipt-printer-encoder.umd.js','utf8'),ctx);
runInNewContext(readFileSync('apps/web/static/site/operations.js','utf8'),ctx);
const click=()=>handler({target:{closest:key=>key==='[data-thermal]'}});
click();
const match=ctx.location.href.match(/^intent:base64,([^#]+)#Intent;scheme=rawbt;package=ru\.a402d\.rawbtprinter;end;$/);
assert.ok(match);
const bytes=atob(match[1]);
assert.ok(bytes.startsWith('\x1b@'));
const printable=bytes.replace(/^\x1b@\x1c\.\x1bM\x00\x1bt\x00/,'').replace(/\n\r/g,'\n');
assert.match(printable,/2 x Rp5.000\nTOTAL Rp10.000/);
assert.ok(printable.split('\n').every(l=>/^[ -~]{0,32}$/.test(l)));
ctx.location.href='';ctx.confirm=()=>false;click();
assert.equal(ctx.location.href,'');
console.log('PASS simulated RawBT handoff, 32 columns, filtered controls, print cancellation');
