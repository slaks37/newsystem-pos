import assert from 'node:assert/strict';
import {createHash,randomBytes} from 'node:crypto';

const base = 'http://127.0.0.1:8808';
const endpoint = '/api/blog-mcp';
const callback = 'https://chatgpt.com/connector_platform_oauth_redirect';
const clientId = 'new-system-blog';
const {BLOG_MCP_PAIRING_KEY, BLOG_MCP_CLIENT_SECRET} = process.env;
assert.equal((await (await fetch(base + '/api/v1/health')).json()).environment, 'development');
assert.ok(BLOG_MCP_PAIRING_KEY && BLOG_MCP_CLIENT_SECRET);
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
assert.equal((await request('/.well-known/oauth-authorization-server/api/blog-mcp/oauth')).status,200);
const discovered=(await (await rpc('tools/list',{})).json()).result.tools;
assert.deepEqual(discovered.map(t=>t.securitySchemes.map(s=>s.type)),[['oauth2'],['noauth','oauth2'],['oauth2']]);
assert.equal((await rpc('tools/call',{name:'create_draft',arguments:{}})).status,401);
assert.equal((await rpc('tools/list',{},'invalid')).status,401);
assert.equal((await request(authorize + query)).status,200);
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
const args={seo_title:'Tips tutup kasir',seo_description:'Cocokkan uang fisik dengan catatan.',slug:'uji-editorial-'+randomBytes(5).toString('hex'),title:'Mengurangi selisih kas di akhir shift',category:'Operasional UMKM',excerpt:'Panduan singkat untuk kasir.',body_markdown:'## Tutup shift dengan hitung fisik\n\nBandingkan saldo laci dan mutasi kas.'};
const call = (name, arguments_) => rpc('tools/call',{name,arguments:arguments_},refreshed.access_token).then(r=>r.json());
assert.equal((await call('create_draft',args)).result.structuredContent.status,'DRAFT');
assert.equal((await call('create_draft',args)).result.isError,true);
assert.equal((await call('create_draft',{...args,slug:args.slug+'-duplikat'})).result.isError,true);
assert.equal((await call('publish',args)).result.isError,true);
assert.ok((await call('list_posts',{})).result.structuredContent.items.some(a=>a.slug===args.slug&&a.status==='DRAFT'));
assert.equal((await request('/blog/'+args.slug)).status,404);
console.log('PASS OAuth, PKCE, refresh, isolated draft, duplicate slug, public visibility');

const publicItems=(await (await rpc('tools/call',{name:'list_posts',arguments:{status:'DRAFT'}})).json()).result.structuredContent.items;
assert.ok(publicItems.every(a=>a.status==='PUBLISHED' && a.slug!==args.slug));
