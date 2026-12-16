# New System POS — Financial & Inventory Engines

## 1. Double-Entry Financial Engine (`newsystem-pos-finance`)

Every accepted authoritative business event generates a balanced double-entry journal (`SUM(debit_idr) == SUM(credit_idr)`):

### Standard Chart of Accounts (Seeded Per Merchant)
| Code | Account Name (ID / EN) | Normal Side | Category |
|---|---|---|---|
| `1000` | Kas Outlet / Cash on Hand | Debit | Asset |
| `1100` | Bank & Settlement QRIS / Bank & Digital Settlement | Debit | Asset |
| `1200` | Persediaan Barang / Inventory Asset | Debit | Asset |
| `2000` | Utang Usaha / Accounts Payable | Credit | Liability |
| `2100` | Utang Pajak / Tax Payable | Credit | Liability |
| `3000` | Modal Pemilik / Owner Equity | Credit | Equity |
| `4000` | Pendapatan Penjualan / Sales Revenue | Credit | Revenue |
| `4100` | Retur & Diskon Penjualan / Sales Returns | Debit | Contra-Revenue |
| `5000` | Harga Pokok Penjualan (HPP) / Cost of Goods Sold | Debit | Expense |
| `5100` | Beban Operasional / Operating Expenses | Debit | Expense |
| `5200` | Selisih & Penyesuaian Stok / Inventory Adjustment | Debit | Expense |

### Cash Sale Posting Entry
For a cash sale with `net_revenue = R`, `tax = T`, `total_cash = R + T`, and historical snapshot `cogs = C`:
1. **Debit** `1000 Kas Outlet`: `R + T`
2. **Credit** `4000 Pendapatan Penjualan`: `R`
3. *(If `T > 0`)* **Credit** `2100 Utang Pajak`: `T`
4. *(If `C > 0`)* **Debit** `5000 HPP`: `C`
5. *(If `C > 0`)* **Credit** `1200 Persediaan Barang`: `C`

Proof: `Total Debit = (R + T) + C`, `Total Credit = R + T + C` -> Always balanced!

### Refund Reversal Posting Entry
Never mutates the original journal; posts a new linked compensating journal reversing cash, contra-revenue (`4100`), tax payable, HPP, and inventory asset.

## 2. Inventory Ledger Engine (`newsystem-pos-inventory`)

- Quantities are stored as integer **milli-units** (`1 unit = 1000`, `0.5 kg = 500`), eliminating IEEE-754 drift.
- Every stock mutation writes an immutable `inventory_movements` row (`OPENING`, `SALE_OUT`, `REFUND_IN`, `PURCHASE_IN`, `ADJUSTMENT`) alongside an atomic `inventory_balances` delta update inside the same D1 batch.
- Reconciliation query verifies `COALESCE(SUM(m.quantity_delta_milli), 0) = b.quantity_milli` for every SKU in the outlet.
- Historical unit cost (`unit_cost_idr`) is snapshotted onto `sales_transaction_items` at acceptance time so future purchase price changes never alter past gross profit.

## Perencanaan dan proyeksi Growth

Proyeksi Growth memakai cohort WIB dari penjualan tunai yang diterima, setelah retur dan di luar pajak. Laporan jurnal tetap dapat berbeda karena tanggal retur dan transaksi yang belum direkonsiliasi. Laba operasional memerlukan catatan biaya yang sesuai. [Growth Engine](GROWTH_ENGINE.md)

Kalkulator publik menjalankan skenario di Worker dengan aritmetika Rupiah bulat dan pembulatan terdokumentasi. Input perkiraan diproses untuk menghasilkan simulasi. Rekam struk, jurnal dan target merchant mengikuti jalur operasional masing-masing.
