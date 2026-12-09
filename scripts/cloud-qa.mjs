import { randomBytes } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const sourcePath = join(root, 'infrastructure/cloudflare/wrangler.jsonc');
const source = JSON.parse(readFileSync(sourcePath, 'utf8'));
const targets = JSON.parse(readFileSync(join(dirname(sourcePath), 'qa-targets.json'), 'utf8'));
const [environment, action, ...extra] = process.argv.slice(2);
const actions = ['configure', 'credentials', 'check-db', 'migrate', 'dry-run', 'deploy'];
const secrets = ['AUTH_TOKEN_SECRET', 'PLATFORM_MFA_SECRET', 'PLATFORM_BOOTSTRAP_SECRET',
  'WEBHOOK_ENCRYPTION_SECRET', 'QA_ACCESS_SECRET'];

function run() {
  if (!['staging', 'sandbox'].includes(environment) || !actions.includes(action) || extra.length) {
    throw new Error('Usage: node scripts/cloud-qa.mjs <staging|sandbox> <' + actions.join('|') + '>');
  }
  const target = targets[environment];
  const names = Object.values(targets).filter(entry => typeof entry === 'object');
  const productionDb = source.d1_databases[0];
  if (new Set(names.map(entry => entry.database_id)).size !== names.length
      || target.database_id === productionDb.database_id || target.database_name === productionDb.database_name
      || target.worker !== `newsystem-pos-${environment}` || target.worker === source.name
      || target.host !== `${environment}-pos.newsystem.space`
      || !/^[0-9a-f-]{36}$/.test(target.database_id)) {
    throw new Error('QA target validation failed');
  }
  const directory = join(root, '.wrangler/qa', environment);
  const configPath = join(directory, 'wrangler.json');
  const secretsPath = join(directory, 'secrets.json');
  const config = {
    account_id: targets.account_id,
    name: target.worker,
    main: resolve(dirname(sourcePath), source.main),
    compatibility_date: source.compatibility_date,
    workers_dev: false,
    preview_urls: false,
    routes: [{ pattern: target.host, custom_domain: true }],
    observability: { enabled: true },
    assets: {
      directory: resolve(dirname(sourcePath), source.assets.directory),
      binding: 'ASSETS',
      run_worker_first: true,
    },
    version_metadata: source.version_metadata,
    d1_databases: [{
      binding: 'DB',
      database_name: target.database_name,
      database_id: target.database_id,
      migrations_dir: resolve(dirname(sourcePath), productionDb.migrations_dir),
    }],
    durable_objects: source.durable_objects,
    migrations: source.migrations,
    vars: { APP_ENV: environment, APP_VERSION: source.vars.APP_VERSION, QA_HOST: target.host },
  };

  mkdirSync(directory, { recursive: true, mode: 0o700 });
  writeFileSync(configPath, JSON.stringify(config, null, 2) + '\n', { mode: 0o600 });
  if (action === 'configure') {
    console.log(`${environment}: ${target.worker}, ${target.host}, ${target.database_name}`);
    return;
  }
  if (action === 'credentials') {
    if (!existsSync(secretsPath)) {
      const values = Object.fromEntries(secrets.map(name => [name, randomBytes(32).toString('hex')]));
      writeFileSync(secretsPath, JSON.stringify(values, null, 2) + '\n', { mode: 0o600, flag: 'wx' });
    }
    validateSecrets(secretsPath);
    console.log(`${environment}: QA credentials are available in the local private directory`);
    return;
  }

  const wrangler = (args, options = {}) => execFileSync(join(root, 'node_modules/.bin/wrangler'),
    [...args, '--config', configPath],
    { cwd: root, env: { ...process.env, CI: 'true', CLOUDFLARE_ACCOUNT_ID: targets.account_id },
      stdio: 'inherit', ...options });
  if (action === 'dry-run') {
    wrangler(['deploy', '--dry-run', '--outdir', join(directory, 'dry-run')]);
    return;
  }

  const info = JSON.parse(wrangler(['d1', 'info', target.database_name, '--json'], { encoding: 'utf8', stdio: 'pipe' }));
  if (info.uuid !== target.database_id || info.name !== target.database_name) {
    throw new Error('Cloudflare returned an unexpected database identity');
  }
  console.log(`${environment}: verified remote D1 identity (${info.num_tables} tables)`);
  if (action === 'migrate') {
    wrangler(['d1', 'migrations', 'apply', target.database_name, '--remote']);
  }
  if (action === 'deploy') {
    validateSecrets(secretsPath);
    const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8' }).trim();
    const head = git('rev-parse', 'HEAD');
    if (git('status', '--porcelain') || ['worker', 'web'].some(component =>
      readFileSync(join(root, '.wrangler', `build-${component}.commit`), 'utf8').trim() !== head)) {
      throw new Error('Commit the worktree and build both components at the exact revision before deployment');
    }
    wrangler(['deploy', '--tag', head, '--secrets-file', secretsPath]);
  }
}

function validateSecrets(path) {
  if (statSync(path).mode & 0o077) throw new Error('Credentials file must have mode 0600');
  const values = JSON.parse(readFileSync(path, 'utf8'));
  if (secrets.some(name => !/^[0-9a-f]{64}$/.test(values[name] ?? ''))
      || new Set(secrets.map(name => values[name])).size !== secrets.length) {
    throw new Error('QA secrets must be distinct random 32-byte values');
  }
}

try {
  run();
} catch (error) {
  console.error(error.stderr?.toString().trim() || error.message);
  process.exitCode = 1;
}
