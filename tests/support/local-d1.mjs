import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';

export function localD1(sql) {
  const state = process.env.NEWSYSTEM_POS_LOCAL_D1;
  if (!state) throw new Error('NEWSYSTEM_POS_LOCAL_D1 must point to disposable local test storage');
  const base = new URL(process.env.NEWSYSTEM_POS_BASE_URL ?? 'http://127.0.0.1:8797');
  assert.ok(['127.0.0.1', 'localhost', '[::1]'].includes(base.hostname), 'D1 fixture runner only accepts loopback');
  return execFileSync('./node_modules/.bin/wrangler', [
    'd1', 'execute', 'DB', '--local', '--config', 'infrastructure/cloudflare/wrangler.jsonc',
    '--persist-to', state, '--command', sql, '--json',
  ], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], env: { ...process.env, CI: 'true' } });
}

export const sqlString = (value) => "'" + value.replaceAll("'", "''") + "'";

export function fixtureD1(sql) {
  if (!process.env.NEWSYSTEM_POS_QA_ENV) return localD1(sql);
  const environment = process.env.NEWSYSTEM_POS_QA_ENV;
  const origin = new URL(process.env.NEWSYSTEM_POS_BASE_URL).origin;
  assert.ok(['staging', 'sandbox'].includes(environment), 'Remote fixture D1 must be a QA database');
  assert.equal(origin, `https://${environment}-pos.newsystem.space`);
  const targets = JSON.parse(readFileSync(new URL('../../infrastructure/cloudflare/qa-targets.json', import.meta.url)));
  const { database_name, database_id, worker } = targets[environment];
  const config = `.wrangler/qa/${environment}/wrangler.json`;
  const selected = JSON.parse(readFileSync(config, 'utf8'));
  assert.equal(selected.name, worker);
  assert.equal(selected.account_id, targets.account_id);
  assert.deepEqual(selected.d1_databases.map(binding => [binding.database_name, binding.database_id]),
    [[database_name, database_id]]);
  execFileSync(process.execPath, ['scripts/cloud-qa.mjs', environment, 'check-db'], { stdio: 'pipe' });
  return execFileSync('./node_modules/.bin/wrangler', [
    'd1', 'execute', database_name, '--remote', '--config', config, '--command', sql, '--json',
  ], { encoding: 'utf8', stdio: 'pipe', env: { ...process.env, CI: 'true', CLOUDFLARE_ACCOUNT_ID: targets.account_id } });
}
