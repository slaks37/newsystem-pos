# KarsaOS — Phase 1 Test Evidence

Recorded: **2026-12-09** · Environment: Local macOS ARM64 (`rustc 1.98.1`, `wasm-bindgen 0.2.130`, `worker-build 0.9.0`, `wrangler 4.171.1`, `workerd 1.20261203.1`, Google Chrome headless via `playwright-core`).

> **Honesty Classification**: All executed end-to-end checks below ran against real compiled Rust WASM (`karsa-cloud-api` + `karsa-web`), real `workerd`, local D1 SQLite, local SQLite Durable Objects WebSockets, and real Chrome IndexedDB + Service Worker — therefore they achieve **LOCAL PASS**. Hosted Cloudflare edge deployment is currently **BLOCKED** pending user Cloudflare CLI re-authentication (`wrangler login` / API token) and live D1 database provisioning; **HOSTED PASS is NOT claimed**.

## 1. Automated Verification Summary

| Feature | Test Suite | Environment | Result | Evidence |
|---|---|---|---|---|
| Fixed-point IDR money, BPS tax rounding, milli-unit quantities, RBAC, UUIDv7, WIB formatting | `cargo test -p karsa-shared-types` | Native Rust | **LOCAL PASS** | 4/4 passed (`0.00s`) |
| Deterministic POS pricing, HPP/COGS snapshot, RBAC discount/price override rejection | `cargo test -p karsa-domain` | Native Rust | **LOCAL PASS** | 2/2 passed (`0.00s`) |
| Double-entry balanced journal invariants & refund reversal zero-net proof | `cargo test -p karsa-finance` | Native Rust | **LOCAL PASS** | 3/3 passed (`0.00s`) |
| Append-only inventory sign invariants, offline negative-stock policy, reconciliation check | `cargo test -p karsa-inventory` | Native Rust | **LOCAL PASS** | 3/3 passed (`0.00s`) |
| Outbox state machine, sequence gap detector, deduplication, retry backoff | `cargo test -p karsa-sync-engine` | Native Rust | **LOCAL PASS** | 3/3 passed (`0.00s`) |
| PBKDF2-HMAC-SHA256, constant-time HMAC-SHA256 session tokens, expiry/tamper, tenant guards | `cargo test -p karsa-security` | Native Rust | **LOCAL PASS** | 3/3 passed (`0.28s`) |
| D1 schema migration (`0001_initial_schema.sql`) | `wrangler d1 migrations apply --local` | Local D1 SQLite | **LOCAL PASS** | 39/39 SQL statements applied cleanly |
| Wrangler packaging & binding verification | `wrangler deploy --dry-run` | Local Wrangler 4.171.1 | **LOCAL PASS** | 7 static assets read; Worker upload `1033.72 KiB` (`325.90 KiB` gzip); 5 bindings verified |
| Multi-device API, D1 atomic batch, DO WebSocket Hibernation, idempotency, RBAC, refunds, reconciliation, cross-tenant isolation | `node tests/integration/phase1_multidevice.mjs` | Local `workerd` + D1 + SQLite DO | **LOCAL PASS** | **12/12 passed**: online sale + DO WS broadcast `11ms`, duplicate replay `deduplicated=true` (`11ms`), offline sale + cursor pull (`30ms`), refund reversal (`17ms`), trial balance `Debit=Credit=Rp306.840` + `0` stock discrepancies (`19ms`), cross-tenant WS hijack `403` + forged token `401` (`29ms`) |
| Full Dual-Device Chrome E2E (Leptos WASM + IndexedDB + offline SW reload + auto-sync + live UI update) | `node tests/e2e/phase1_browser_e2e.mjs` | Real Headless Google Chrome (2 isolated contexts) + local `workerd` | **LOCAL PASS** | **7/7 passed**: Device A online sale -> Device B live UI `Stok: 8`; Device A offline sale -> browser reload while offline -> persisted `1 menunggu sync` & `Stok: 7` in IndexedDB -> reconnect auto-sync -> Device B live UI `Stok: 7`; Owner Report UI verified `Rp75.000` revenue, `Rp30.000` COGS, `Rp45.000` gross profit, `SEIMBANG`, `TERREKONSILIASI`, 0 console errors |
| Live Cloudflare Edge Deployment & Hosted Quota Test | `wrangler deploy` (remote) | Cloudflare Edge | **BLOCKED** | Local Wrangler OAuth token expired (`2026-09-29`); requires explicit user auth & D1 database creation |
