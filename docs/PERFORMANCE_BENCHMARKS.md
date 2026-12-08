# KarsaOS — Bundle & Hosted Edge Latency Benchmarks (`v0.2.0`)

Measured on **2026-12-09** against both local `workerd` (`127.0.0.1:8797`) and live **Cloudflare Free Edge (`https://karsa-os-api.newsystem-sumberjago.workers.dev`)** with Remote D1 APAC (`karsa-os-db`) and SQLite Durable Objects. *(Low-end Android physical device benchmarks remain pending real device testing.)*

## 1. WebAssembly & Asset Bundle Sizes (`v0.2.0`, Release Profile `opt-level = "z"`, LTO)

| Artifact | Uncompressed Size | Compressed Size | Notes |
|---|---:|---:|---|
| `apps/web/dist/pkg/karsa_web_bg.wasm` | `1.03 MiB` (`1,084,101 B`) | ~`320 KiB` (Brotli/gzip) | Reduced from ~8.3 MiB by stripping WASM `name` debug custom section; served via Workers Static Assets (`enc=br`) |
| `apps/web/dist/pkg/karsa_web.js` | `53.0 KiB` (`54,262 B`) | ~`14 KiB` | `wasm-bindgen 0.2.130` ES module loader |
| `apps/web/dist/styles.css` | `29.8 KiB` (`30,478 B`) | ~`6 KiB` | Tailwind CSS v4 minified |
| `apps/cloud-api/build/index_bg.wasm` | `1.49 MiB` (`1,563,512 B`) | ~`478 KiB` gzip | Unified Rust Worker: POS, Finance, Inventory, SSR SEO, CMS, Academy, MCP, Platform Admin, Market Intelligence |
| `apps/cloud-api/build/index.js` | `29.3 KiB` (`30,027 B`) | ~`9 KiB` | `worker-build 0.9.0` + esbuild shim |
| **Total Worker Upload (`wrangler deploy`)** | **`1,576.07 KiB`** | **`488.19 KiB` gzip** | **Worker Startup Time: `8 ms`** (well inside Cloudflare Free 3 MiB compressed & 10 ms CPU budget) |

## 2. Hosted Cloudflare Free Edge Latencies (`https://karsa-os-api.newsystem-sumberjago.workers.dev`, APAC)

### HTTP & Edge Static Asset Probes (3 consecutive runs, Brotli `enc=br`)

| Endpoint | HTTP | Run 1 (Cold TLS) | Warm Runs (2 & 3) | Target | Status |
|---|---:|---:|---:|---:|---|
| `/` (Pure Rust SSR Homepage, 15.0 KB HTML) | `200` | `380 ms` | **`88–89 ms`** | < 300 ms | **HOSTED PASS** |
| `/api/v1/health` (Worker + live D1 APAC `SELECT 1`) | `200` | `73 ms` | **`48–66 ms`** | < 200 ms | **HOSTED PASS** |
| `/tools/kalkulator-hpp` (SSR HPP Calculator) | `200` | `55 ms` | **`51–69 ms`** | < 300 ms | **HOSTED PASS** |
| `/sitemap.xml` (Dynamic D1-backed Sitemap) | `200` | `70 ms` | **`62–70 ms`** | < 300 ms | **HOSTED PASS** |
| `/app` (Leptos PWA HTML shell) | `200` | `54 ms` | **`51–74 ms`** | < 200 ms | **HOSTED PASS** |
| `/pkg/karsa_web_bg.wasm` (1.08 MB WASM via Workers Static Assets + Brotli) | `200` | `174 ms` | **`109–128 ms`** | < 500 ms | **HOSTED PASS** |

### End-to-End Transactional & Sync Operations (Hosted Cloudflare Free Edge vs Local)

| Operation | Local `workerd` | Hosted Cloudflare Free (APAC) | Target (Hosted) | Status |
|---|---:|---:|---:|---|
| Online cash sale (atomic D1 batch + DO WS fan-out to Device B) | `11 ms` | **`145 ms`** | < 2,000 ms | **HOSTED PASS** |
| Idempotent replay check (`deduplicated=true`) | `11 ms` | **`150 ms`** | < 500 ms | **HOSTED PASS** |
| Offline sync push + Device B cursor pull | `30 ms` | **`231 ms`** | < 1,000 ms | **HOSTED PASS** |
| Authorized refund reversal + compensating double-entry journal | `17 ms` | **`290 ms`** | < 1,000 ms | **HOSTED PASS** |
| Live financial summary + trial balance + inventory reconciliation SQL | `19 ms` | **`110 ms`** | < 500 ms | **HOSTED PASS** |
| Remote MCP OAuth 2.1 PKCE + Role×Scope + Draft PO + Revocation | ~`90 ms` | **`996 ms`** (multi-call flow) | < 3,000 ms | **HOSTED PASS** |
| Platform Admin GMV≠Revenue + Support Grant + PII Masking + Audit | ~`70 ms` | **`585 ms`** (multi-call flow) | < 2,000 ms | **HOSTED PASS** |
