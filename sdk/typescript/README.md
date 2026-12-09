# New System POS SDK untuk TypeScript

Jalankan `npm ci` dan `npm run build:sdk` dari root. Paket internal dapat dipasang melalui path `file:./sdk/typescript`. Atur `NEWSYSTEM_POS_TOKEN` pada proses server. `NEWSYSTEM_POS_BASE_URL` dapat diarahkan ke Worker lokal.

```ts
import { PosClient } from '@newsystem/pos-sdk';

const client = PosClient.fromEnvironment(process.env);
for await (const sale of client.iterateTransactions(25)) {
  console.log(sale.receipt_number, sale.grand_total_idr);
}
```

Opsi `fetch` dapat diinjeksi untuk pengujian transport. `ApiError` menyediakan status, kode, request ID dan nilai Retry-After ketika tersedia. `exchangeCode` dan `refreshToken` melakukan satu permintaan. [Panduan SDK workspace](../../docs/SDK_GUIDE.md)
