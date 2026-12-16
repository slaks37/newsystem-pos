# New System POS — Remote Personal Merchant MCP Architecture & Authorization

## 1. Protocol & Transport
- **Implementation**: 100% Rust inside `apps/cloud-api` + `crates/mcp-tools` (zero TypeScript workaround needed).
- **Transport**: MCP Streamable HTTP (`POST /mcp`, JSON-RPC 2.0 supporting `initialize`, `notifications/initialized`, `ping`, `tools/list`, `tools/call`).
- **OAuth 2.1 + PKCE (`S256`) Discovery & Flow**:
  1. `GET /.well-known/oauth-protected-resource` returns `resource`, `authorization_servers`, `scopes_supported`.
  2. `GET /.well-known/oauth-authorization-server` returns `issuer`, `authorization_endpoint`, `token_endpoint`, `code_challenge_methods_supported: ["S256"]`.
  3. Authenticated merchant user grants explicit consent on **Connect Your AI** (`POST /api/v1/mcp/oauth/authorize`) choosing scopes, outlet, and PKCE `code_challenge` -> receives short-lived `authorization_code` (5 min TTL, single-use).
  4. AI client exchanges `(code, code_verifier, client_id)` at `POST /api/v1/mcp/oauth/token` -> Worker verifies `BASE64URL(SHA256(code_verifier)) == code_challenge` in constant time -> mints connection-scoped MCP bearer token, persists ONLY `SHA-256(token)` in `mcp_connections`, and returns token + granted scopes.
  5. Merchant can inspect active connections, last tool usage, and immediately revoke access via `POST /api/v1/mcp/connections/:id/revoke`.

## 2. Security & Least-Privilege Intersection
- **Double Gate**: Every `tools/call` enforces `user_role.has_permission(tool.perm) && connection.granted_scopes.contains(tool.scope) && !connection.revoked && connection.expires_at > now`. A Cashier can **never** escalate to Owner finance privileges via MCP.
- **No Raw SQL / No Destructive Writes**: External AI clients cannot submit SQL or mutate finalized sales, payments, stock balances, or financial journals. Write-adjacent tools (e.g., `draft_purchase_order`) create strictly unapproved drafts in `purchase_order_drafts` requiring human review inside Business OS.
- **Mandatory Freshness Metadata**: Every analytical response returns `merchant_scope`, `outlet_scope`, `currency`, `data_freshness`, `last_outlet_seq`, and an explicit warning noting that unsynchronized offline device transactions are excluded until synced.
- **Prompt Injection Defense**: All stored business text is returned inside structured JSON fields marked as untrusted data (`data_trust: "UNTRUSTED_BUSINESS_TEXT"`) and never interpreted as tool instructions.
