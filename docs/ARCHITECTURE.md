# New System POS — System Architecture

## 1. Five-Layer Hybrid Local-First, Cloud-Connected Architecture

```mermaid
flowchart TD
    subgraph L1["1. Client Application Layer (Leptos CSR WASM + Tailwind + PWA / Future Tauri 2)"]
        UI_Cashier["Cashier Workspace"]
        UI_Owner["Owner Command Center"]
        UI_Ops["Operational & Receipt Views"]
        SW["Service Worker (Offline Shell Cache)"]
    end

    subgraph L2["2. Shared Portable Rust Business Domain (Zero Hosting Coupling)"]
        SharedTypes["newsystem-pos-shared-types (UUIDv7, Money i64/Decimal, Sector Profiles, Events)"]
        Domain["newsystem-pos-domain (Validation, POS Rules, Conflict Policies)"]
        Finance["newsystem-pos-finance (Balanced Double-Entry Journal, COGS/HPP)"]
        Inventory["newsystem-pos-inventory (Append-Only Movement Ledger, Reconciliation)"]
        SyncCore["newsystem-pos-sync-engine (Outbox State Machine, Cursor, Backoff)"]
        Security["newsystem-pos-security (PBKDF2/HMAC, RBAC, Tenant Guards)"]
    end

    subgraph L3["3. Local Persistence & Sync Layer"]
        IDB["newsystem-pos-storage-indexeddb (Browser WASM IndexedDB)"]
        SQLite["Future: newsystem-pos-storage-sqlite (Tauri 2 & Local Hub)"]
        WSClient["WebSocket Sync Client + Cursor Catch-Up"]
    end

    subgraph L4["4. Cloud API & Real-Time Coordination (Cloudflare Workers workers-rs)"]
        Assets["Workers Static Assets (WASM + CSS + PWA, Free Unlimited)"]
        WorkerAPI["Rust Worker HTTP API (/api/v1/*)"]
        DO["OutletCoordinator SQLite Durable Object (WebSocket Hibernation)"]
    end

    subgraph L5["5. Authoritative Business Data & Intelligence Layer"]
        D1["Cloudflare D1 (Authoritative Relational DB + Atomic Batch)"]
        R2["Cloudflare R2 (Future Backups / Receipts / Media)"]
        BI["Deterministic BI & Optional AI Layer (Phase 7)"]
    end

    UI_Cashier --> Domain
    UI_Owner --> Finance
    Domain --> IDB
    SyncCore --> IDB
    SyncCore --> WSClient
    WSClient <-->|"HTTPS /api/v1/sync/*"| WorkerAPI
    WSClient <-->|"WSS /api/v1/realtime/ws"| DO
    WorkerAPI -->|"Atomic Batch Commit + Event Outbox"| D1
    WorkerAPI -->|"Post-Commit Broadcast Notification"| DO
    DO -.->|"Never Competing Ledger; Coordination Only"| WorkerAPI
    D1 --> BI
```

## 2. Authoritative Data Ownership & Consistency Boundary

1. **Authoritative Source of Truth**: Cloudflare D1 holds all accepted business records (`sales_transactions`, `inventory_movements`, `journal_entries`, `event_outbox`).
2. **No Distributed Transactions (DO <-> D1)**:
   - Every mutating command commits business rows **and** an `event_outbox` row (with monotonic `outlet_seq`) inside a **single atomic D1 `batch()`**.
   - Only **after** D1 commit succeeds does the Worker call the outlet's `OutletCoordinator` Durable Object to broadcast the committed event envelope to connected WebSocket clients.
   - If the DO broadcast fails or a device is offline, no data is lost: clients detect sequence gaps (`event.outlet_seq > last_seen_seq + 1`) or reconnect and pull missed events via `GET /api/v1/sync/pull?after_seq=<cursor>` directly from D1 `event_outbox`.
3. **Durable Objects Role**: Coordination-only (`OutletCoordinator`, keyed deterministically via `id_from_name("merchant:{merchant_id}:outlet:{outlet_id}")`). Uses **SQLite-backed Durable Objects** (`new_sqlite_classes`) so it runs on Cloudflare Free Tier, with **WebSocket Hibernation** (`state.accept_web_socket` + `set_websocket_auto_response("ping", "pong")`) so idle connected devices consume zero active compute duration.

## 3. Technology Compatibility Matrix (Verified 2026-12)

