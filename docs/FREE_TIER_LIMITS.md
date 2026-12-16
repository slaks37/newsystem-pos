# New System POS — Cloudflare Free Tier Limits & Capacity Model

Batasi pilot sesuai kuota Cloudflare Free. Gunakan model perencanaan awal ini bersama data penggunaan nyata untuk menentukan kapasitas. Ukuran bundle dan hasil skenario lokal tercatat dalam bukti P0. [Bukti P0](TEST_EVIDENCE.md) · [Batas Workers](https://developers.cloudflare.com/workers/platform/limits/) · [Batas D1](https://developers.cloudflare.com/d1/platform/limits/)


Verified against official Cloudflare Workers / D1 / Durable Objects / R2 documentation (checked 2026-12-09). Quotas are stored in a configurable model (`infrastructure/cloudflare/capacity-model.json`), never hardcoded in business logic.

## 1. Verified Cloudflare Free Plan Allowances

| Service | Free Plan Allowance | Hard Stop / Behavior | Architecture Implication |
|---|---|---|---|
| **Workers Static Assets** | Unlimited free requests | Free when served directly | Hosts Leptos WASM, Tailwind CSS, PWA icons & SW at $0 |
| **Workers Requests** | 100,000 req / day (resets 00:00 UTC) | Fails with error once exceeded | Reserve Worker calls strictly for `/api/v1/*`; batch non-urgent telemetry |
| **Workers CPU Time** | 10 ms CPU / invocation (128 MB RAM) | Aborted if exceeded | Use native Web Crypto PBKDF2 (<2 ms) instead of pure-WASM Argon2 |
| **Durable Objects (SQLite)** | 100,000 req / day; 13,000 GB-s / day; 5 GB total storage; 100 classes | Hard stop on Free | Mandatory `new_sqlite_classes`; use WebSocket Hibernation + auto-pong; 20:1 incoming WS message billing ratio |
| **Cloudflare D1** | 5M rows read / day; 100,000 rows written / day; 5 GB total (500 MB/DB); 10 DBs; 50 queries/invocation; 7-day Time Travel | Hard stop until 00:00 UTC | Track daily writes from sales, stock and background jobs together |
| **Cloudflare R2** | 10 GB storage/mo; 1M Class A ops/mo; 10M Class B ops/mo; $0 egress | Pay-as-you-go beyond free | Activation is deferred |
| **Cron Triggers** | Up to 5 Cron Triggers / account | Counts toward Worker reqs | Sufficient for daily summary/outbox maintenance |
| **Queues** | Paid plan feature (Workers Paid) | Deferred | Use the D1 `event_outbox` and Durable Object broadcast on the free plan |

## 2. Capacity Scenarios Analysis (1,000 DAU Planning Assumptions)

*Note: These are capacity-planning assumptions, not confirmed usage. 1,000 DAU != 1,000 concurrent devices.*

Assume about 16 D1 row writes per cash sale with two line items, based on writes to the sale, item, payment, stock, journal, idempotency, outbox and audit tables.

| Scenario | DAU | Tx / User / Day | Total Tx / Day | Est. D1 Row Writes / Day | Est. Worker API Reqs / Day | Fits Cloudflare Free? |
|---|---:|---:|---:|---:|---:|---|
| **Pilot (Initial)** | 50 | 30 | 1,500 | ~24,000 (24%) | ~6,000 (6%) | **YES — Comfortable Free Tier** |
| **Light** | 1,000 | 10 | 10,000 | ~160,000 (160%) | ~30,000 (30%) | D1 write quota exceeded |
| **Moderate** | 1,000 | 50 | 50,000 | ~800,000 | ~120,000 | D1 write and Worker request quotas exceeded |
| **Heavy** | 1,000 | 150 | 150,000 | ~2,400,000 | ~350,000 | D1 write and Worker request quotas exceeded |

Set the pilot size below the estimated D1 write ceiling to leave capacity for other operations and spikes. Use measured daily usage to determine whether capacity exists for more outlets. Infrastructure upgrades are deferred. [Roadmap](UPDATED_ROADMAP.md)

## 3. Monitoring Thresholds & Graceful Degradation

Alert thresholds configured at **50%**, **75%**, **90%**, and **100%** of daily quota. When `503`/`429` or D1 daily quota hard-stop occurs:
1. Clients seamlessly continue Mode C offline cash POS & IndexedDB persistence.
2. UI displays explicit `Kapasitas Cloud Terbatas / Service Capacity Limited` status banner.
3. Nonessential sync/analytics pause; transactions remain durably queued and auto-sync when quota resets or service recovers.

## Kandidat Growth

Proyeksi harian menambah pembaruan terindeks pada penjualan tunai serta retur. First Sale menambah ledger satu kali per merchant. Bacaan dashboard dibatasi pada rentang WIB dan hingga 20 target aktif. Ukur konsumsi rows read, rows written, durasi Worker dan kegagalan sinkronisasi sebelum menambah outlet. Migrasi 0015 membaca penjualan historis pada saat pengisian awal. Cocokkan volume dan waktu migrasi saat menyiapkan persetujuan produksi. [Harga D1](https://developers.cloudflare.com/d1/platform/pricing/) · [Batas D1](https://developers.cloudflare.com/d1/platform/limits/)
