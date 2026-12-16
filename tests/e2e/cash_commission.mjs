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
const staff=(await ops()).data.staff[0];
assert.equal((await ops({action:'rate',id:staff.id,bps:1000})).status,200);
const emp=await api('/api/v1/auth/devices/pair',owner.token,{name:'Sari',email:randomUUID()+'@newsystem-pos.test',role:'cashier',password:'QA-'+randomUUID()+'!a',device_name:'HP2'});
assert.equal(emp.status,201);
assert.equal((await api('/api/v1/cashier/shifts',owner.token,{idempotency_key:randomUUID(),opening_cash_idr:5000})).status,200);
assert.equal((await ops({action:'deposit',id:randomUUID(),label:'C01',target:15000})).status,200);
const browser=await chromium.launch({channel:'chrome'});
try{
 const page=await browser.newPage({viewport:{width:360,height:800},isMobile:true,hasTouch:true});
 page.setDefaultTimeout(8500);
 await page.goto(target.base.origin+'/app');
 await page.getByTestId('auth-tab-login').click();
 await page.getByTestId('input-email').fill(owner.email);
 await page.getByTestId('input-password').fill(owner.password);
 await page.getByTestId('input-device-name').fill('HP');
 await page.getByTestId('btn-auth-submit').click();
 const tools=page.locator('ns-tools');
 await tools.locator('summary').click();
 await tools.getByLabel('Cara bayar').selectOption('CASH');
 await tools.getByLabel('Tunai diterima').fill('15000');
 await tools.getByLabel('Uang sudah').check();
 page.on('dialog',d=>d.accept());
 await tools.getByText('Catat tunai',{exact:true}).click();
 await tools.getByText('Salin kode pelunasan').waitFor();
 const code='NS:'+(await ops()).data.deposits[0].id;
 await page.locator('.phone-dock').getByText('Kasir').click();
 await page.getByTestId('product-card-MIXED-CHROME').click();
 await page.getByTestId('pos-bank-enabled').check();
 await page.getByTestId('manual-method').selectOption('deposit');
 await page.getByLabel('Kode pelunasan DP').fill(code);
 await page.getByTestId('pos-bank-confirmed').check();
 await page.getByTestId('btn-checkout-cash').click();
 await page.getByTestId('receipt-modal').getByText('Pelunasan DP',{exact:true}).waitFor();
 await page.getByTestId('btn-close-receipt').click();
 await page.locator('.phone-dock').getByText('Beranda').click();
 await tools.locator('summary').click();
 await tools.getByLabel('Kode pesanan').waitFor();
 await tools.getByText('Komisi',{exact:true}).click();
 await tools.getByText('Bagi komisi per struk').waitFor();await tools.getByRole('combobox',{name:'Struk'}).selectOption({index:1});
 await tools.getByLabel('Sari (%)').fill('40');
 await tools.getByLabel(staff.name+' (%)').fill('60');
 await tools.getByText('Tetapkan pembagian').click();
 await tools.getByText(/Sari .*Rp600/).waitFor();
 assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth),360);
 console.log('PASS cash payment, deposit receipt and split at 360px');
}finally{await browser.close()}
