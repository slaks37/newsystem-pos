# KarsaOS — UI/UX Design System

## 1. Visual Direction
Inspired by the precision and clarity of Stripe, Linear, and Square — tailored for high-speed Indonesian UMKM operations on touch tablets, low-end Android phones, and desktop monitors.

- **Palette (Light Mode default + Dark Mode ready)**:
  - Surface Primary: `#F8FAFC` (Slate 50) / Card: `#FFFFFF` with crisp `1px solid #E2E8F0` borders (no blurry neon gradients or visual noise).
  - Ink Primary: `#0F172A` (Slate 900) / Ink Secondary: `#475569` (Slate 600) — WCAG AA >= 7:1 contrast.
  - Brand Accent: **Karsa Indigo-Emerald** — Primary Action `#0F766E` (Teal 700, calm financial trust, high contrast with `#FFFFFF`), Hover `#115E59`.
  - Semantic Status (ALWAYS paired with explicit text + distinct icon, NEVER color-only):
    - Online / Confirmed: Emerald (`#059669`) + checkmark icon + `"Online"`
    - Local Hub (Phase 3): Indigo (`#4F46E5`) + hub icon + `"Local Hub"`
    - Offline: Amber (`#D97706`) + wifi-off icon + `"Offline"`
    - Syncing: Sky (`#0284C7`) + spinner icon + `"Menyinkronkan..."`
    - Pending Outbox: Orange (`#EA580C`) + clock icon + `"N menunggu sinkronisasi"`
    - Reconciliation Required / Error: Rose (`#DC2626`) + alert icon + `"Perlu Rekonsiliasi"`
- **Typography**: System geometric sans (`Inter`, `-apple-system`, `Segoe UI`, sans-serif) with `tabular-nums` (`font-variant-numeric: tabular-nums`) on **all** Rupiah (`Rp`) prices, quantities, and journal amounts so digits align cleanly.
- **Spacing & Ergonomics**: 4px base grid, >=44px touch targets on cashier product cards & checkout buttons, keyboard shortcuts (`/` search focus, `F2` checkout, `Esc` close modal).
- **Zero Fake UI**: Every button executes a real domain operation; no placeholder metrics; live indicators clearly show `Data Cloud Terkonfirmasi` vs `Estimasi Lokal (Offline)` and last sync timestamp in `Asia/Jakarta` (WIB).
