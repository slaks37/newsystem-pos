import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const targets = JSON.parse(readFileSync(new URL('../../infrastructure/cloudflare/qa-targets.json', import.meta.url)));
const loopback = ['127.0.0.1', 'localhost', '[::1]'];

export async function testTarget(defaultUrl) {
  const base = new URL(process.env.NEWSYSTEM_POS_BASE_URL ?? defaultUrl);
  assert.equal(base.href, base.origin + '/', 'Use an origin without credentials, path, query, or fragment');
  const local = base.protocol === 'http:' && loopback.includes(base.hostname);
  const environment = process.env.NEWSYSTEM_POS_QA_ENV;
  const token = process.env.NEWSYSTEM_POS_QA_ACCESS_SECRET;
  if (!local) {
    assert.ok(['staging', 'sandbox'].includes(environment), 'Hosted test writes require an isolated QA target');
    assert.equal(base.origin, 'https://' + targets[environment].host);
    assert.ok(/^[0-9a-f]{64}$/.test(token ?? ''), 'QA access credentials required');
    assert.match(process.env.NEWSYSTEM_POS_QA_REVISION ?? '', /^[0-9a-f]{40}$/, 'Specify the validated candidate SHA');
  }

  const headers = local ? {} : { 'X-NewSystem-QA-Token': token };
  const request = (input, init = {}) => {
    const url = new URL(input, base);
    assert.equal(url.origin, base.origin, 'Fixture requests must stay on the selected origin');
    const requestHeaders = new Headers(init.headers);
    for (const [name, value] of Object.entries(headers)) requestHeaders.set(name, value);
    return fetch(url, { ...init, headers: requestHeaders,
      redirect: local || init.redirect === 'error' ? init.redirect : 'manual',
      signal: init.signal ?? AbortSignal.timeout(30_000) });
  };

  if (!local) {
    const response = await request('/api/v1/health');
    assert.equal(response.status, 200, 'Expected the healthy authenticated QA Worker');
    const health = await response.json();
    assert.equal(health.environment, environment);
    assert.equal(health.git_commit, process.env.NEWSYSTEM_POS_QA_REVISION);
    assert.equal(health.d1_connected, true);
  }
  return {
    base, request, hosted: !local, headers,
    async grantBrowserAccess(context) {
      if (!local) await context.addCookies([
        { name: '__Host-pos-qa', value: token, url: base.origin + '/', httpOnly: true, secure: true, sameSite: 'Strict' },
      ]);
    },
  };
}
