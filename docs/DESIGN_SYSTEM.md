# New System POS — UI/UX Design System

## 1. Visual Direction
Inspired by the precision and clarity of Stripe, Linear, and Square — tailored for high-speed Indonesian UMKM operations on touch tablets, low-end Android phones, and desktop monitors.

- **Palette (Light Mode default + Dark Mode ready)**:
  - Surface Primary: `#F8FAFC` (Slate 50) / Card: `#FFFFFF` with crisp `1px solid #E2E8F0` borders (no blurry neon gradients or visual noise).
  - Ink Primary: `#0F172A` (Slate 900) / Ink Secondary: `#475569` (Slate 600) — WCAG AA >= 7:1 contrast.
  - Brand Accent: **New System POS Indigo-Emerald** — Primary Action `#0F766E` (Teal 700, calm financial trust, high contrast with `#FFFFFF`), Hover `#115E59`.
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

## Bold Business OS untuk situs publik dan Naik Kelas

Palet publik memakai Growth Yellow `#FFC800`, Ink `#111111`, Paper `#FFFDF4`, Surface `#F7F6F0`, Secondary Text `#5B5B52`, Success `#0E7A4A` dan Alert `#E8321E`. Fraunces dipakai sebagai judul editorial dan Plus Jakarta Sans sebagai teks antarmuka. Font lokal memiliki fallback sistem. Pemisahan warna status kasir mengikuti konvensi aplikasi yang ada. Angka Rupiah menggunakan tabular numerals.

Beranda memakai tipografi besar, foto dokumenter, ruang kosong yang cukup, satu bidang gelap dan garis kuning di CTA utama. Menu, FAQ dan tautan bekerja dengan HTML awal. Transisi kecil pada tombol mengikuti preferensi reduced motion. Foto diri, hak cipta dan rincian font tercatat di [kredit aset](../apps/web/static/site/ASSETS.md).

## Beranda Growth sinematik

Komposisi mengikuti standar Bold Business OS dengan warna kertas hangat `#FFFAF0`, garis pemisah `#E8DECE`, hijau `#28513C`, dan aksen Growth Yellow `#FFC800`. Fraunces membentuk hierarki cerita. Plus Jakarta Sans dipakai pada kontrol, data, dan teks. Bentuk visual diorama berasal dari material kayu, kanopi, beton, keramik, dan logam. Perjalanan berlangsung melalui satu kedai dan berkembang menjadi kawasan.

Desktop memakai teks editorial di sebelah bidang 3D. Ponsel memakai bidang vertikal dan teks di bawahnya, dengan tautan bab yang bisa digeser. Kontrol memakai area sentuh sekitar 44 piksel, fokus terlihat, dan teks atau ikon mendampingi warna. Saat perender dimatikan, poster di setiap bab menggantikan bidang 3D. CTA akun tetap terlihat di kepala halaman. [Storyboard](STORYBOARD.md) · [Manifest aset](3D_ASSET_MANIFEST.md)
