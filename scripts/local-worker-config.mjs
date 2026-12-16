// Local QA must never open a remote AI session.
import {readFileSync,writeFileSync} from 'node:fs';
const dir=new URL('../infrastructure/cloudflare/',import.meta.url);
const config=JSON.parse(readFileSync(new URL('wrangler.jsonc',dir),'utf8'));
delete config.ai;
if (process.env.KARSA_TEST_STRICT_AUTH_LIMIT !== '1' && Array.isArray(config.ratelimits)) {
  config.ratelimits = config.ratelimits.map((rate) =>
    rate.name.startsWith('MERCHANT_')
      ? { ...rate, simple: { limit: 200, period: 60 } }
      : rate,
  );
}
writeFileSync(new URL('wrangler.local.json',dir),JSON.stringify(config,null,2));
