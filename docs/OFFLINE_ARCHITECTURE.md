# KarsaOS — Offline-First, Real-Time Sync & Conflict Resolution

## 1. Local Persistence (Browser IndexedDB / Future Native SQLite)

Browser PWA (`karsa-storage-indexeddb`) maintains versioned object stores in IndexedDB (`karsa_os_local_v1`):
- `kv_meta`: Auth session metadata (scoped, time-bounded, never secrets), active device ID, `last_outlet_seq`, `last_sync_at`, operating mode.
- `products`: Authorized outlet product catalog + cached authoritative stock balance + pending local stock delta estimate.
- `tx_outbox`: Durable queue of offline/pending transactions with explicit lifecycle state.
- `transactions`: Committed & local transaction history + printable receipts.
- `applied_events`: Deduplication set of applied `event_id`s.

### Browser Storage Durability Note
Browser requests `navigator.storage.persist()` on boot when available. **Known Browser Limitation**: IndexedDB is not equivalent to permanent native disk storage; OS storage pressure or explicit user site-data clearing can evict IndexedDB. The UI warns operators when unsynchronized outbox records exist and blocks logout until outbox is empty or explicitly acknowledged. Native durability is delivered via Tauri 2 + SQLite in Phase 8.

## 2. Offline Transaction State Machine

```mermaid
stateDiagram-v2
    [*] --> DRAFT
    DRAFT --> LOCALLY_COMMITTED: Persist to IndexedDB before receipt
    LOCALLY_COMMITTED --> PENDING_CLOUD_SYNC: Queued in Outbox
    PENDING_CLOUD_SYNC --> SYNCING: Network available / Push sent
    SYNCING --> CLOUD_CONFIRMED: Authoritative D1 ACK received
    SYNCING --> RECONCILIATION_REQUIRED: Negative stock / price drift flagged
    SYNCING --> PENDING_CLOUD_SYNC: Transient failure / Backoff retry
    LOCALLY_COMMITTED --> HUB_CONFIRMED: Mode B Local Hub ACK (Phase 3)
    HUB_CONFIRMED --> CLOUD_CONFIRMED: Hub flushes to Cloud
```

## 3. Three Operating Modes

| Mode | Condition | Behavior |
|---|---|---|
| **Mode A — Cloud Connected** | Internet + Cloud API reachable | Local commit -> immediate `/api/v1/sync/push` -> D1 atomic batch -> DO WebSocket broadcast to peers (<2s target). |
| **Mode B — Local Hub (Phase 3)** | LAN Wi-Fi up, Internet down | Paired Rust Axum + SQLite Hub coordinates LAN WebSocket & holds cloud outbox with epoch fencing. |
| **Mode C — Fully Disconnected** | No Internet & no Local Hub | Full local catalog search, cart, cash sales, receipt preview, IndexedDB outbox. Displays clear `Offline` badge + pending count. Never claims live peer sync or online QRIS verification. |

## 4. Domain-Specific Conflict Resolution Matrix

| Domain | Strategy | Never Use LWW? |
|---|---|---|
| Sales Transactions | Append-only with UUIDv7 `idempotency_key` | Yes — completed sales are never silently dropped |
| Payments | Provider verification + idempotency key | Yes — manual vs verified states separated |
| Inventory | Append-only `inventory_movements` ledger | Yes — negative offline stock sets `reconciliation_required` flag & risk incident |
| Finance | Balanced double-entry journals; reversals only | Yes — finalized journals are immutable |
| Loyalty (Phase 6) | Points movement ledger | Yes |
| Products / Catalog | Optimistic concurrency (`version`) | Versioned updates |
| Bookings / Tables (Phase 5) | Atomic coordinator reservation; restricted offline | Centralized lease |

## Bukti pertumbuhan

Penjualan pending tetap dapat dilanjutkan oleh alur IndexedDB dan outbox yang berjalan. Dasbor Naik Kelas mengambil data terkonfirmasi setelah sinkronisasi. Saat offline, pengguna melihat status koneksi dan perlu menyambung untuk menyimpan target atau memperbarui perkembangan. [Growth Engine](GROWTH_ENGINE.md)
