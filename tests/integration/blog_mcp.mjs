import assert from 'node:assert/strict';
import {createHash, randomBytes} from 'node:crypto';

// Local Worker on 127.0.0.1:8808 with BLOG_MCP_PAIRING_KEY +
// BLOG_MCP_CLIENT_SECRET configured (same values in this environment).
// Muse section additionally needs BLOG_MCP_MUSE_ENABLED=true on the Worker;
// the full Muse publish flow runs only when PLATFORM_BEARER_TOKEN is set
// (a platform session token from login + MFA, role owner/editor/publisher).
const base = process.env.BLOG_MCP_TEST_BASE || 'http://127.0.0.1:8808';
const endpoint = '/api/blog-mcp';
const callback = 'https://chatgpt.com/connector_platform_oauth_redirect';
const clientId = 'new-system-blog';
const {BLOG_MCP_PAIRING_KEY, BLOG_MCP_CLIENT_SECRET, PLATFORM_BEARER_TOKEN} = process.env;
assert.equal((await (await fetch(base + '/api/v1/health')).json()).environment, 'development');
assert.ok(BLOG_MCP_PAIRING_KEY && BLOG_MCP_CLIENT_SECRET);
const request = (path, init) => fetch(base + path, {redirect: 'manual', ...init});
const form = (data) => ({method: 'POST', body: new URLSearchParams(data)});
const rpc = (method, params, token) => request(endpoint, {
  method: 'POST',
  headers: {'Content-Type': 'application/json', ...(token && {Authorization: 'Bearer ' + token})},
  body: JSON.stringify({jsonrpc: '2.0', id: 1, method, params}),
});
const proof = randomBytes(32).toString('base64url');
const query = new URLSearchParams({
  response_type: 'code', client_id: clientId, redirect_uri: callback, state: 'test',
  code_challenge: createHash('sha256').update(proof).digest('base64url'),
  code_challenge_method: 'S256', scope: 'blog:draft',
});
const authorize = endpoint + '/oauth/authorize?';
const exchange = (data) => request(endpoint + '/oauth/token',
  form({client_id: clientId, client_secret: BLOG_MCP_CLIENT_SECRET, ...data}));
assert.equal((await request('/.well-known/oauth-protected-resource/api/blog-mcp')).status, 200);
const metadata = await (await request('/.well-known/oauth-authorization-server/api/blog-mcp/oauth')).json();
assert.deepEqual(metadata.token_endpoint_auth_methods_supported,
  ['client_secret_basic', 'client_secret_post', 'none']);
assert.deepEqual(metadata.scopes_supported, ['blog:draft', 'blog:publish']);
assert.equal((await rpc('tools/list', {})).status, 401);
// ChatGPT can never request publish scope.
const publishQuery = new URLSearchParams(query);
publishQuery.set('scope', 'blog:draft blog:publish');
assert.equal((await request(authorize + publishQuery)).status, 400);
const chatgptPage = await request(authorize + query);
assert.equal(chatgptPage.status, 200);
assert.match(await chatgptPage.text(), /Izinkan ChatGPT/);
assert.equal((await request(authorize + query, form({key: 'wrong'}))).status, 401);
const consent = await request(authorize + query, form({key: BLOG_MCP_PAIRING_KEY}));
assert.equal(consent.status, 302);
const redirect = new URL(consent.headers.get('Location'));
assert.equal(redirect.searchParams.get('state'), 'test');
assert.equal(redirect.searchParams.get('iss'), base + endpoint + '/oauth');
const code = redirect.searchParams.get('code');
const grant = {grant_type: 'authorization_code', code, code_verifier: proof, redirect_uri: callback};
assert.equal((await exchange({...grant, code_verifier: 'different'})).status, 400);
const tokens = await (await exchange(grant)).json();
assert.ok(tokens.access_token && tokens.refresh_token);
assert.equal(tokens.scope, 'blog:draft');
assert.equal((await exchange(grant)).status, 400);
const refreshed = await (await exchange(
  {grant_type: 'refresh_token', refresh_token: tokens.refresh_token})).json();
