// The local package name is independent of the live service holding secrets and Durable Objects.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';

const configPath = 'infrastructure/cloudflare/wrangler.jsonc';
const config = JSON.parse(readFileSync(configPath, 'utf8'));
const {account_id} = JSON.parse(readFileSync('infrastructure/cloudflare/qa-targets.json', 'utf8'));
const wrangler = 'node_modules/.bin/wrangler';
const options = process.argv.slice(2);
if (options.some(option => option !== '--dry-run')) throw new Error('Only --dry-run is supported');
const credentials = JSON.parse(execFileSync(wrangler, ['auth','token','--json'], {
  encoding: 'utf8', stdio: ['ignore','pipe','inherit'],
}));
if (!credentials.token) throw new Error('Use Wrangler OAuth or a Cloudflare API token');
const hostname = 'origin-pos.newsystem.space';
if (!config.routes.some(route => route.custom_domain && route.pattern === hostname)) {
  throw new Error('Production route mismatch');
}
const result = await fetch('https://api.cloudflare.com/client/v4/accounts/' + account_id +
  '/workers/domains?hostname=' + hostname, {
  headers: {Authorization: 'Bearer ' + credentials.token}, redirect: 'error', signal: AbortSignal.timeout(15000),
});
if (!result.ok) throw new Error('Cannot verify production domain: HTTP ' + result.status);
const domains = (await result.json()).result.filter(domain => domain.hostname === hostname);
if (domains.length !== 1 || !domains[0].service || domains[0].environment !== 'production') {
  throw new Error('Unverified production service, stopping before upload');
}
execFileSync(wrangler, ['deploy','--config',configPath,'--name',domains[0].service,...options], {
  stdio:'inherit', env:{...process.env,CLOUDFLARE_ACCOUNT_ID:account_id},
});
