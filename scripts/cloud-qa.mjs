import { randomBytes } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, renameSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const sourcePath = join(root, 'infrastructure/cloudflare/wrangler.jsonc');
const source = JSON.parse(readFileSync(sourcePath, 'utf8'));
const targets = JSON.parse(readFileSync(join(dirname(sourcePath), 'qa-targets.json'), 'utf8'));
const [environment, action, ...extra] = process.argv.slice(2);
const actions = ['configure', 'credentials', 'rotate-keys', 'check-db', 'legacy-schema',
  'migrate', 'webhook-fixture', 'dry-run', 'deploy'];
const secrets = ['AUTH_TOKEN_SECRET', 'PLATFORM_MFA_SECRET', 'PLATFORM_BOOTSTRAP_SECRET',
  'WEBHOOK_ENCRYPTION_SECRET', 'QA_ACCESS_SECRET'];

function run() {
  if (!['staging', 'sandbox'].includes(environment) || !actions.includes(action) || extra.length) {
    throw new Error('Usage: node scripts/cloud-qa.mjs <staging|sandbox> <' + actions.join('|') + '>');
  }
  const target = targets[environment];
  const names = [targets.staging, targets.sandbox];
  const productionDb = source.d1_databases[0];
  if (new Set(names.map(entry => entry.database_id)).size !== names.length
      || new Set([...names.map(entry => entry.platform_rate_namespace), source.ratelimits[0].namespace_id]).size !== names.length + 1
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
    ratelimits: source.ratelimits.map((rate, index) => ({
      ...rate,
      namespace_id: String(Number(target.platform_rate_namespace) + index * 100),
      ...(rate.name.startsWith('MERCHANT_') ? { simple: { limit: 120, period: 60 } } : {}),
    })),
    d1_databases: [{
      binding: 'DB',
      database_name: target.database_name,
      database_id: target.database_id,
      migrations_dir: resolve(dirname(sourcePath), productionDb.migrations_dir),
    }],
    durable_objects: source.durable_objects,
    migrations: source.migrations,
    vars: {
      APP_ENV: environment,
      APP_VERSION: source.vars.APP_VERSION,
      QA_HOST: target.host,
      SHARD_BINDINGS: 'DB',
      SHARD_MAX_TENANTS: '50',
    },
  };
  if (environment === 'staging') {
    config.vars.WEBHOOK_ALLOWED_ORIGINS = 'https://' + targets.sandbox.host;
    config.vars.PARTNERSHIP_INTAKE_ENABLED = 'true';
    config.triggers = { crons: ['*/5 * * * *'] };
  }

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
  if (action === 'rotate-keys') {
    validateSecrets(secretsPath);
    const values = JSON.parse(readFileSync(secretsPath, 'utf8'));
    for (const name of ['PLATFORM_MFA_KEYS', 'PLATFORM_AUDIT_KEYS']) {
      const previous = values[name] ? JSON.parse(values[name]) : { keys: {} };
      if (Object.keys(previous.keys).length >= 16) throw new Error('Review archived key IDs before another rotation');
      const active = 'qa-' + randomBytes(6).toString('hex');
      previous.keys[active] = randomBytes(32).toString('base64url');
      values[name] = JSON.stringify({ ...previous, active });
    }
    values.PLATFORM_AUDIT_LEGACY_SECRET ??= values.AUTH_TOKEN_SECRET;
    const temporary = secretsPath + '.new';
    writeFileSync(temporary, JSON.stringify(values, null, 2) + '\n', { mode: 0o600, flag: 'wx' });
    renameSync(temporary, secretsPath);
    console.log(`${environment}: a new active key is ready for the next QA deployment`);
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
  if (action === 'legacy-schema') {
    if (environment !== 'sandbox' || info.num_tables !== 0) {
      throw new Error('Legacy setup requires the empty integration sandbox D1');
    }
    const legacyDir = join(directory, 'legacy-schema');
    mkdirSync(legacyDir, { recursive: true, mode: 0o700 });
    for (const name of ['0001_initial_schema.sql', '0002_ecosystem_platform.sql']) {
      copyFileSync(join(config.d1_databases[0].migrations_dir, name), join(legacyDir, name));
    }
    config.d1_databases[0].migrations_dir = legacyDir;
    writeFileSync(configPath, JSON.stringify(config, null, 2) + '\n', { mode: 0o600 });
    wrangler(['d1', 'migrations', 'apply', target.database_name, '--remote']);
  } else if (action === 'migrate') {
    wrangler(['d1', 'migrations', 'apply', target.database_name, '--remote']);
  } else if (action === 'webhook-fixture') {
    if (environment !== 'sandbox') throw new Error('Webhook receiver is isolated to the sandbox');
    wrangler(['d1', 'execute', target.database_name, '--remote', '--command',
      `CREATE TABLE IF NOT EXISTS qa_webhook_receivers (
         id TEXT PRIMARY KEY NOT NULL, signing_key TEXT NOT NULL, response_code INTEGER NOT NULL,
         attempts INTEGER NOT NULL DEFAULT 0, last_delivery TEXT, last_event TEXT
       )`]);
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
