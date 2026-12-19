// Local QA must never open a remote AI session.
import { readFileSync, writeFileSync } from 'node:fs';

const dir = new URL('../infrastructure/cloudflare/', import.meta.url);
const config = JSON.parse(readFileSync(new URL('wrangler.jsonc', dir), 'utf8'));
delete config.ai;
// Preserve the loopback origin in local canonical URLs and OAuth issuers.
delete config.routes;
config.vars = { ...(config.vars || {}) };

const primaryDb = config.d1_databases[0];
if (process.env.NEWSYSTEM_POS_TEST_SHARDS === '1') {
  config.d1_databases = [
    primaryDb,
    {
      binding: 'DB_SHARD_1',
      database_name: 'newsystem-pos-shard-1-local',
      database_id: '00000000-0000-0000-0000-000000000001',
      migrations_dir: primaryDb.migrations_dir,
    },
  ];
  config.vars.SHARD_BINDINGS = 'DB,DB_SHARD_1';
  config.vars.SHARD_MAX_TENANTS = process.env.NEWSYSTEM_POS_TEST_SHARD_MAX_TENANTS || '2';
} else {
  // Single-DB default for standard local tests that only migrate DB.
  config.d1_databases = [primaryDb];
  config.vars.SHARD_BINDINGS = 'DB';
}

if (process.env.NEWSYSTEM_POS_TEST_STRICT_AUTH_LIMIT !== '1' && Array.isArray(config.ratelimits)) {
  config.ratelimits = config.ratelimits.map((rate) =>
    rate.name.startsWith('MERCHANT_')
      ? { ...rate, simple: { limit: 200, period: 60 } }
      : rate,
  );
}

writeFileSync(new URL('wrangler.local.json', dir), JSON.stringify(config, null, 2));
