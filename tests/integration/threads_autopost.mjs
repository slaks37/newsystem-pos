import assert from 'node:assert/strict';
import {randomBytes} from 'node:crypto';

// Threads queue integration test against a local Worker. It never posts to
// real Threads: dispatch only runs when THREADS_TEST_DISPATCH=1 is set
// explicitly (and even then only against a connected test account).
// Requires ADMIN_API_TOKEN configured on the Worker and in this environment
// for the enqueue section; without it only public/unauthenticated checks run.
const base = process.env.THREADS_TEST_BASE || 'http://127.0.0.1:8808';
const {ADMIN_API_TOKEN} = process.env;
const request = (path, init = {}) => fetch(base + path, {
  redirect: 'manual',
  ...init,
  headers: {...(ADMIN_API_TOKEN && {'X-Admin-Token': ADMIN_API_TOKEN}), ...init.headers},
});
const post = (path, body, headers) => request(path, {
  method: 'POST',
  headers: {'Content-Type': 'application/json', ...headers},
  body: JSON.stringify(body),
});
assert.equal((await (await fetch(base + '/api/v1/health')).json()).environment, 'development');

// Public registry list; operator endpoints reject missing/wrong admin token.
const registry = await (await fetch(base + '/api/v1/feature-assets')).json();
assert.ok(registry.known_feature_keys.some((k) => k.feature_key === 'menu_photo_to_products'));
assert.equal((await fetch(base + '/api/threads/jobs')).status, 401);
assert.equal((await fetch(base + '/api/threads/jobs',
  {headers: {'X-Admin-Token': 'wrong-token-wrong-token-wrong-token'}})).status, 401);
// Signed callbacks reject forged payloads.
assert.equal((await fetch(base + '/api/threads/deauthorize', {
  method: 'POST', body: new URLSearchParams({signed_request: 'forged.payload'}),
})).status, 401);

if (!ADMIN_API_TOKEN) {
  console.log('SKIP Threads enqueue: set ADMIN_API_TOKEN to run queue checks');
  process.exit(0);
}
const qa = {claims_checked: true, tutorial_terms_checked: true, sources_checked: true,
  feature_assets_checked: true, no_fake_ui: true, no_feature_claims: true};
const suffix = randomBytes(5).toString('hex');
const scenario = `uji__tanpa-fitur__text-${suffix}`;
const jobBody = {
  caption: 'Tips etalase rapi untuk warung kecil. ' + suffix,
  format: 'text', scenario_key: scenario,
  slot: 'test-' + suffix, feature_keys: [], qa, media: [],
};
const created = await post('/api/threads/jobs', jobBody);
assert.equal(created.status, 201);
const {job} = await created.json();
assert.equal(job.state, 'queued');
assert.equal(job.format, 'text');
// Idempotent enqueue returns the same job.
const again = await post('/api/threads/jobs', jobBody);
assert.equal(again.status, 200);
assert.equal((await again.json()).job.id, job.id);
// Scenario rotation dedupe: same scenario as the last job is rejected.
const dupe = await post('/api/threads/jobs',
  {...jobBody, slot: 'test2-' + suffix, caption: 'Caption lain ' + suffix});
assert.equal(dupe.status, 409);
// Caption limit.
assert.equal((await post('/api/threads/jobs',
  {...jobBody, caption: 'x'.repeat(501), slot: 'test3-' + suffix})).status, 400);
// Feature gate: claiming a feature without a verified real asset is held
// (unless the local registry already has one for stock_opname).
const stockAsset = registry.known_feature_keys
  .find((k) => k.feature_key === 'stock_opname')?.has_verified_asset;
if (!stockAsset) {
  const held = await post('/api/threads/jobs', {
    caption: 'Siapa di sini yang sudah malas catat stok opname?',
    format: 'text', scenario_key: 'stock_opname__malas__text-' + suffix,
    slot: 'test4-' + suffix, feature_keys: ['stock_opname'],
    qa: {...qa, no_feature_claims: false}, media: [],
  });
  assert.equal(held.status, 409);
}
// Video QA: no voiceover attestation -> rejected before any upload lookup
// of a real video is needed (unknown media id fails first with 404, so use
// a format mismatch + missing voiceover on a text-shaped payload instead).
const badVideo = await post('/api/threads/jobs', {
  caption: 'Video uji ' + suffix, format: 'reels_video',
  scenario_key: 'uji__video__reels-' + suffix, slot: 'test5-' + suffix,
  feature_keys: [], qa, media: [],
});
assert.equal(badVideo.status, 400);
// Status + retry rules.
const status = await (await request('/api/threads/jobs/' + job.id)).json();
assert.equal(status.job.id, job.id);
assert.equal((await post(`/api/threads/jobs/${job.id}/retry`, {})).status, 409);
if (process.env.THREADS_TEST_DISPATCH === '1') {
  const dispatched = await post('/api/threads/dispatch', {});
  assert.equal(dispatched.status, 200);
  console.log('dispatch ran:', JSON.stringify(await dispatched.json()).slice(0, 500));
}
console.log('PASS Threads queue enqueue/idempotency/scenario-dedupe/QA gates');
