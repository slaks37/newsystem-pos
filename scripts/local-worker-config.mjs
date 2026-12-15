// Local QA must never open a remote AI session.
import {readFileSync,writeFileSync} from 'node:fs';
const dir=new URL('../infrastructure/cloudflare/',import.meta.url);
const config=JSON.parse(readFileSync(new URL('wrangler.jsonc',dir),'utf8'));
delete config.ai;
writeFileSync(new URL('wrangler.local.json',dir),JSON.stringify(config,null,2));
