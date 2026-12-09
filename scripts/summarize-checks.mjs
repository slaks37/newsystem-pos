import { appendFileSync, existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const [directory] = process.argv.slice(2);
const reports = existsSync(directory) ? readdirSync(directory) : [];
const lines = [
  '### Quality gate results',
  '',
  '| Check | Result | Duration |',
  '| --- | --- | ---: |',
];
for (const file of reports.filter((name) => name.endsWith('.json')).sort()) {
  const report = JSON.parse(readFileSync(join(directory, file), 'utf8'));
  lines.push(`| ${report.name} | ${report.status} | ${(report.duration_ms / 1000).toFixed(1)} s |`);
}
if (lines.length === 4) lines.push('| Runner preparation | No tests executed | — |');
if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, lines.join('\n') + '\n');
else console.log(lines.join('\n'));
