# KarsaOS — Cloudflare Free Tier Limits & Capacity Model

Model berikut berasal dari perencanaan awal. Ukuran bundle terbaru dan skenario lokal ada di [bukti P0](TEST_EVIDENCE.md). Proyeksi jumlah kasir dan biaya di bawah bukan hasil pengukuran hosted. Hitung ulang dengan data nyata dan batas resmi sebelum keputusan kapasitas. [Batas Workers](https://developers.cloudflare.com/workers/platform/limits/), [batas D1](https://developers.cloudflare.com/d1/platform/limits/)


Verified against official Cloudflare Workers / D1 / Durable Objects / R2 documentation (checked 2026-12-09). Quotas are stored in a configurable model (`infrastructure/cloudflare/capacity-model.json`), never hardcoded in business logic.

## 1. Verified Cloudflare Free Plan Allowances

| Service | Free Plan Allowance | Hard Stop / Behavior | Architecture Implication |
|---|---|---|---|
| **Workers Static Assets** | Unlimited free requests | Free when served directly | Hosts Leptos WASM, Tailwind CSS, PWA icons & SW at $0 |
| **Workers Requests** | 100,000 req / day (resets 00:00 UTC) | Fails with error once exceeded | Reserve Worker calls strictly for `/api/v1/*`; batch non-urgent telemetry |
| **Workers CPU Time** | 10 ms CPU / invocation (128 MB RAM) | Aborted if exceeded | Use native Web Crypto PBKDF2 (<2 ms) instead of pure-WASM Argon2 |
| **Durable Objects (SQLite)** | 100,000 req / day; 13,000 GB-s / day; 5 GB total storage; 100 classes | Hard stop on Free | Mandatory `new_sqlite_classes`; use WebSocket Hibernation + auto-pong; 20:1 incoming WS message billing ratio |
| **Cloudflare D1** | 5M rows read / day; 100,000 rows written / day; 5 GB total (500 MB/DB); 10 DBs; 50 queries/invocation; 7-day Time Travel | Hard stop until 00:00 UTC | **Primary bottleneck!** Every cash sale batch writes ~9–12 rows -> Free D1 supports ~8,000–10,000 sales/day before Paid upgrade is required |
| **Cloudflare R2** | 10 GB storage/mo; 1M Class A ops/mo; 10M Class B ops/mo; $0 egress | Pay-as-you-go beyond free | Ideal for Phase 2+ receipt exports, laundry photos, and R2 backups |
| **Cron Triggers** | Up to 5 Cron Triggers / account | Counts toward Worker reqs | Sufficient for daily summary/outbox maintenance |
| **Queues** | Paid plan feature (Workers Paid) | Not relied on in Phase 1 Free | Use D1 `event_outbox` + DO broadcast on Free Tier; adopt Queues only on Paid |

## 2. Capacity Scenarios Analysis (1,000 DAU Planning Assumptions)

*Note: These are capacity-planning assumptions, not confirmed usage. 1,000 DAU != 1,000 concurrent devices.*

Assume 1 average cash sale = 2 line items -> ~11 D1 row writes (`sales_transactions` 1 + `items` 2 + `payments` 1 + `inventory_movements` 2 + `inventory_balances` 2 + `journal_entries` 1 + `journal_lines` 4 + `idempotency_keys` 1 + `event_outbox` 1 + `audit_events` 1 = **16 row writes** per 2-item sale; ~12 row writes per 1-item sale).

| Scenario | DAU | Tx / User / Day | Total Tx / Day | Est. D1 Row Writes / Day | Est. Worker API Reqs / Day | Fits Cloudflare Free? |
|---|---:|---:|---:|---:|---:|---|
| **Pilot (Initial)** | 50 | 30 | 1,500 | ~24,000 (24%) | ~6,000 (6%) | **YES — Comfortable Free Tier** |
| **Light** | 1,000 | 10 | 10,000 | ~160,000 (160%) | ~30,000 (30%) | **NO (Exceeds D1 100k Free writes)** -> Workers Paid (\$5/mo covers 50M writes/mo = ~1.66M/day!) |
| **Moderate** | 1,000 | 50 | 50,000 | ~800,000 | ~120,000 | **Workers Paid (\$5/mo base + minimal overage)** |
| **Heavy** | 1,000 | 150 | 150,000 | ~2,400,000 | ~350,000 | **Workers Paid + D1 usage / evaluate PostgreSQL or merchant DB routing** |

### Key Honesty Finding
Because KarsaOS refuses to sacrifice auditable inventory movements or balanced double-entry accounting (~12–16 D1 row writes per sale), **Cloudflare Free handles up to ~6,000–8,000 full double-entry sales/day** (~50–250 active pilot UMKM cashiers). Reaching 1,000 DAU at 10+ tx/user/day cleanly transitions to **Workers Paid (\$5/month)** with **zero code or architectural changes** (Workers Paid includes 10M requests/mo, 25B D1 reads/mo, 50M D1 writes/mo, 400k GB-s DO duration/mo).

## 3. Monitoring Thresholds & Graceful Degradation

Alert thresholds configured at **50%**, **75%**, **90%**, and **100%** of daily quota. When `503`/`429` or D1 daily quota hard-stop occurs:
1. Clients seamlessly continue Mode C offline cash POS & IndexedDB persistence.
2. UI displays explicit `Kapasitas Cloud Terbatas / Service Capacity Limited` status banner.
3. Nonessential sync/analytics pause; transactions remain durably queued and auto-sync when quota resets or service recovers.
