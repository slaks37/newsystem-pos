# New System POS — Function & API Naming Standard + Extended Capacity Priority

## 1. Clear Naming Standard (Section 47)
- **User Interfaces**: Plain Indonesian/English business names (`Laporan Penjualan`, `Mutasi Stok`, `Hubungkan AI Anda / Connect Your AI`, `Eksplorasi Transaksi / Transaction Explorer`, `Kalender Konten`, `Pembuat Otomasi`, `Tren Pasar`).
- **Rust Functions**: Idiomatic `action_business_object` (`calculate_product_cost`, `calculate_break_even_target`, `create_article_draft`, `approve_article`, `publish_article`, `execute_marketing_workflow`, `authorize_ai_connection`, `validate_mcp_permission`, `execute_merchant_tool`, `get_platform_overview`, `request_merchant_support_access`, `classify_product_category`, `aggregate_market_sales`, `record_admin_data_access`).

## 2. Extended Ecosystem Workload Priority (Cloudflare Free Protection)
When approaching Cloudflare Free daily limits (100k Worker req/day, 100k D1 writes/day), workloads prioritize strictly in order:
1. Cashier POS transactions & payment verification (highest — local IndexedDB always preserves offline cash sales).
2. Transaction synchronization, inventory & financial integrity.
3. Merchant operational access & security monitoring.
4. Public SEO website availability (cacheable HTML with `Cache-Control: public, max-age=300, stale-while-revalidate=600` to minimize Worker invocations).
5. Merchant MCP read-only analytical requests (compact JSON, per-user rate limits, zero server-side LLM cost).
6. CMS publishing, marketing automation workflows, and market intelligence aggregation (lowest — deferred automatically if quota >= 90%).
