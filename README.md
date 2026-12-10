# New System POS

Aplikasi kasir dan pencatatan usaha Indonesia. Kasir menyimpan transaksi secara lokal di IndexedDB. Worker Rust menyinkronkan transaksi dan stok ke D1, mencatat jurnal, serta mengirim pembaruan antar perangkat pada satu cabang.

## Pengembangan lokal

```bash
npm ci
npm run test:rust
npm run build
npm run db:migrate:local
npm run dev
```

Buka `http://127.0.0.1:8797/app`. Untuk suite penerimaan lengkap jalankan `npm run test:p0` setelah build. Suite menyiapkan D1 lokal terisolasi dengan data uji dan secret bootstrap sementara. Gunakan `CHROME_PATH` bila Chrome tidak terpasang di lokasi standar macOS.

## Dokumentasi

- [Master Implementation Plan](docs/MASTER_IMPLEMENTATION_PLAN.md), [Growth Engine](docs/GROWTH_ENGINE.md) dan [model produk gratis](docs/PRODUCT_VISION.md)

- [Audit repository](docs/REPOSITORY_AUDIT.md) dan [matriks fitur EPOS](docs/EPOS_FEATURE_PARITY.md)
- [Remediasi keamanan](docs/SECURITY_REMEDIATION.md) dan [Pusat Kendali Platform](docs/PLATFORM_ADMIN.md)
- [Kontrak OpenAPI](contracts/openapi.yaml), [gateway integrasi](docs/INTEGRATION_ARCHITECTURE.md) dan [SDK](docs/SDK_GUIDE.md)
- [Arsitektur](docs/ARCHITECTURE.md), [sinkronisasi](docs/REALTIME_SYNC.md) dan [arsitektur offline](docs/OFFLINE_ARCHITECTURE.md)
- [Bukti pengujian](docs/TEST_EVIDENCE.md), [roadmap](docs/UPDATED_ROADMAP.md) dan [keterbatasan](docs/KNOWN_LIMITATIONS.md)
