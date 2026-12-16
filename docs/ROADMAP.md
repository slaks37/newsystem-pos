# New System POS — Development Roadmap & Known Limitations

Arah pengembangan Business Growth mengikuti [Master Implementation Plan](MASTER_IMPLEMENTATION_PLAN.md). Matriks di bawah mencatat rancangan POS sebelum fase tersebut.

## Roadmap Status

| Phase | Scope | Status |
|---|---|---|
| **Phase 0** | Product vision, PRD, architecture, ADRs, schema/ERD, API & event protocol, security threat model, free-tier quota model | **IN PROGRESS / DELIVERED** |
| **Phase 1** | Technical Vertical Slice (Leptos CSR WASM + Workers Rust + D1 atomic batch + DO WebSocket Hibernation + IndexedDB offline cash POS + multi-device sync + financial/inventory reconciliation + tenant isolation) | **IN PROGRESS** |
| **Phase 2** | Full Universal POS (Shifts, cash register close, split/partial payments, hold/resume, customer directory, audit center UI) | NOT STARTED |
| **Phase 3** | Local Hub (Axum + SQLite + QR pairing + LAN WS + epoch failover) & advanced conflict UI | NOT STARTED |
| **Phase 4** | Payment adapters (Dynamic QRIS + signed webhooks + settlement), Procurement, HPP costing, Multi-outlet consolidation, Rule-based Anti-Fraud | NOT STARTED |
| **Phase 5** | 5 Industry Modules (F&B KDS/tables, Retail wholesale/batch, Laundry tags/status, Carwash bays/vehicles, Salon bookings) | NOT STARTED |
| **Phase 6** | CRM/Loyalty ledger, Promotion engine, WhatsApp authorized notifications, Workflow automation | NOT STARTED |
| **Phase 7** | Deterministic Business Health Score, Statistical forecasting, Optional read-only AI Consultant | NOT STARTED |
| **Phase 8** | Tauri 2 Desktop/Android/iOS native apps, native SQLite, ESC/POS printers & barcode hardware adapters | NOT STARTED |
| **Phase 9** | Subscriptions/entitlements, load testing (10->2,000 users), backup/restore drills, SEO marketing site, commercial compliance | NOT STARTED |

## Known Limitations (Honest Disclosure)

1. **Hosted Production Validation**: Local `workerd` (`wrangler dev --local`) executes the real compiled Rust WASM Worker, D1 SQLite, and Durable Object WebSockets, but **does not substitute for live hosted Cloudflare edge testing** (network RTT, live D1 replication latency, real Free-tier quota enforcement). Hosted deployment requires explicit user approval and live Cloudflare credentials/D1 provisioning.
2. **Browser IndexedDB Durability**: IndexedDB can be evicted by OS/browser storage pressure; native disk durability requires Phase 8 Tauri 2 + SQLite.
3. **Cloudflare Free D1 Write Ceiling**: 100,000 D1 row writes/day supports ~6,000–8,000 full double-entry sales/day on Free Tier; scaling to 1,000 DAU (10k+ sales/day) requires upgrading to Workers Paid (\$5/mo).
4. **Password Hashing on Workers Free**: Uses Web Crypto PBKDF2-HMAC-SHA256 (100k iterations, <2 ms CPU) instead of pure-WASM Argon2id due to the Workers Free 10 ms CPU cap (ADR-005).
5. **Phase 1 Scope Boundaries**: Digital QRIS live payment webhooks, Local Hub LAN server, Tauri native hardware printers, and AI Consultant are architected and scheduled for Phases 3–8, not simulated in Phase 1.
