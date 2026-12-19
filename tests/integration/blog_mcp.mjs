import assert from 'node:assert/strict';
import {createHash,randomBytes} from 'node:crypto';

const base = 'http://127.0.0.1:8808';
const endpoint = '/api/blog-mcp';
const callback = 'https://chatgpt.com/connector_platform_oauth_redirect';
const clientId = 'new-system-blog';
const {BLOG_MCP_PAIRING_KEY, BLOG_MCP_CLIENT_SECRET, BLOG_MCP_MUSE_PAIRING_KEY} = process.env;
assert.equal((await (await fetch(base + '/api/v1/health')).json()).environment, 'development');
assert.ok(BLOG_MCP_PAIRING_KEY && BLOG_MCP_CLIENT_SECRET && BLOG_MCP_MUSE_PAIRING_KEY);
const request = (path, init) => fetch(base + path, {redirect:'manual', ...init});
const form = (data) => ({method:'POST',body:new URLSearchParams(data)});
const rpc = (method, params, token) => request(endpoint, {
  method:'POST',
  headers:{'Content-Type':'application/json', ...(token && {Authorization:'Bearer ' + token})},
  body: JSON.stringify({jsonrpc:'2.0',id:1,method,params})
});
const proof = randomBytes(32).toString('base64url');
const query = new URLSearchParams({
  response_type:'code', client_id:clientId, redirect_uri:callback, state:'test',
  code_challenge:createHash('sha256').update(proof).digest('base64url'), code_challenge_method:'S256',scope:'blog:draft'
});
const authorize = endpoint + '/oauth/authorize?';
const exchange = (data) => request(endpoint+'/oauth/token',form({client_id:clientId,client_secret:BLOG_MCP_CLIENT_SECRET,...data}));
assert.equal((await request('/.well-known/oauth-protected-resource/api/blog-mcp')).status,200);
const metadata = await (await request('/.well-known/oauth-authorization-server/api/blog-mcp/oauth')).json();
assert.deepEqual(metadata.token_endpoint_auth_methods_supported,['client_secret_basic','client_secret_post','none']);
assert.equal((await rpc('tools/list',{})).status,401);
const chatgptPage = await request(authorize + query);
assert.equal(chatgptPage.status,200);
assert.match(await chatgptPage.text(),/Izinkan ChatGPT/);
assert.equal((await request(authorize+query,form({key:'wrong'}))).status,401);
const consent = await request(authorize + query,form({key:BLOG_MCP_PAIRING_KEY}));
assert.equal(consent.status,302);
const redirect = new URL(consent.headers.get('Location'));
assert.equal(redirect.searchParams.get('state'),'test');
assert.equal(redirect.searchParams.get('iss'),base+endpoint+'/oauth');
const code = redirect.searchParams.get('code');
const grant = {grant_type:'authorization_code',code,code_verifier:proof,redirect_uri:callback};
assert.equal((await exchange({...grant,code_verifier:'different'})).status,400);
const tokens = await (await exchange(grant)).json();
assert.ok(tokens.access_token && tokens.refresh_token);
assert.equal((await exchange(grant)).status,400);
const refreshed = await (await exchange({grant_type:'refresh_token',refresh_token:tokens.refresh_token})).json();
assert.ok(refreshed.access_token);
assert.equal((await rpc('tools/list',{},tokens.access_token)).status,401);
const list = await (await rpc('tools/list',{},refreshed.access_token)).json();
assert.deepEqual(list.result.tools.map(t=>t.name),['blog_guide','list_posts','create_draft']);
const args={slug:'uji-editorial-'+randomBytes(5).toString('hex'),title:'Mengurangi selisih kas di akhir shift',category:'Operasional UMKM',excerpt:'Panduan singkat untuk kasir.',body_markdown:'## Tutup shift dengan hitung fisik\n\nBandingkan saldo laci dan mutasi kas.'};
const call = (name, arguments_) => rpc('tools/call',{name,arguments:arguments_},refreshed.access_token).then(r=>r.json());
assert.equal((await call('create_draft',args)).result.structuredContent.status,'DRAFT');
assert.equal((await call('create_draft',args)).result.isError,true);
assert.equal((await call('publish',args)).result.isError,true);
assert.ok((await call('list_posts',{})).result.structuredContent.items.some(a=>a.slug===args.slug&&a.status==='DRAFT'));
assert.equal((await request('/blog/'+args.slug)).status,404);
// Muse: separate public PKCE client, exact callback allowlist, own pairing
// key, resource binding, and grants that ChatGPT cannot redeem (or vice versa).
const museCallback = 'https://agent.meta.ai/api/hatch/oauth/callback';
const museClientId = 'new-system-blog-muse';
const museProof = randomBytes(32).toString('base64url');
const museQuery = new URLSearchParams({
  response_type:'code', client_id:museClientId, redirect_uri:museCallback, state:'muse-test',
  code_challenge:createHash('sha256').update(museProof).digest('base64url'),
  code_challenge_method:'S256', scope:'blog:draft', resource:base+endpoint
});
const museExchange = (data) => request(endpoint+'/oauth/token',form({client_id:museClientId,...data}));
const badRedirect = new URLSearchParams(museQuery);
badRedirect.set('redirect_uri','https://agent.meta.ai/api/hatch/oauth/callback/');
assert.equal((await request(authorize + badRedirect)).status,400);
const badResource = new URLSearchParams(museQuery);
badResource.set('resource','https://pos.newsystem.space/mcp');
assert.equal((await request(authorize + badResource)).status,400);
const musePage = await request(authorize + museQuery);
assert.equal(musePage.status,200);
assert.match(await musePage.text(),/Izinkan Muse/);
assert.equal((await request(authorize+museQuery,form({key:BLOG_MCP_PAIRING_KEY}))).status,401);
const museConsent = await request(authorize + museQuery,form({key:BLOG_MCP_MUSE_PAIRING_KEY}));
assert.equal(museConsent.status,302);
const museRedirect = new URL(museConsent.headers.get('Location'));
assert.equal(museRedirect.origin + museRedirect.pathname,museCallback);
assert.equal(museRedirect.searchParams.get('state'),'muse-test');
const museCode = museRedirect.searchParams.get('code');
const museGrant = {grant_type:'authorization_code',code:museCode,code_verifier:museProof,redirect_uri:museCallback,resource:base+endpoint};
assert.equal((await museExchange({...museGrant,client_secret:'not-a-public-client'})).status,401);
assert.equal((await exchange(museGrant)).status,400);
assert.equal((await museExchange({...museGrant,resource:'https://pos.newsystem.space/mcp'})).status,400);
const museTokens = await (await museExchange(museGrant)).json();
assert.ok(museTokens.access_token && museTokens.refresh_token);
assert.equal((await exchange({grant_type:'refresh_token',refresh_token:museTokens.refresh_token})).status,400);
const museRefreshed = await (await museExchange({grant_type:'refresh_token',refresh_token:museTokens.refresh_token,resource:base+endpoint})).json();
assert.ok(museRefreshed.access_token);
const museList = await (await rpc('tools/list',{},museRefreshed.access_token)).json();
assert.deepEqual(museList.result.tools.map(t=>t.name),['blog_guide','list_posts','create_draft']);
const museArgs={...args,slug:'uji-muse-'+randomBytes(5).toString('hex')};
const museCall = (name, arguments_) => rpc('tools/call',{name,arguments:arguments_},museRefreshed.access_token).then(r=>r.json());
assert.equal((await museCall('create_draft',museArgs)).result.structuredContent.status,'DRAFT');
assert.equal((await request('/blog/'+museArgs.slug)).status,404);
console.log('PASS OAuth, PKCE, refresh, isolated draft, duplicate slug, public visibility, Muse client binding');
