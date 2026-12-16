import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { apiFixture, registerMerchantFixture } from '../support/merchant-fixtures.mjs';
import { testTarget } from '../support/test-target.mjs';

const {request} = await testTarget('http://127.0.0.1:8797');
const api = apiFixture(request);
const {token} = await registerMerchantFixture(api, 'Board');
const {token: other} = await registerMerchantFixture(api, 'Other');
const staff = await api('/api/v1/auth/devices/pair', token, {
  name:'Staf', role:'cashier', email:randomUUID()+'@newsystem-pos.test',
  password:'QA-'+randomUUID()+'!a', device_name:'HP kedua'
});
assert.equal(staff.status,201);
const second = staff.data.token;
const path = '/api/v1/order-board';
const id = randomUUID();
const share = {action:'share',id,step:0,note:'A1',items:'1 pcs Buku',last_step:3};
const cmd = (action,step) => ({action,id,step});
assert.equal((await api(path,token,{...share,items:''})).status,400);
const first = await api(path,token,share);
assert.equal(first.status,200,JSON.stringify(first.data));
assert.equal(first.data[0].mine,1);
assert.deepEqual((await api(path,other)).data,[]);
assert.equal((await api(path,other,cmd('advance',0))).status,409);
assert.equal((await api(path,second,cmd('archive',0))).status,409);
const race = await Promise.all([token,second].map(t=>api(path,t,cmd('advance',0))));
assert.deepEqual(race.map(r=>r.status).sort(),[200,409]);
assert.equal((await api(path,token,share)).data[0].step,1);
assert.equal((await api(path,second,cmd('advance',1))).data[0].step,2);
assert.equal((await api(path,second,cmd('advance',2))).data[0].step,3);
assert.equal((await api(path,second,cmd('advance',3))).status,409);
assert.deepEqual((await api(path,second,cmd('archive',3))).data,[]);
assert.equal((await api(path,token,share)).status,409);
console.log('PASS staff, isolation, concurrency, retries and archive');
