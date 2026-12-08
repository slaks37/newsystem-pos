# KarsaOS — Phase 1 Bundle & Local Latency Benchmarks

*Note: All latency numbers below were measured against local `workerd` (`127.0.0.1:8797`) on macOS ARM64. Real hosted Cloudflare edge latency and low-end Android device benchmarks will be recorded once hosted deployment is authorized.*

## 1. WebAssembly & Asset Bundle Sizes (Release Profile `opt-level = "z"`, LTO)

| Artifact | Uncompressed Size | Gzip Size | Notes |
|---|---:|---:|---|
| `apps/web/dist/pkg/karsa_web_bg.wasm` | `1.0 MiB` (`1,030,247 B`) | **`308.3 KiB`** | Reduced from 8.3 MiB by stripping WASM `name` debug custom section |
| `apps/web/dist/pkg/karsa_web.js` | `53 KiB` | ~14 KiB | `wasm-bindgen 0.2.130` ES module loader |
| `apps/web/dist/styles.css` | `25 KiB` | ~5.5 KiB | Tailwind CSS v4 minified |
| `apps/cloud-api/build/index_bg.wasm` | `985 KiB` | **`311.2 KiB`** | Full Rust Worker + D1 + SQLite DO + Web Crypto |
| `apps/cloud-api/build/index.js` | `29.3 KiB` | ~9 KiB | `worker-build 0.9.0` + esbuild shim |
| **Total Worker Upload (`wrangler --dry-run`)** | **`1,033.72 KiB`** | **`325.90 KiB`** | Well under Cloudflare Free Worker script limit |

## 2. Observed Local Runtime Latencies (`workerd` + D1 SQLite + SQLite DO)

| Operation | Observed Time | Engineering Target (Hosted) | Status |
|---|---:|---:|---|
| Health check + D1 `SELECT 1` | 89 ms (cold start) | < 200 ms | LOCAL PASS |
| Merchant register (Web Crypto PBKDF2 100k + 18-stmt D1 batch) | 38 ms (2 merchants) | < 500 ms | LOCAL PASS |
| Online cash sale (atomic D1 batch + DO WS fan-out to Device B) | **11 ms** | < 2,000 ms (cloud) | LOCAL PASS |
| Idempotent replay check | **11 ms** | < 200 ms | LOCAL PASS |
| Offline sync push + replay + Device B cursor pull | **30 ms** | < 1,000 ms | LOCAL PASS |
| Authorized refund reversal + compensating journal | **17 ms** | < 500 ms | LOCAL PASS |
| Live financial summary + trial balance + inventory reconciliation SQL | **19 ms** | < 500 ms | LOCAL PASS |
