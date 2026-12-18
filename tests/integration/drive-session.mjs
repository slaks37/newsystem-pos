import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const source = readFileSync(new URL('../../apps/web/static/site/drive-import.js', import.meta.url), 'utf8');
const storage = new Map();
const calls = [];
let now = 0;
function builder() {
  let callback;
  return new Proxy({}, {get: (_, name) => function (arg) {
    if (name === 'setCallback') callback = arg;
    if (name === 'setVisible') callback({action:'cancel'});
    return this;
  }});
}
function reload() {
  const window = {
    gapi: {load: (_, opts) => opts.callback()},
    google: {
      accounts: {oauth2: {initTokenClient: opts => ({
        requestAccessToken({prompt}) {
          calls.push([opts.login_hint, prompt]);
          opts.callback({access_token:'test-only', expires_in:3600});
        },
      })}},
      picker: {DocsView:builder, PickerBuilder:builder, ViewId:{}, DocsViewMode:{},
        Feature:{}, Action:{CANCEL:'cancel'}},
    },
  };
  vm.runInNewContext(source, {
    window, location:{origin:'https://example.test'}, Date:{now:()=>now},
    localStorage:{getItem:k=>storage.get(k),setItem:(k,v)=>storage.set(k,v),removeItem:k=>storage.delete(k)},
    fetch:async url=>({ok:true,json:async()=>url.startsWith('/')?{}:{user:{emailAddress:'test@example.test'}}}),
  });
  return window;
}
let page = reload();
await page.preparePosDrive('owner');
await page.pickPosDrivePhotos(60);
await page.pickPosDrivePhotos(60);
assert.equal(calls.length,1);
assert.deepEqual([...storage.values()],['test@example.test']);
now += 3600000;
await page.pickPosDrivePhotos(60);
assert.equal(calls.at(-1)[0],'test@example.test');
page = reload();
await page.preparePosDrive('owner');
await page.pickPosDrivePhotos(60);
assert.equal(calls.at(-1)[0],'test@example.test');
await page.resetPosDrive(true);
await page.pickPosDrivePhotos(60);
assert.deepEqual(calls.at(-1),[undefined,'select_account']);
await page.preparePosDrive('staff');
await page.pickPosDrivePhotos(60);
assert.deepEqual(calls.at(-1),[undefined,'']);
await reload().resetPosDrive('owner');
assert.deepEqual([...storage.keys()],['pos.drive.account.staff']);
console.log('Drive session simulation passed');
