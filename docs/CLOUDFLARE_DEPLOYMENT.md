# KarsaOS — Cloudflare Deployment & Operations Guide

Untuk revisi P0, gunakan [persiapan operator dan migrasi keamanan](SECURITY_REMEDIATION.md). Uji `npm run test:p0` dengan D1 lokal terisolasi sebelum mencoba lingkungan hosted. [Bukti pengujian](TEST_EVIDENCE.md) memisahkan keduanya.


## 1. Architecture Components
- **Worker + Static Assets + Durable Object**: Single Rust Worker (`apps/cloud-api`, built via `worker-build 0.9.0`) configured by `infrastructure/cloudflare/wrangler.jsonc`.
  - Serves Leptos WASM SPA + PWA assets via `assets.directory = "../../apps/web/dist"` (free unlimited static requests).
  - Routes `/api/*` to Rust `workers-rs` handler (`run_worker_first: ["/api/*"]`).
  - Binds Cloudflare D1 (`DB`) and SQLite-backed Durable Object (`OUTLET_COORDINATOR`, `new_sqlite_classes`).
  - Enables `observability.enabled = true` and `observability.traces.enabled = true` with structured JSON logs.

## 2. Local Development & Emulated Edge Execution
```bash
npm install
npm run build
npm run db:migrate:local
npm run dev
```
This runs the real compiled Rust WASM Worker + real `workerd` runtime + local SQLite-emulated D1 + local SQLite Durable Objects with WebSocket Hibernation on `http://127.0.0.1:8787`.

## 3. Production Deployment Steps (Cloudflare Free -> Paid Path)
1. Authenticate Cloudflare CLI (`npx wrangler login` or set `CLOUDFLARE_API_TOKEN` + `CLOUDFLARE_ACCOUNT_ID`).
2. Create D1 database: `npx wrangler d1 create karsa-os-db` and set returned `database_id` in `infrastructure/cloudflare/wrangler.jsonc`.
3. Provision secret (never commit to Git): `npx wrangler secret put AUTH_TOKEN_SECRET --config infrastructure/cloudflare/wrangler.jsonc`.
4. Apply D1 migrations remotely: `npx wrangler d1 migrations apply karsa-os-db --remote --config infrastructure/cloudflare/wrangler.jsonc`.
5. Build & deploy: `npm run build && npx wrangler deploy --config infrastructure/cloudflare/wrangler.jsonc`.
6. Upgrade path: Moving from Cloudflare Free to Workers Paid (\$5/mo) requires **zero code changes** — only upgrading the Cloudflare account plan when D1 daily writes approach 75% of the 100k Free limit.
