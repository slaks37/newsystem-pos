import assert from 'node:assert/strict';
const origin = process.argv[2] || 'http://127.0.0.1:8808';
const get = async path => {
  const res = await fetch(new URL(path,origin),{redirect:'manual',signal:AbortSignal.timeout(20000)});
  assert.equal(res.status,200,path);
  assert.doesNotMatch(res.headers.get('x-robots-tag') || '',/noindex/i,path);
  const text=await res.text();
  assert.ok(!text.includes('https://origin-pos.newsystem.space'),path);
  return text;
};
assert.ok((await get('/robots.txt')).includes('Sitemap: '+origin+'/sitemap.xml'));
assert.ok((await get('/rss.xml')).includes(origin+'/blog'));
assert.ok((await get('/llms.txt')).includes(origin+'/features/bundling'));
const map=await get('/sitemap.xml');
const urls=Array.from(map.matchAll(/<loc>([^<]+)<\/loc>/g),m=>m[1]);
assert.equal(new Set(urls).size,urls.length);
assert.ok(urls.includes(origin+'/features/bundling'));
const course='/learn/operasional-pos-dasar';
assert.ok(urls.includes(origin+course));
const lessons=urls.filter(u=>u.startsWith(origin+course+'/'));
assert.ok(lessons.length>=20);
const errors=[];
const links=new Map();
const queue=urls.slice();
await Promise.all(Array.from({length:4},async()=>{
  while(queue.length){
    const url=queue.shift();
    try {
      assert.equal(new URL(url).origin,origin);
      const path=new URL(url).pathname;
      assert.doesNotMatch(path,/^\/(app|admin|api|studio)(\/|$)/);
      const html=await get(path);
      links.set(url,Array.from(html.matchAll(/<a [^>]*href="([^"#]+)"/g),m=>new URL(m[1],url).href).filter(h=>urls.includes(h)));
      assert.ok(html.includes('rel="canonical" href="'+url+'"'),'canonical');
      assert.ok(html.includes('property="og:url" content="'+url+'"'),'og:url');
      assert.match(html,/<title>[^<]+<\/title>/);
      assert.match(html,/<meta name="description" content="[^"]+"/);
      assert.doesNotMatch(html,/<meta name="robots"[^>]+noindex/i);
      assert.equal((html.match(/<h1[ >]/g)||[]).length,1,'h1');
      const data=Array.from(html.matchAll(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/g),m=>JSON.parse(m[1]));
      assert.ok(data.some(v=>v.url===url),'schema');
      if(path===course) for(const l of lessons) assert.ok(html.includes('href="'+new URL(l).pathname+'"'));
    } catch(e) {errors.push([url,e.message.slice(0,90)]);}
  }
}));
const reached=new Set([origin+'/']);
for(const url of reached) for(const dest of links.get(url) || []) reached.add(dest);
for(const url of urls) if(!reached.has(url)) errors.push([url,'no HTML link path from home']);
console.log({pages:urls.length,lessons:lessons.length,errors});
assert.equal(errors.length,0);
