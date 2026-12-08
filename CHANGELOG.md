# Changelog

## [0.1.0] - 2026-12-09 — Phase 0 Foundation & Phase 1 Technical Vertical Slice
### Added
- Greenfield Cargo Workspace (`karsa-os`) completely independent of any prior product or codebase.
- Phase 0 architecture, PRD, ERD, API specification, event protocol, offline architecture, financial/inventory engine specs, security threat model, design system, and verified Cloudflare Free tier capacity model.
- Portable Rust business domain crates (`karsa-shared-types`, `karsa-domain`, `karsa-finance`, `karsa-inventory`, `karsa-sync-engine`, `karsa-security`).
- Browser WASM IndexedDB local persistence adapter (`karsa-storage-indexeddb`).
- Rust Cloudflare Worker backend (`apps/cloud-api`) using `workers-rs 0.9.0`, Cloudflare D1 atomic batch commits, SQLite-backed `OutletCoordinator` Durable Object with WebSocket Hibernation, and Workers Static Assets.
- Leptos 0.8 CSR WASM + Tailwind CSS v4 PWA (`apps/web`) with Bahasa Indonesia (default) / English toggle, Cashier Workspace, Owner Overview/Reports/Inventory/Finance views, printable receipt preview, and offline-first durable outbox recovery.
