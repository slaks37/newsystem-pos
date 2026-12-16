# New System POS — Security Architecture & Threat Model

## 1. Security Controls Implemented in Phase 1

- **Tenant Isolation**: Every table and SQL query scopes strictly by authenticated `merchant_id` (and `outlet_id` where outlet-bound) derived solely from verified server-side HMAC-SHA256 bearer tokens — never from client-supplied request body fields.
- **Password Hashing (ADR-005)**: PBKDF2-HMAC-SHA256 with 100,000 iterations, 16-byte CSPRNG salt, constant-time verification (`subtle::ConstantTimeEq`), running via native Web Crypto inside Cloudflare Workers (<2 ms CPU, respecting the 10 ms Free Tier CPU limit).
- **Signed Session Tokens**: HS256-style signed payload (`base64url(payload).base64url(hmac_sha256)`) validated in constant time, checked against `sessions` revocation/expiry table, binding `merchant_id`, `outlet_id`, `user_id`, `device_id`, and `role`.
- **Server-Side Pricing & RBAC Enforcement**: Client cart calculations are purely UX previews. On `/api/v1/sync/push`, the Worker loads authoritative product prices, costs (HPP), and tax settings from D1, verifies role permissions (e.g., cashiers cannot create products, override prices, or execute unauthorized refunds), and rejects tampered totals or unauthorized discounts.
- **WebSocket Authorization**: `/api/v1/realtime/ws` validates token signature, expiration, active session, and matching `merchant_id`/`outlet_id` **before** forwarding the upgrade to `OutletCoordinator` DO. Cross-tenant DO access is structurally impossible because the DO name is derived server-side from the authenticated token (`merchant:{token.merchant_id}:outlet:{token.outlet_id}`).
- **Cache Safety**: All `/api/v1/*` responses send `Cache-Control: no-store, private` so authenticated financial data is never cached by Cloudflare CDN edge caches.
- **Secret Hygiene**: `AUTH_TOKEN_SECRET` is injected via Wrangler secrets / `.dev.vars` (git-ignored) and never embedded in WASM bundles or source files.

## 2. STRIDE Threat Model Summary

| Threat | Vector | Mitigation | Status |
|---|---|---|---|
| **Spoofing** | Forged session token or cross-tenant WS hijack | HMAC-SHA256 constant-time verify + server-derived DO namespace from token claims | Implemented (Phase 1) |
| **Tampering** | Client sends fake Rp1 price for Rp50.000 item | Server reloads canonical `products.price_idr` from D1 and recomputes authoritative totals | Implemented (Phase 1) |
| **Repudiation** | Cashier deletes sale or edits journal | Append-only `sales_transactions`, `inventory_movements`, `journal_entries`, `audit_events` | Implemented (Phase 1) |
| **Info Disclosure** | Merchant B queries Merchant A IDs (IDOR) | Mandatory `WHERE merchant_id = ?` bound from token on every SQL query + integration test | Implemented (Phase 1) |
| **Denial of Service** | Retry storms / D1 quota exhaustion / WS idle drain | Exponential backoff with jitter, DO WebSocket Hibernation + auto-pong, graceful offline degradation | Implemented (Phase 1) |
| **Elevation of Privilege** | Cashier calls product create or refund endpoint | Server-side RBAC guard (`Role::can(...)`) enforced before DB access | Implemented (Phase 1) |
| **Offline Revocation Lag** | Revoked employee sells offline before reconnect | Bounded offline token TTL + server-side flag `reconciliation_required` + risk incident on late sync | Designed & Partial (Phase 1–2) |

## Business Growth dan publikasi beranda

Ruang Naik Kelas hanya untuk sesi pemilik merchant. Operasi target memeriksa tenant server-side. Staf konten, kasir dan klien integrasi memakai batas izin masing-masing. Preview beranda memerlukan sesi editorial, memakai frame tanpa izin menjalankan JavaScript, dan ditandai privat. Publikasi memeriksa versi serta peran. Uji lokal menolak suntingan writer pada artikel yang disetujui atau tayang. [Bukti pengujian](TEST_EVIDENCE.md)