assert.ok(refreshed.access_token);
assert.equal((await rpc('tools/list', {}, tokens.access_token)).status, 401);
const list = await (await rpc('tools/list', {}, refreshed.access_token)).json();
assert.deepEqual(list.result.tools.map((t) => t.name),
  ['blog_guide', 'list_posts', 'feature_assets', 'create_draft']);
const call = (name, arguments_, token = refreshed.access_token) =>
  rpc('tools/call', {name, arguments: arguments_}, token).then((r) => r.json());
const guide = (await call('blog_guide', {})).result.structuredContent;
assert.match(JSON.stringify(guide), /voiceover/);
assert.match(JSON.stringify(guide), /foto nota kulakan/i);
assert.match(JSON.stringify(guide), /aset fitur asli/i);
const slug = 'uji-editorial-' + randomBytes(5).toString('hex');
const args = {
  slug, title: 'Mengurangi selisih kas di akhir shift ' + slug,
  category: 'Operasional UMKM', excerpt: 'Panduan singkat untuk kasir.',
  body_markdown: '## Tutup shift dengan hitung fisik\n\nBandingkan saldo laci dan mutasi kas.',
  idempotency_key: 'test-' + slug,
};
const draft = (await call('create_draft', args)).result.structuredContent;
assert.equal(draft.status, 'DRAFT');
assert.equal(draft.version, 1);
assert.ok(draft.id);
// Idempotent replay returns the same draft; a different payload with the
// same key conflicts.
const replay = (await call('create_draft', args)).result.structuredContent;
assert.equal(replay.id, draft.id);
assert.equal((await call('create_draft', {...args, title: 'Judul lain ' + slug})).result.isError, true);
// ChatGPT grant cannot publish.
assert.equal((await call('publish_post', {
  id: draft.id, expected_version: 1, idempotency_key: 'x-' + slug,
  feature_keys: [], qa: {claims_checked: true, tutorial_terms_checked: true, sources_checked: true,
    feature_assets_checked: true, no_fake_ui: true, no_feature_claims: true},
})).result.isError, true);
const posts = (await call('list_posts', {})).result.structuredContent.items;
const listed = posts.find((a) => a.slug === slug);
assert.ok(listed && listed.id === draft.id && listed.version === 1 && 'published_at' in listed);
assert.equal((await request('/blog/' + slug)).status, 404);
const assets = (await call('feature_assets', {})).result.structuredContent;
assert.ok(assets.known_feature_keys.some((k) => k.feature_key === 'receipt_photo_stock'));