| Crate / Technology | Version | Native Rust (`aarch64-apple-darwin`) | Browser WASM (`wasm32`) | Cloudflare Workers WASM (`wasm32`) | Notes |
|---|---:|:---:|:---:|:---:|---|
| `rustc` / `cargo` | `1.98.1` | Verified | Verified | Verified | `wasm32-unknown-unknown` installed |
| `serde` / `serde_json` | `1.0` | Yes | Yes | Yes | Canonical JSON wire & storage serialization |
| `rust_decimal` | `1.43.0` | Yes | Yes | Yes | Pure Rust fixed-point decimal (tax/HPP/qty) |
| `uuid` (`v7`, `serde`, `js`) | `1.29.3` | Yes | Yes | Yes | Time-ordered IDs (`js` + `getrandom/wasm_js` on wasm32) |
| `chrono` (`serde`, `wasmbind`) | `0.4.45` | Yes | Yes | Yes | UTC RFC3339 timestamps; JS Date clock on wasm32 |
| `thiserror` | `2.0` | Yes | Yes | Yes | Typed domain & protocol errors |
| `hmac` / `sha2` / `subtle` / `base64` | `0.12` / `0.10` / `2.6` / `0.22` | Yes | Yes | Yes | Constant-time HMAC-SHA256 tokens & PBKDF2 verify |
| `leptos` (`csr`) | `0.8.23` | N/A | Yes | N/A | Fine-grained reactive CSR UI (`wasm-bindgen 0.2.126`) |
| `rexie` / `web-sys` IndexedDB | `0.6.2` / `0.3` | N/A | Yes | N/A | Browser IndexedDB local persistence + outbox |
| `worker` / `worker-build` | `0.9.0` | N/A | N/A | Yes | Official Cloudflare `workers-rs` + D1 + DO Hibernation |
| `axum` / `rusqlite` | `0.8.9` / `0.34+` | Yes | No | No | Reserved for Phase 3 Local Hub & Phase 8 Tauri native |
| `argon2` | `0.5.3` | Yes | Slow | **Avoid on Free** | Exceeds CF Workers Free 10 ms CPU budget; use Web Crypto PBKDF2-SHA256 on Workers (see ADR-005) |

## 4. Modular Monolith Crate Boundaries

- `newsystem-pos-shared-types`: Wire DTOs, monetary newtype (`MoneyIdr` / `i64` minor units + `Decimal` math helpers), UUIDv7 IDs, `SectorCode` & `SectorProfile`, `SyncEventEnvelope`.
- `newsystem-pos-domain`: Business aggregates, input validation, deterministic POS cart calculation (discounts, tax, change), conflict strategy definitions, sector onboarding templates.
- `newsystem-pos-finance`: Double-entry chart of accounts (1000 Kas, 1200 Persediaan, 4000 Penjualan, 5000 HPP, 5100 Beban Operasional, 2000 Hutang, 3000 Modal), atomic balanced journal generation, trial balance & P&L invariants.
- `newsystem-pos-inventory`: Append-only `InventoryMovement` ledger (`OPENING`, `SALE_OUT`, `REFUND_IN`, `PURCHASE_IN`, `ADJUSTMENT`), balance derivation, reconciliation verification, offline stock policy enforcement.
- `newsystem-pos-sync-engine`: Offline transaction lifecycle (`DRAFT` -> `LOCALLY_COMMITTED` -> `PENDING_CLOUD_SYNC` -> `SYNCING` -> `CLOUD_CONFIRMED` / `RECONCILIATION_REQUIRED`), exponential backoff with jitter, sequence gap detector.
- `newsystem-pos-security`: RFC 2898 PBKDF2-HMAC-SHA256 + Web Crypto interop, HMAC-SHA256 signed JWT-like session tokens (`HS256`), constant-time equality (`subtle`), RBAC permission matrix, tenant & outlet authorization guards.
- `newsystem-pos-storage-indexeddb`: Browser WASM IndexedDB adapter storing products, outbox transactions, applied events, sync cursors, receipts, and bounded offline session metadata.
- `apps/cloud-api`: `workers-rs` Worker router, D1 atomic batch repository, `OutletCoordinator` SQLite Durable Object with WebSocket Hibernation, Static Assets fallback.
- `apps/web`: Leptos 0.8 CSR PWA with Tailwind CSS v4, Service Worker, Cashier Workspace, Owner Overview/Reports/Inventory/Finance views, receipt modal, and real-time sync banner.
