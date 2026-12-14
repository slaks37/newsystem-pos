import assert from 'node:assert/strict';
import {randomUUID} from 'node:crypto';
import {apiFixture, registerMerchantFixture} from '../support/merchant-fixtures.mjs';
import {testTarget} from '../support/test-target.mjs';
import {PosClient} from '../../sdk/typescript/dist/index.js';

const {base, request} = await testTarget('http://127.0.0.1:8797');
const api = apiFixture(request);
const {token} = await registerMerchantFixture(api, 'Laundry QA');
const client = new PosClient({baseUrl:base.origin,accessToken:token,fetch:request});
const service = {idempotency_key:randomUUID(), sku:'C001', name:'Cuci', is_service:true,
  category:'Reguler',unit:'kg',price_idr:10000,cost_idr:0,opening_stock_milli:0,min_stock_milli:0};
assert.equal((await api('/api/v1/catalog/products', token,{...service,opening_stock_milli:1000})).status,400);
const product=(await client.createProduct(service)).data.product;
assert.equal(product.is_service,true);
assert.equal((await api('/api/v1/inventory/adjust',token,{product_id:product.id,idempotency_key:randomUUID(),delta_milli:1000,reason:'Test'})).status,400);
const sale=(await client.commitCashSale({transaction_id:randomUUID(),idempotency_key:randomUUID(),client_created_at:new Date().toISOString(),
  was_offline:false,items:[{product_id:product.id,quantity_milli:3700}],order_discount_idr:0,tax_bps:0,cash_tendered_idr:40000})).data.transaction;
assert.equal(sale.grand_total_idr,37000);
assert.equal(sale.reconciliation_required,false);
assert.equal((await client.getProductStock(product.id)).data.stock_milli,0);
const refund=(await client.refundSale(sale.id,{idempotency_key:randomUUID(),reason:'Pembatalan jasa'})).data;
assert.deepEqual(refund.restored_stock, []);
assert.equal((await client.getProductStock(product.id)).data.stock_milli,0);
assert.equal((await client.getSalesSummary()).data.trial_balance_balanced,true);
console.log('Service checkout and refund passed without inventory movements');
