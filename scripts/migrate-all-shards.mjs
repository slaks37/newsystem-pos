#!/usr/bin/env node
/**
 * Apply D1 SQL migrations across every shard database listed in wrangler config.
 *
 * Usage:
 *   node scripts/migrate-all-shards.mjs --local [--persist-to <dir>] [--config <path>]
 *   node scripts/migrate-all-shards.mjs --remote [--config <path>]
 */
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const args = process.argv.slice(2);

let mode = null;
let configPath = join(root, 'infrastructure/cloudflare/wrangler.jsonc');
let persistTo = null;

for (let i = 0; i < args.length; i += 1) {
  const arg = args[i];
  if (arg === '--local' || arg === '--remote') {
    mode = arg;
  } else if (arg === '--config' && args[i + 1]) {
    configPath = resolve(root, args[++i]);
  } else if (arg === '--persist-to' && args[i + 1]) {
    persistTo = resolve(root, args[++i]);
  } else {
    throw new Error(`Unknown argument: ${arg}`);
  }
}

if (!mode) {
  throw new Error('Specify either --local or --remote');
}

const config = JSON.parse(readFileSync(configPath, 'utf8'));
const dbs = config.d1_databases || [];
if (!dbs.length) {
  throw new Error(`No d1_databases found in ${configPath}`);
}

const wranglerBin = join(root, 'node_modules/.bin/wrangler');

for (const db of dbs) {
  const cmdArgs = ['d1', 'migrations', 'apply', db.binding, mode, '--config', configPath];
  if (persistTo && mode === '--local') {
    cmdArgs.push('--persist-to', persistTo);
  }
  console.log(`\n==> Applying migrations to ${db.binding} (${db.database_name}) [${mode}]`);
  execFileSync(wranglerBin, cmdArgs, {
    cwd: root,
    stdio: 'inherit',
    env: { ...process.env, CI: 'true' },
  });
}

console.log(`\nDone: migrated ${dbs.length} D1 shard(s).`);
