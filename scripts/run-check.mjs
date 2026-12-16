import { spawnSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { performance } from 'node:perf_hooks';

const [name, command, ...args] = process.argv.slice(2);
if (!/^[a-z][a-z0-9-]*$/.test(name ?? '') || !command) {
  console.error('Usage: node scripts/run-check.mjs <check-name> <command> [args...]');
  process.exit(2);
}

const started = new Date().toISOString();
const timer = performance.now();
const result = spawnSync(command, args, { stdio: 'inherit' });
const exitCode = result.status ?? 1;
if (result.error) console.error(`${name}: ${result.error.message}`);
if (result.signal) console.error(`${name}: terminated by ${result.signal}`);
if (process.env.NEWSYSTEM_POS_TEST_REPORT) {
  const directory = process.env.NEWSYSTEM_POS_TEST_REPORT;
  mkdirSync(directory, { recursive: true });
  writeFileSync(join(directory, `${name}.json`), JSON.stringify({
    name,
    status: exitCode === 0 ? 'passed' : 'failed',
    exit_code: exitCode,
    started_at: started,
    duration_ms: Math.round(performance.now() - timer),
    revision: process.env.GITHUB_SHA ?? null,
  }, null, 2) + '\n');
}
console.log(`${name}: ${exitCode === 0 ? 'PASS' : 'FAIL'} (exit ${exitCode})`);
process.exit(exitCode);
