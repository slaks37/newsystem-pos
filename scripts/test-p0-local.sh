#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"
PORT="${NEWSYSTEM_POS_TEST_PORT:-8799}"
TEST_DIR="$(mktemp -d "${TMPDIR:-/tmp}/newsystem-pos-p0.XXXXXXXX")"
WORKER_PID=""
cleanup() {
  if [[ -n "$WORKER_PID" ]]; then
    kill "$WORKER_PID" >/dev/null 2>&1 || true
    wait "$WORKER_PID" >/dev/null 2>&1 || true
  fi
  rm -rf -- "$TEST_DIR"
}
trap cleanup EXIT
umask 077

export NEWSYSTEM_POS_LOCAL_D1="$TEST_DIR/state"
export NEWSYSTEM_POS_BASE_URL="http://127.0.0.1:$PORT"
export NEWSYSTEM_POS_TEST_WEBHOOK_PORT="$((PORT+1))"
NEWSYSTEM_POS_TEST_BOOTSTRAP_SECRET="$(openssl rand -hex 32)"
export NEWSYSTEM_POS_TEST_BOOTSTRAP_SECRET
{
  printf 'PLATFORM_BOOTSTRAP_SECRET=%s\n' "$NEWSYSTEM_POS_TEST_BOOTSTRAP_SECRET"
  printf 'PLATFORM_MFA_SECRET='
  openssl rand -hex 32
  printf 'PARTNERSHIP_INTAKE_ENABLED=true\n'
  printf 'WEBHOOK_ENCRYPTION_SECRET='
  openssl rand -hex 32
  printf 'WEBHOOK_ALLOWED_ORIGINS=http://127.0.0.1:%s\n' "$NEWSYSTEM_POS_TEST_WEBHOOK_PORT"
} > "$TEST_DIR/worker.env"

if curl -fsS --connect-timeout 1 "$NEWSYSTEM_POS_BASE_URL/api/v1/health" >/dev/null 2>&1; then
  echo "Port $PORT already serves a Worker. Use a different NEWSYSTEM_POS_TEST_PORT." >&2
  exit 1
fi

CI=true ./node_modules/.bin/wrangler d1 migrations apply DB --local \
  --config infrastructure/cloudflare/wrangler.jsonc --persist-to "$NEWSYSTEM_POS_LOCAL_D1"
if [[ "${1:-}" == "--admin" ]]; then
  export NEWSYSTEM_POS_TEST_SHARDS=1 NEWSYSTEM_POS_TEST_SHARD_MAX_TENANTS=2
fi
node scripts/local-worker-config.mjs
if [[ "${1:-}" == "--admin" ]]; then
  CI=true ./node_modules/.bin/wrangler d1 migrations apply DB_SHARD_1 --local \
    --config infrastructure/cloudflare/wrangler.local.json --persist-to "$NEWSYSTEM_POS_LOCAL_D1"
fi
CI=true ./node_modules/.bin/wrangler dev --local --test-scheduled --config infrastructure/cloudflare/wrangler.local.json \
  --port "$PORT" --var APP_ENV:development --persist-to "$NEWSYSTEM_POS_LOCAL_D1" \
  --env-file "$TEST_DIR/worker.env" > "$TEST_DIR/wrangler.log" 2>&1 &
WORKER_PID=$!
for _ in {1..40}; do
  if curl -fsS --connect-timeout 1 "$NEWSYSTEM_POS_BASE_URL/api/v1/health" >/dev/null 2>&1; then break; fi
  if ! kill -0 "$WORKER_PID" 2>/dev/null; then tail -20 "$TEST_DIR/wrangler.log"; exit 1; fi
  sleep 0.5
done
curl -fsS "$NEWSYSTEM_POS_BASE_URL/api/v1/health" >/dev/null

if [[ "${1:-}" == "--admin" ]]; then
  node scripts/run-check.mjs admin-portal node tests/e2e/admin_portal.mjs
  exit 0
fi

