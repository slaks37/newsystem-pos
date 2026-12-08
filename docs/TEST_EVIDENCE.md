# KarsaOS — Phase 1 Test Evidence

Recorded: **2026-12-09** · Environments:
- **Local**: macOS ARM64 (`rustc 1.98.1`, `wasm-bindgen 0.2.130`, `worker-build 0.9.0`, `wrangler 4.171.1`, `workerd 1.20261203.1`, Google Chrome headless via `playwright-core`).
- **Hosted Cloudflare Free (`$0/month`)**: Account `3944342a0882bdb5e02808d587dafa56` · Worker `karsa-os-api` (`https://karsa-os-api.newsystem-sumberjago.workers.dev`, Version `329ada19-2fbd-48a3-82c9-b374152c02f2`, `APP_ENV="production"`, `AUTH_TOKEN_SECRET` secret bound) · Remote D1 APAC `karsa-os-db` (`91708990-3dec-43bd-85f4-b841c7d27211`) · SQLite Durable Object `OutletCoordinator`.

> **Honesty Classification**: All Phase 1 multi-device API, D1 atomic batch, SQLite Durable Objects WebSocket Hibernation, idempotency, RBAC, double-entry reconciliation, cross-tenant isolation, and dual-device Google Chrome E2E offline-reload suites have now executed and passed against the **live hosted Cloudflare Free edge deployment** (`https://karsa-os-api.newsystem-sumberjago.workers.dev`), earning **HOSTED PASS**.

## 1. Automated Verification Summary

| Feature | Test Suite | Environment | Result | Evidence |
|---|---|---|---|---|
| Fixed-point IDR money, BPS tax rounding, milli-unit quantities, RBAC, UUIDv7, WIB formatting | `cargo test -p karsa-shared-types` | Native Rust | **LOCAL PASS** | 4/4 passed (`0.00s`) |
| Deterministic POS pricing, HPP/COGS snapshot, RBAC discount/price override rejection | `cargo test -p karsa-domain` | Native Rust | **LOCAL PASS** | 2/2 passed (`0.00s`) |
| Double-entry balanced journal invariants & refund reversal zero-net proof | `cargo test -p karsa-finance` | Native Rust | **LOCAL PASS** | 3/3 passed (`0.00s`) |
| Append-only inventory sign invariants, offline negative-stock policy, reconciliation check | `cargo test -p karsa-inventory` | Native Rust | **LOCAL PASS** | 3/3 passed (`0.00s`) |
| Outbox state machine, sequence gap detector, deduplication, retry backoff | `cargo test -p karsa-sync-engine` | Native Rust | **LOCAL PASS** | 3/3 passed (`0.00s`) |
| PBKDF2-HMAC-SHA256, constant-time HMAC-SHA256 session tokens, expiry/tamper, tenant guards | `cargo test -p karsa-security` | Native Rust | **LOCAL PASS** | 3/3 passed (`0.28s`) |
| D1 schema migrations (`0001` + `0002`) | `wrangler d1 migrations apply karsa-os-db --remote` | **Cloudflare Free D1 (APAC)** | **HOSTED PASS** | `0001` (39 cmds in `2.96ms`) + `0002` (31 cmds in `4.40ms`); 39 tables created |
| Live Worker + Static Assets + Secret deployment | `wrangler deploy` + `wrangler secret put AUTH_TOKEN_SECRET` | **Cloudflare Free Edge** | **HOSTED PASS** | 6 static assets uploaded (`2.87s`); Worker `1,576.07 KiB` (`488.19 KiB` gzip); Worker startup **`8 ms`**; `AUTH_TOKEN_SECRET` uploaded; `/api/v1/health` HTTP `200` (`d1_connected: true`) |
| Multi-device API, D1 atomic batch, DO WebSocket Hibernation, idempotency, RBAC, refunds, reconciliation, cross-tenant isolation | `KARSA_BASE_URL=https://karsa-os-api.newsystem-sumberjago.workers.dev node tests/integration/phase1_multidevice.mjs` | **Cloudflare Free Edge + D1 APAC + SQLite DO** | **HOSTED PASS** | **12/12 passed**: DO WS Hibernation peers=2 + `ping/pong` (`1349ms`), online cash sale + live Device B WS update (`145ms`), duplicate replay `deduplicated=true` (`150ms`), offline sale + cursor pull (`231ms`), refund reversal (`290ms`), trial balance `Debit=Credit=Rp306.840` + `0` stock discrepancies (`110ms`), cross-tenant WS hijack `403` + forged token `401` (`649ms`) |
| Full Dual-Device Chrome E2E (Leptos WASM + IndexedDB + HTTPS SW offline reload + auto-sync + live UI update) | `KARSA_BASE_URL=https://karsa-os-api.newsystem-sumberjago.workers.dev node tests/e2e/phase1_browser_e2e.mjs` | **Real Headless Chrome (2 contexts) -> Cloudflare Free Edge** | **HOSTED PASS** | **7/7 passed**: Device A online sale -> Device B live UI `Stok: 8` via real DO WSS; Device A offline sale -> browser reload while offline -> persisted in IndexedDB via HTTPS Service Worker -> reconnect auto-sync -> Device B live UI `Stok: 7`; Owner Report verified `Rp75.000` revenue, `Rp30.000` COGS, `Rp45.000` gross profit, `SEIMBANG`, `TERREKONSILIASI`, `0` page errors |
| Post-Test Production DB Hygiene | `wrangler d1 execute karsa-os-db --remote` | **Cloudflare Free D1 (APAC)** | **HOSTED PASS** | All synthetic `.test` fixtures purged in FK-safe order (`38` statements in `2.21ms`); `d1_migrations` preserved (`No migrations to apply!`); `/sitemap.xml` clean (`23` canonical URLs) |
