# New System POS — Data Governance, Privacy Architecture & Admin Access Matrix

## 1. Lawful Processing Purposes (Indonesian UU PDP No. 27/2022 Alignment)
New System POS separates processing purposes and records merchant opt-in preferences in `merchant_data_preferences`:
1. **Core POS & Sync Delivery** (Contractual necessity) — transaction persistence, inventory & financial ledgers.
2. **Security & Fraud Protection** (Legitimate operational security) — session revocation, audit trails, anomaly alerts.
3. **Controlled Merchant Support** (Explicit request/grant) — time-limited, scoped, audited read-only `support_access_grants`.
4. **Aggregated Market Intelligence** (Explicit opt-in preference `analytics_opt_in`) — strictly excluded if merchant opts out; never exposes individual competitor metrics.
5. **External AI / MCP Interoperability** (Explicit OAuth consent per AI client) — scoped, revocable, never used for unauthorized AI model training.

## 2. Platform Administration Role Matrix (Strictly Isolated from Merchant & Marketing Sessions)

| Platform Role | Platform Overview (GMV vs Sub Rev) | Support-Gated Transaction Explorer | Create Support Grant | Market Intelligence (Suppressed Aggregates) | Content Studio / CMS / Workflows |
|---|:---:|:---:|:---:|:---:|:---:|
| `platform_owner` | Yes | Yes (Audited) | Yes | Yes | Yes |
| `platform_admin` | Yes | Yes (Audited) | Yes | Yes | Read |
| `support_agent` | Limited | **Only Assigned Active Grant** | No | No | No |
| `security_analyst` | Yes | Yes (Risk Scope, Audited) | No | No | No |
| `finance_admin` | Billing/GMV Split | No | No | No | No |
| `market_research_analyst` | Aggregate Only | **Denied (403)** | No | **Yes (Min-Cohort Suppressed)** | No |
| `marketing_admin` / `writer` / `editor` / `publisher` | **Denied (403)** | **Denied (403)** | **Denied (403)** | Approved Public Insights Only | **Role-Scoped CMS/Workflow** |

## 3. Privacy-Preserving Market Intelligence Safeguards
- **Original Record Immutability**: Product classification maps to `product_taxonomy_mappings` without modifying `products.name`.
- **Small-Cell Suppression**: Every category trend or benchmark cell requires `distinct_opted_in_merchants >= MIN_COHORT_SIZE` (default `5`). Cohorts below threshold are suppressed (`suppressed: true`, counts/values omitted) to prevent competitor re-identification.
- **PII Masking**: Transaction Explorer masks email addresses and omits unnecessary personal fields; raw payment credentials are never stored.
- **Privileged Audit Trail**: Every privileged view of merchant transactions logs `(actor_id, role, purpose, merchant_id, entity_id, grant_id, timestamp)` into immutable `privileged_access_logs`.

## Data pertumbuhan dan kemitraan

Ringkasan Growth dan target berada dalam ruang pemilik merchant. First Sale menyimpan sumber bukti yang telah disinkronkan. Ruang publik memakai data simulasi tersendiri. Data Growth masuk ke pemrosesan operasional untuk merchant sendiri. Evaluasi kemitraan di masa depan memakai persetujuan tujuan dan akses yang berbeda. [Growth Engine](GROWTH_ENGINE.md) · [Rancangan investasi](INVESTMENT_WORKFLOW.md)
