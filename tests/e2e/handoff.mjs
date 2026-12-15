import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { chromium } from 'playwright-core';
import { apiFixture, registerMerchantFixture } from '../support/merchant-fixtures.mjs';
import { testTarget } from '../support/test-target.mjs';

const target = await testTarget('http://127.0.0.1:8797');
const api = apiFixture(target.request);
const owner = await registerMerchantFixture(api, 'Pembayaran gabungan Chrome QA');
const product = await api('/api/v1/catalog/products', owner.token, {
  idempotency_key: randomUUID(), sku: 'MIXED-CHROME', name: 'Barang Checkout', unit: 'pcs', category: 'Persediaan',
  cost_idr: 4000, price_idr: 15000, opening_stock_milli: 2000, min_stock_milli: 0,
});
assert.equal(product.status, 201);
const ops=body=>api('/api/v1/operations',owner.token,body);
const deposit=randomUUID();
assert.equal((await ops({action:'deposit',id:deposit,label:'QA',target:15000})).status,200);
assert.equal((await ops({action:'pay',id:randomUUID(),deposit,verified:true,amount:15000,ref:randomUUID()})).status,200);
const browser=await chromium.launch({channel:'chrome'});
try{
 const phone=async width=>{
   const page=await browser.newPage({viewport:{width,height:800},isMobile:true,hasTouch:true});
   page.setDefaultTimeout(8000);
   await page.goto(target.base.origin+'/app');
   await page.getByTestId('auth-tab-login').click();
   await page.getByTestId('input-email').fill(owner.email);
   await page.getByTestId('input-password').fill(owner.password);
   await page.getByTestId('input-device-name').fill('HP '+width);
   await page.getByTestId('btn-auth-submit').click();
   await page.locator('.phone-dock').getByText('Kasir').click();
   await page.locator('.orders summary').click();
   return page;
 };
 const from=await phone(360);
 await from.getByTestId('product-card-MIXED-CHROME').click();
 await from.locator('.orders input').fill('Tas A');
 await from.getByText('Simpan keranjang',{exact:true}).click();
 await from.getByText('Titip lintas HP',{exact:true}).click();
 await from.getByText('Ambil titipan',{exact:true}).waitFor();
 assert.equal(await from.locator('.ticket').count(),0);
 const to=await phone(390);
 await to.getByText('Ambil titipan',{exact:true}).click();
 await to.getByText('Simpan di HP ini',{exact:true}).click();
 await to.getByText('Pindah ke kasir',{exact:true}).click();
 await to.getByTestId('pos-bank-enabled').check();
 await to.getByTestId('manual-method').selectOption('deposit');
 await to.getByLabel('Kode pelunasan DP').fill('NS:'+deposit);
 await to.getByTestId('pos-bank-confirmed').check();
 await to.getByTestId('btn-checkout-cash').click();
 await to.getByTestId('receipt-number').filter({hasText:/NSP-/}).waitFor();
 await to.getByText('Pelunasan DP',{exact:true}).filter({visible:true}).first().waitFor();
 await to.getByText('Thermal Android',{exact:true}).waitFor();
 assert.equal((await ops()).data.deposits.length,0);
 await from.locator('.outlet-board').getByRole('button',{name:'Muat ulang'}).click();
 await from.getByText('Ambil titipan',{exact:true}).waitFor({state:'hidden'});
 console.log('PASS transfer 360 to 390, one confirmed prepaid receipt');
}finally{await browser.close()}
