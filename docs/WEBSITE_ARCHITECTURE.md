# New System POS — Public Website Architecture & SEO Strategy

## 1. Dual Rendering & Domain Consolidation Strategy
To maximize organic SEO discoverability on **Cloudflare Free** without paying for multiple servers, New System POS serves public SEO content and authenticated applications through clean logical routing on a single Cloudflare Worker:

| Logical Domain | Local / Single-Host Route | Rendering Engine | Auth Boundary |
|---|---|---|---|
| `brand.id` | `/`, `/features`, `/solutions/*`, `/pricing`, `/blog/*`, `/news/*`, `/learn/*`, `/tools/*`, `/templates`, `/help`, `/developers`, `/integrations`, `/about`, `/contact`, `/privacy`, `/terms`, `/data-usage`, `/security`, `/status` | **Pure Rust SSR HTML** (`newsystem-pos-website-ssr`) — zero WASM needed for crawling/indexing | Public (no private cookies; drafts never returned) |
| `app.brand.id` | `/app` (and `/app/*`) | **Leptos 0.8 CSR WASM + IndexedDB + SW** (`apps/web`) | Merchant Bearer Token (IndexedDB) |
| `studio.brand.id` | `/studio` | **Content Studio & Automation UI** backed by `/api/v1/content`, `/api/v1/learning`, `/api/v1/marketing`, `/api/v1/seo` | Isolated Platform/Marketing Token (`marketing_*` roles; zero merchant transaction access) |
| `admin.brand.id` | `/admin` | **Platform Control Center** backed by `/api/v1/platform/*` | Isolated Platform Admin Token + MFA policy + Support Grants + Immutable Audit Log |
| `mcp.brand.id` | `/mcp`, `/.well-known/oauth-protected-resource`, `/.well-known/oauth-authorization-server` | **Remote Rust MCP Server (Streamable HTTP JSON-RPC 2.0)** | OAuth 2.1 + PKCE S256 per-user scoped connection tokens (SHA-256 hashed in D1) |

## 2. Technical SEO Guarantees
- Every public route returns complete, semantic HTML5 directly from Rust without executing client WASM.
- Dynamic `/sitemap.xml` includes static public routes + published CMS articles + published Academy lessons (strictly excludes `draft`, `in_review`, `unpublished`, `archived`).
- `/robots.txt` declares crawlable routes and sitemap URL (never relied upon as a security control — private routes enforce server-side authentication).
- `/rss.xml` syndicates published blog & news items.
- CMS `content_redirects` supports `301`/`302` redirect management without redeploying code.
- Structured JSON-LD (`SoftwareApplication`, `Article`, `Course`, `BreadcrumbList`, `WebApplication`) is emitted strictly for visibly verified properties — zero fabricated star ratings, customer counts, or logos.
- Priority Indonesian UMKM topic clusters map cleanly to `/solutions/*`, `/blog/*`, `/learn/*`, and `/tools/*` without keyword-stuffed doorway pages.
