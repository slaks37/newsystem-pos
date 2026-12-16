# New System POS — Architecture Decision Records (ADRs)

## ADR-001: Fixed-Point Integer Minor Units (`i64`) + `rust_decimal` for Money & Quantities
- **Decision**: Persist all IDR monetary values in SQLite/D1 as `INTEGER` (`i64` Rupiah whole units, scale 0 for IDR, extensible via `currency_minor_unit_scale` for future currencies), and perform percentage discounts, tax rates, fractional quantities, and weighted-average HPP math with `rust_decimal::Decimal` rounding half-away-from-zero to `i64`.
- **Alternatives**: `f64` (rejected: IEEE-754 rounding drift breaks `SUM(debit) == SUM(credit)`), storing `TEXT` decimals everywhere (slower SQL `SUM()` aggregation in D1).
- **Trade-offs**: Exact integer arithmetic in D1 SQL and Rust with zero precision loss; requires explicit scale handling when multi-currency support is added.

## ADR-002: D1 Atomic Batch Commit-and-Publish Protocol (No Distributed DO+D1 Transactions)
- **Decision**: Authoritative mutations commit business rows AND an `event_outbox` row inside one `D1Database::batch(...)` call. `OutletCoordinator` DO only broadcasts post-commit notifications and holds no competing financial/inventory ledger.
- **Critical D1 Guard**: Because a 0-row `UPDATE` does **not** roll back a D1 batch, idempotency enforcement relies on `UNIQUE (merchant_id, idempotency_key)` constraint violations inside the batch and explicit pre-check + unique key inserts so duplicate submissions never double-post ledgers.
- **Recovery**: Missed WebSocket broadcasts are recovered automatically via cursor pull (`GET /api/v1/sync/pull?after_seq=<n>`) from D1 `event_outbox`.

## ADR-003: SQLite-Backed Durable Objects + WebSocket Hibernation on Cloudflare Free Tier
- **Decision**: Declare `OutletCoordinator` via `new_sqlite_classes` in `wrangler.jsonc` migrations and use `State::accept_web_socket` + `set_websocket_auto_response("ping", "pong")`.
- **Why**: Legacy KV-backed Durable Objects require Workers Paid, whereas SQLite-backed Durable Objects are included on Workers Free (100k req/day, 13,000 GB-s/day, 5 GB storage). WebSocket Hibernation prevents idle open cashier tabs from consuming DO duration quota, and Cloudflare applies a 20:1 incoming message billing ratio.

## ADR-004: Pure Leptos CSR WASM + Tailwind CSS + Workers Static Assets (No SSR Server)
- **Decision**: Serve the Leptos 0.8 CSR bundle (`apps/web/dist`) via Cloudflare Workers Static Assets (`assets.directory`), reserving Worker invocations strictly for `/api/*`.
- **Why**: Static asset requests on Cloudflare Workers are **free and unlimited** (do not consume the 100k/day Worker invocation quota). Client devices handle local cart math, product search, and IndexedDB persistence offline with sub-10ms latency.

## ADR-005: PBKDF2-HMAC-SHA256 (Web Crypto on Workers) vs Argon2id
- **Decision**: Use hardware-accelerated Web Crypto `PBKDF2-HMAC-SHA256` (100,000 iterations, 16-byte CSPRNG salt, constant-time verify) in Cloudflare Workers (`apps/cloud-api`), with a wire-compatible pure-Rust verifier/hasher in `newsystem-pos-security` (`pbkdf2_sha256$<iters>$<salt_b64>$<hash_b64>`). Support Argon2id for future native Local Hub / PostgreSQL deployments where CPU time >10 ms is unrestricted.
- **Why**: Cloudflare Workers Free imposes a strict **10 ms CPU time limit** per invocation. Pure-WASM Argon2id requires 150–400 ms CPU and fails on Free Tier. Web Crypto PBKDF2 executes in native BoringSSL within <2 ms Worker CPU time while meeting NIST SP 800-132 / OWASP guidance within platform caps (Cloudflare caps Web Crypto PBKDF2 at 100,000 iterations).

## ADR-006: Versioned Append-Only Ledgers for Inventory & Finance (Zero LWW on Balances)
- **Decision**: Inventory stock quantities and financial account balances can never be arbitrarily overwritten. Every change inserts immutable `inventory_movements` or balanced `journal_entries` + `journal_lines` rows; materialized `inventory_balances` are updated atomically in the same batch and verifiable via `SUM(quantity_delta) == current_qty`.
- **Offline Policy**: Offline cash sales are never silently discarded if stock goes negative upon sync; when outlet policy allows negative offline sales (`ALLOW_NEGATIVE_WITH_RECONCILIATION`), the sale commits and flags `reconciliation_required = 1` + creates a risk/reconciliation alert for supervisor review.

## ADR-007: Monotonic Per-Outlet Event Sequence via Durable Object / Atomic D1 Counter
- **Decision**: Assign authoritative `outlet_seq` monotonically on D1 acceptance (`outlet_sync_state.last_seq`) so clients never rely on client clocks or UUIDv7 timestamp ordering for delta sync cursors.

## ADR · Revisi beranda dan indikator harian

Beranda memakai `content_items` dan `content_revisions` yang sama dengan CMS. Pointer revisi aktif memungkinkan draft berubah selama halaman publik tetap memakai versi yang disetujui. Payload publik terstruktur dan daftar tautan dipilih dari rute yang dikenal.

Growth memakai proyeksi harian pada transaksi D1 yang sama dengan penjualan. Keputusan ini membatasi bacaan dashboard, menjaga konsistensi dengan retur, dan menghindari ketergantungan antrean berbayar. Konsumsi penulisan tambahan serta pengisian historis satu kali harus diukur pada data yang representatif. [Growth Engine](GROWTH_ENGINE.md) · [Content Studio](CONTENT_MANAGEMENT.md)