// Muse: public PKCE client, platform login + MFA consent (no pairing key).
const museCallback = 'https://agent.meta.ai/api/hatch/oauth/callback';
const museClientId = 'new-system-blog-muse';
const museProof = randomBytes(32).toString('base64url');
const museParams = {
  response_type: 'code', client_id: museClientId, redirect_uri: museCallback,
  state: 'muse-test',
  code_challenge: createHash('sha256').update(museProof).digest('base64url'),
  code_challenge_method: 'S256', scope: 'blog:draft blog:publish',
  resource: base + endpoint,
};
const museQuery = new URLSearchParams(museParams);
const badRedirect = new URLSearchParams(museQuery);
badRedirect.set('redirect_uri', 'https://agent.meta.ai/api/hatch/oauth/callback/');
assert.equal((await request(authorize + badRedirect)).status, 400);
const musePage = await request(authorize + museQuery);
if (musePage.status === 404) {
  console.log('SKIP Muse flow: BLOG_MCP_MUSE_ENABLED is not true on the test Worker');
} else {
  assert.equal(musePage.status, 200);
  const page = await musePage.text();
  assert.match(page, /kode autentikator/i);
  assert.doesNotMatch(page, /Kunci penghubung/);
  // Pairing-key POST no longer works for Muse; approve needs platform auth.
  assert.equal((await request(authorize + museQuery, form({key: BLOG_MCP_PAIRING_KEY}))).status, 400);
  assert.equal((await request(endpoint + '/oauth/approve', {
    method: 'POST', headers: {'Content-Type': 'application/json'},
    body: JSON.stringify(museParams),
  })).status, 401);
  if (!PLATFORM_BEARER_TOKEN) {
    console.log('SKIP Muse publish flow: set PLATFORM_BEARER_TOKEN (platform login + MFA) to run it');
  } else {
    const approved = await request(endpoint + '/oauth/approve', {
      method: 'POST',
      headers: {'Content-Type': 'application/json',
        Authorization: 'Bearer ' + PLATFORM_BEARER_TOKEN},
      body: JSON.stringify(museParams),
    });
    assert.equal(approved.status, 200);
    const {redirect_url} = await approved.json();
    const museCode = new URL(redirect_url).searchParams.get('code');
    const museExchange = (data) => request(endpoint + '/oauth/token',
      form({client_id: museClientId, ...data}));
    const museGrant = {
      grant_type: 'authorization_code', code: museCode, code_verifier: museProof,
      redirect_uri: museCallback, resource: base + endpoint,
    };
    // Public client: any client secret is rejected; ChatGPT cannot redeem.
    assert.equal((await museExchange({...museGrant, client_secret: 'x'})).status, 401);
    assert.equal((await exchange(museGrant)).status, 400);
    const museTokens = await (await museExchange(museGrant)).json();
    assert.ok(museTokens.access_token);
    assert.equal(museTokens.scope, 'blog:draft blog:publish');
    const museList = await (await rpc('tools/list', {}, museTokens.access_token)).json();
    assert.deepEqual(museList.result.tools.map((t) => t.name),
      ['blog_guide', 'list_posts', 'feature_assets', 'create_draft',
       'publish_post', 'unpublish_post', 'attach_video']);
    const museCall = (name, a) => call(name, a, museTokens.access_token);
    const museSlug = 'uji-muse-' + randomBytes(5).toString('hex');
    const museDraft = (await museCall('create_draft', {
      slug: museSlug, title: 'Artikel uji publish ' + museSlug,
      category: 'Operasional UMKM', excerpt: 'Ringkasan uji.',
      body_markdown: '## Isi uji\n\nKonten tanpa klaim fitur.',
      idempotency_key: 'draft-' + museSlug,
    })).result.structuredContent;
    assert.equal(museDraft.status, 'DRAFT');
    const qa = {claims_checked: true, tutorial_terms_checked: true, sources_checked: true,
      feature_assets_checked: true, no_fake_ui: true, no_feature_claims: true};
    // CAS: wrong expected_version is held.
    assert.equal((await museCall('publish_post', {
      id: museDraft.id, expected_version: 99, idempotency_key: 'pub-bad-' + museSlug,
      feature_keys: [], qa,
    })).result.isError, true);
    // QA gate: declaring a feature without a verified real asset is held
    // (unless the local registry already has one for stock_opname).
    const gate = await museCall('publish_post', {
      id: museDraft.id, expected_version: 1, idempotency_key: 'pub-gate-' + museSlug,
      feature_keys: ['stock_opname'], qa: {...qa, no_feature_claims: false},
    });
    const stockAsset = assets.known_feature_keys
      .find((k) => k.feature_key === 'stock_opname')?.has_verified_asset;
    if (!stockAsset) assert.equal(gate.result.isError, true);
    const publishArgs = {
      id: museDraft.id, expected_version: 1, idempotency_key: 'pub-' + museSlug,
      feature_keys: [], qa, scenario_key: 'uji__tanpa-fitur__blog',
    };
    if (!stockAsset) {
      const published = (await museCall('publish_post', publishArgs)).result.structuredContent;
      assert.equal(published.status, 'PUBLISHED');
      assert.equal((await request('/blog/' + museSlug)).status, 200);
      // Idempotent replay does not double-publish.
      const again = (await museCall('publish_post', publishArgs)).result.structuredContent;
      assert.equal(again.status, 'PUBLISHED');
      const unpublished = (await museCall('unpublish_post', {
        id: museDraft.id, expected_version: 1, idempotency_key: 'unpub-' + museSlug,
      })).result.structuredContent;
      assert.equal(unpublished.status, 'UNPUBLISHED');
      assert.equal((await request('/blog/' + museSlug)).status, 404);
    }
  }
}
console.log('PASS Blog MCP OAuth scopes, draft idempotency, Muse consent gate, publish QA/CAS');
