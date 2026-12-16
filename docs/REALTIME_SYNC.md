# New System POS — Real-Time Synchronization & Conflict Resolution Guide

See [EVENT_PROTOCOL.md](EVENT_PROTOCOL.md) for wire envelopes and [OFFLINE_ARCHITECTURE.md](OFFLINE_ARCHITECTURE.md) for local persistence lifecycle.

## 1. Commit-and-Publish Real-Time Sequence

```mermaid
sequenceDiagram
    participant DevA as Device A (Leptos WASM + IDB)
    participant Worker as Cloud API Worker (workers-rs)
    participant D1 as Cloudflare D1 (Authoritative)
    participant DO as OutletCoordinator DO (SQLite + WS Hibernation)
    participant DevB as Device B (Leptos WASM + IDB)

    DevA->>DevA: Persist OutboxRecord to IndexedDB (PENDING_CLOUD_SYNC)
    DevA->>Worker: POST /api/v1/sync/push (UUIDv7 idempotency_key)
    Worker->>D1: Atomic batch(): sales + items + payment + inventory + balanced journal + event_outbox(seq=N) + idempotency
    D1-->>Worker: Committed (seq=N)
    Worker->>DO: POST /broadcast (SyncEventEnvelope seq=N)
    DO-->>DevB: WS Frame Event(seq=N)
    Worker-->>DevA: 201 Created (PushSaleResponse, receipt KRS-000001)
    DevA->>DevA: Save confirmed tx & delete from IndexedDB outbox
    DevB->>DevB: Update IndexedDB & reactive UI stock/reports live
```

## 2. Missed-Event Recovery & Hibernation
- Idle WebSockets remain connected at the edge with zero active DO duration billing (`state.accept_websocket_with_tags` + `set_websocket_auto_response("ping", "pong")`).
- Upon reconnect or sequence gap (`event.outlet_seq > local_seq + 1`), clients execute `GET /api/v1/sync/pull?after_seq=<local_seq>` and apply missing events in strict ascending `outlet_seq` order.

## 3. Conflict Policy Enforcement
Implemented canonically in `newsystem-pos-domain::conflict_policy_for(...)` and `newsystem-pos-inventory::evaluate_stock_deduction(...)`. Last-write-wins is strictly forbidden for financial balances, inventory stock quantities, payment verification states, and loyalty balances.
