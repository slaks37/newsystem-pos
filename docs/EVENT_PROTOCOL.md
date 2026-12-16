# New System POS — Real-Time Event & Synchronization Protocol

## 1. Canonical Event Envelope (`SyncEventEnvelope`)

Every committed domain event persisted in D1 `event_outbox` and broadcast over `OutletCoordinator` WebSocket carries:

```json
{
  "event_id": "019b0a12-...",
  "outlet_seq": 42,
  "merchant_id": "019b0a00-...",
  "outlet_id": "019b0a01-...",
  "device_id": "019b0a02-...",
  "actor_id": "019b0a03-...",
  "event_type": "SaleCompleted",
  "schema_version": 1,
  "entity_id": "019b0a10-...",
  "entity_version": 1,
  "client_timestamp": "2026-12-09T00:30:00Z",
  "accepted_at": "2026-12-09T00:30:01Z",
  "idempotency_key": "019b0a10-...",
  "payload": {}
}
```

## 2. Authoritative Ordering & Deduplication Rules

- **Never order by client timestamps or UUIDv7 alone**: authoritative order is strictly `outlet_seq` (`INTEGER` monotonically incremented per `(merchant_id, outlet_id)` inside D1).
- **Idempotency**: Duplicate `POST /api/v1/sync/push` requests with the same `(merchant_id, idempotency_key)` return `200 OK` with `deduplicated: true` and the exact original committed response (`transaction_id`, `outlet_seq`, `receipt_number`).
- **Gap Detection**: Whenever a client receives a WebSocket frame with `event.outlet_seq > local_cursor + 1`, it immediately triggers `GET /api/v1/sync/pull?after_seq=<local_cursor>` to recover missed events in exact order.
- **Duplicate WS Delivery**: Clients ignore events where `event.outlet_seq <= local_cursor` or `event_id` is already recorded in local IndexedDB `applied_events`.

## 3. WebSocket Wire Frames

- Client -> Server: `"ping"` -> Server auto-responds `"pong"` via Durable Object `set_websocket_auto_response` **without waking hibernating DO isolate**.
- Server -> Client:
  - `{"kind":"Connected","outlet_id":"...","device_id":"...","connected_peers":2}`
  - `{"kind":"Event","event":{...SyncEventEnvelope...}}`
  - `{"kind":"SyncRequired","latest_seq":45}`

## Growth v1

Penyimpanan penjualan terkonfirmasi dan retur memicu perubahan proyeksi omzet harian dalam transaksi D1 yang sama. Outbox POS dan ID salenya tetap menjadi jejak sinkronisasi. Ledger First Sale mempunyai satu award per aturan dan merchant, dengan ID bukti, versi serta waktu penerimaan. Endpoint perencanaan kas dan demo memiliki jalur simulasi tersendiri. [Growth Engine](GROWTH_ENGINE.md)
