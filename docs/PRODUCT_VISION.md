# KarsaOS — Product Vision & Positioning

> **Jangan sekadar mencatat bisnis Anda. Pahami. Kendalikan. Lindungi. Kembangkan.**
> *Don't just record your business. Understand it. Control it. Protect it. Grow it.*

## 1. Independent Product Identity

**KarsaOS** is a completely independent, greenfield, Rust-first Business Operating System purpose-built for Indonesian Micro, Small, and Medium Enterprises (UMKM). It has zero shared code, schema, infrastructure, or branding with any prior POS product.

## 2. The Four Core Owner Questions

| Pillar | Indonesian Owner Question | KarsaOS Authoritative Capability |
|---|---|---|
| **Know Your Money** | Berapa omzet, HPP, laba kotor, biaya, dan posisi kas saya? | Double-entry financial ledger, preserved transaction cost (HPP) snapshots, separated cash-vs-revenue recognition, IDR fixed-point arithmetic. |
| **Control Your Business** | Berapa stok aktual, performa karyawan, dan performa cabang? | Append-only inventory movement ledger, multi-outlet consolidation, shift & cashier performance tracking, restock suggestions. |
| **Protect Your Business** | Ada transaksi mencurigakan, selisih kas, atau kebocoran stok? | Rule-based anomaly detection, tamper-evident audit trails, server-side RBAC, strict tenant isolation, bounded offline authorization. |
| **Grow Your Business** | Produk mana paling menguntungkan dan langkah apa yang diprioritaskan? | Deterministic Business Health Score, statistical demand forecasting, CRM/loyalty ledger, workflow automation, optional read-only AI consultant. |

## 3. Target Market & Initial Five Sectors

Primary market: Indonesian UMKM (default `id-ID`, currency `IDR`, timezone `Asia/Jakarta`; optional `en-US` and configurable reporting timezones).

1. **Food & Beverage** (Restoran, Kafe, Warung) — Dine-in/takeaway/delivery, tables, modifiers, recipes, KDS.
2. **Retail & Minimarket** — Fast barcode checkout, multi-unit selling, wholesale/retail pricing, batches/expiry, stock opname.
3. **Laundry** — Weight/item pricing, regular/express, QR garment tags, wash/dry/iron/ready workflow, deposits.
4. **Carwash & Auto Detailing** — Vehicle profiles, license plates, service bays, packages, before/after checklists, commissions.
5. **Barbershop & Salon** — Appointments, walk-in queue, stylist scheduling, commissions, repeat-customer retention.

All five sectors share a single portable Rust business core via declarative **Sector Configuration Profiles** (`SectorProfile`) that drive navigation, terminology, product/service types, workflows, metrics, and automation templates without forking transaction logic.

## 4. Non-Negotiable Architecture Commitments

- **AI-Optional by Design**: 100% of POS, inventory, accounting, reporting, and multi-device operations work without AI enabled.
- **Local-First & Offline-First**: Every cashier device stores catalog, cart, shift, and pending transactions locally (IndexedDB on Web/PWA; SQLite on Tauri/Local Hub) and never loses a committed sale when internet drops.
- **Authoritative Cloud Truth**: Server-side validation, idempotent acceptance, atomic D1 ledger writes, and strict multi-tenant isolation are never bypassed to save compute.
- **Free-First, Pay-As-You-Grow**: Engineered for Cloudflare Workers Free + SQLite Durable Objects + D1 + R2 free allowances during pilot, with zero-redesign scaling to Workers Paid and PostgreSQL migration readiness.
