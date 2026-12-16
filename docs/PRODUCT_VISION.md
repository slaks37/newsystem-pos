# New System POS · Visi Produk

> **Start Small. Grow Big. Grow Together.**

## Model produk

New System POS membantu pengusaha Indonesia menjalankan usaha, memahami hasil keuangan dan memilih langkah pertumbuhan yang bisa diukur. POS dan pengelolaan usaha inti gratis di setiap tahap. Pertumbuhan mencakup profitabilitas, ketahanan kas, kualitas operasional, pelanggan dan tata kelola.

Kemitraan bersifat sukarela. Pemilik mempertahankan kepemilikan, mengendalikan akses tambahan, dan tetap dapat memakai POS gratis sesuai ketentuan layanan. Peluang kemitraan dan investasi merupakan arah jangka panjang dengan persetujuan dan penilaian profesional.

Nama New System POS tetap dipakai sebagai identitas internal pada crate dan riwayat teknis. Status setiap fitur mengikuti pelacak implementasi. [Master Implementation Plan](MASTER_IMPLEMENTATION_PLAN.md)

## 2. The Four Core Owner Questions

| Pillar | Indonesian Owner Question | Kemampuan dan arah pengembangan |
|---|---|---|
| **Know Your Money** | Berapa omzet, HPP, laba kotor, biaya, dan posisi kas saya? | Double-entry financial ledger, preserved transaction cost (HPP) snapshots, separated cash-vs-revenue recognition, IDR fixed-point arithmetic. |
| **Control Your Business** | Berapa stok aktual, performa karyawan, dan performa cabang? | Append-only inventory movement ledger, shift kasir, pencatatan stok dan akses per outlet. Konsolidasi dan pengaturan cabang lanjutan masih dikembangkan. |
| **Protect Your Business** | Ada transaksi mencurigakan, selisih kas, atau kebocoran stok? | Rule-based anomaly detection, tamper-evident audit trails, server-side RBAC, strict tenant isolation, bounded offline authorization. |
| **Grow Your Business** | Produk mana paling menguntungkan dan langkah apa yang diprioritaskan? | Penjualan terkonfirmasi, target omzet, langkah pertama dan Academy. Skor menyeluruh dan rekomendasi yang lebih lengkap masih dikembangkan. |

## 3. Target Market & Five Sector Roadmaps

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
- **Free POS**. Cloudflare Workers, SQLite Durable Objects dan D1 dipakai secara hemat. Pantau kuota selama pilot. Biaya layanan pihak ketiga opsional dijelaskan sesuai penyedianya.