node scripts/run-check.mjs cinematic-journey node tests/e2e/cinematic_journey.mjs
node scripts/run-check.mjs growth-public-browser node tests/e2e/growth_public.mjs
node scripts/run-check.mjs growth-progression node tests/integration/growth_progression.mjs
node scripts/run-check.mjs growth-business node tests/integration/growth_business.mjs
node scripts/run-check.mjs growth-operations node tests/integration/growth_operations.mjs
node scripts/run-check.mjs migration-upgrade node tests/integration/migration_upgrade.mjs
node scripts/run-check.mjs retail-operations node tests/integration/retail_operations.mjs
node scripts/run-check.mjs retail-operations-browser node tests/e2e/retail_operations.mjs
node scripts/run-check.mjs multi-device npm run test:integration
node scripts/run-check.mjs platform-security npm run test:extended
NEWSYSTEM_POS_TEST_SW_UPGRADE=1 node scripts/run-check.mjs offline-browser npm run test:e2e
node scripts/run-check.mjs pos-concurrency node tests/integration/pos_concurrency.mjs
node scripts/run-check.mjs cashier-contention node tests/integration/cashier_contention.mjs
node scripts/run-check.mjs sdk-contract npm run test:contract
node scripts/run-check.mjs python-sdk-api bash scripts/run-python-sdk.sh sdk/python/tests/api_contract_test.py
node scripts/run-check.mjs cashier-shifts node tests/integration/cashier_shifts.mjs
node scripts/run-check.mjs cashier-shifts-browser node tests/e2e/cashier_shifts.mjs
node scripts/run-check.mjs stocktake node tests/integration/stocktake.mjs
node scripts/run-check.mjs stocktake-browser node tests/e2e/stocktake.mjs
node scripts/run-check.mjs suppliers node tests/integration/suppliers.mjs
node scripts/run-check.mjs suppliers-browser node tests/e2e/suppliers.mjs
node scripts/run-check.mjs purchases node tests/integration/purchases.mjs
node scripts/run-check.mjs purchases-browser node tests/e2e/purchases.mjs
node scripts/run-check.mjs expenses node tests/integration/operating_expenses.mjs
node scripts/run-check.mjs expenses-browser node tests/e2e/operating_expenses.mjs
node scripts/run-check.mjs supplier-payments node tests/integration/supplier_payments.mjs
node scripts/run-check.mjs supplier-payments-browser node tests/e2e/supplier_payments.mjs
node scripts/run-check.mjs held-carts node tests/integration/held_carts.mjs
node scripts/run-check.mjs held-carts-browser node tests/e2e/held_carts.mjs
node scripts/run-check.mjs split-payments node tests/integration/split_payments.mjs
node scripts/run-check.mjs split-payments-browser node tests/e2e/split_payments.mjs
node scripts/run-check.mjs webhooks node tests/integration/webhooks.mjs

# Stop the runtime before copying its disposable SQLite state.
kill "$WORKER_PID"
wait "$WORKER_PID" 2>/dev/null || true
WORKER_PID=""
cp -R "$NEWSYSTEM_POS_LOCAL_D1" "$TEST_DIR/restored"
export NEWSYSTEM_POS_LOCAL_D1="$TEST_DIR/restored"
node --input-type=module - "$TEST_DIR/no-broadcast.json" <<'NODE'
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';

const directory = 'infrastructure/cloudflare';
const config = JSON.parse(readFileSync(resolve(directory, 'wrangler.local.json'), 'utf8'));
config.main = resolve(directory, config.main);
config.assets.directory = resolve(directory, config.assets.directory);
for (const database of config.d1_databases) {
  database.migrations_dir = resolve(directory, database.migrations_dir);
}
delete config.routes;
delete config.durable_objects;
delete config.migrations;
delete config.$schema;
writeFileSync(process.argv[2], JSON.stringify(config));
NODE
CI=true ./node_modules/.bin/wrangler dev --local --config "$TEST_DIR/no-broadcast.json" \
  --port "$PORT" --var APP_ENV:development --persist-to "$NEWSYSTEM_POS_LOCAL_D1" \
  --env-file "$TEST_DIR/worker.env" > "$TEST_DIR/restore.log" 2>&1 &
WORKER_PID=$!
for _ in {1..40}; do
  if curl -fsS --connect-timeout 1 "$NEWSYSTEM_POS_BASE_URL/api/v1/health" >/dev/null 2>&1; then break; fi
  if ! kill -0 "$WORKER_PID" 2>/dev/null; then tail -20 "$TEST_DIR/restore.log"; exit 1; fi
  sleep 0.5
done
curl -fsS "$NEWSYSTEM_POS_BASE_URL/api/v1/health" >/dev/null
node scripts/run-check.mjs d1-restore-and-outbox node tests/integration/broadcast_recovery.mjs
