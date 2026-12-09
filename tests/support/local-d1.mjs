import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';

export function localD1(sql) {
  const state = process.env.KARSA_LOCAL_D1;
  if (!state) throw new Error('KARSA_LOCAL_D1 must point to disposable local test storage');
  const base = new URL(process.env.KARSA_BASE_URL ?? 'http://127.0.0.1:8797');
  assert.ok(['127.0.0.1', 'localhost', '[::1]'].includes(base.hostname), 'D1 fixture runner only accepts loopback');
  return execFileSync('./node_modules/.bin/wrangler', [
    'd1', 'execute', 'karsa-os-db', '--local', '--config', 'infrastructure/cloudflare/wrangler.jsonc',
    '--persist-to', state, '--command', sql, '--json',
  ], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], env: { ...process.env, CI: 'true' } });
}

export const sqlString = (value) => "'" + value.replaceAll("'", "''") + "'";
