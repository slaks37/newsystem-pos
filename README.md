# KarsaOS — Rust-First Business Operating System for Indonesian UMKM

> **Jangan sekadar mencatat bisnis Anda. Pahami. Kendalikan. Lindungi. Kembangkan.**

KarsaOS is a greenfield, local-first, offline-first, Rust-first Business Operating System engineered for Indonesian micro, small, and medium enterprises (F&B, Retail/Minimarket, Laundry, Carwash, Barbershop/Salon) running on Cloudflare Free-first serverless edge infrastructure.

## Stack

- **Web Frontend (`apps/web`)**: Rust, Leptos 0.8 CSR, WebAssembly, Tailwind CSS v4, Service Worker (PWA), IndexedDB (`karsa-storage-indexeddb`).
- **Cloud Backend (`apps/cloud-api`)**: Rust, `workers-rs 0.9`, Cloudflare Workers, Workers Static Assets, Cloudflare D1 (atomic batch transactions), SQLite-backed Durable Objects with WebSocket Hibernation (`OutletCoordinator`).
- **Portable Rust Core (`crates/*`)**: `karsa-shared-types`, `karsa-domain`, `karsa-finance` (double-entry balanced ledger), `karsa-inventory` (append-only movement ledger), `karsa-sync-engine`, `karsa-security`.

## Quick Start (Local Development & Verification)

```bash
npm install
npm run test:rust
npm run build
npm run db:migrate:local
npm run dev
```

Then run automated multi-device integration and real Chrome browser E2E verification:
```bash
npm run test:integration
npm run test:e2e
```

## Documentation

- [Product Vision](docs/PRODUCT_VISION.md) · [PRD](docs/PRD.md) · [Architecture](docs/ARCHITECTURE.md) · [ADRs](docs/ARCHITECTURE_DECISIONS.md)
- [Database Schema](docs/DATABASE_SCHEMA.md) · [ERD](docs/ERD.md) · [API Specification](docs/API_SPECIFICATION.md) · [Event Protocol](docs/EVENT_PROTOCOL.md)
- [Offline Architecture](docs/OFFLINE_ARCHITECTURE.md) · [Financial & Inventory Engines](docs/FINANCIAL_ENGINE.md) · [Local Hub](docs/LOCAL_HUB.md)
- [Design System](docs/DESIGN_SYSTEM.md) · [Security & Threat Model](docs/SECURITY.md) · [Free Tier Limits](docs/FREE_TIER_LIMITS.md)
- [Cloudflare Deployment](docs/CLOUDFLARE_DEPLOYMENT.md) · [Test Plan](docs/TEST_PLAN.md) · [Roadmap & Known Limitations](docs/ROADMAP.md)
