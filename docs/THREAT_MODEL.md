# New System POS — Security Threat Model

See [SECURITY.md](SECURITY.md) for active Phase 1 controls and STRIDE mitigation table.

## Trust Boundaries
1. **Browser / Client Device (Untrusted)**: Holds IndexedDB catalog cache, local outbox, and scoped time-bounded session token. Never holds `AUTH_TOKEN_SECRET`, payment provider keys, or authoritative balance authority.
2. **Cloudflare Edge Worker (`apps/cloud-api`, Trusted Enforcement Boundary)**: Verifies HMAC-SHA256 tokens in constant time, verifies active non-revoked session in D1, enforces RBAC permissions, recomputes authoritative totals from D1 prices/costs, and derives `OutletCoordinator` DO namespace exclusively from authenticated token claims.
3. **Cloudflare D1 (Authoritative Ledger)**: Enforces foreign keys, check constraints (`total_debit_idr = total_credit_idr`), `UNIQUE (merchant_id, idempotency_key)`, and strict `merchant_id` scoping.

## Residual Risks Tracked for Phases 2–9
- Offline credential revocation latency until device reconnects (mitigated by 72h bounded `offline_valid_until` TTL + late-sync audit flagging).
- Browser local storage physical access on shared tablets (mitigated in Phase 2 via short cashier PIN lock & auto-lock timeout).
- D1 write quota exhaustion DoS (mitigated in Phase 2+ via Cloudflare Rate Limiting rules + client offline degradation).
