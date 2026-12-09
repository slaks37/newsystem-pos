# Generated from contracts/openapi.yaml by sdk/python/generate_contract.py.

from __future__ import annotations

from typing import Any, Literal, Union

from . import models as m
from ._transport import ApiResponse, Transport, path_segment


class MerchantClient(Transport):
    """Methods generated from the merchant OpenAPI contract."""

    def get_health(self) -> ApiResponse[m.Health]:
        'Periksa layanan dan D1'
        return self._request('GET', '/api/v1/health')

    def get_api_contract(self) -> ApiResponse[dict[str, Any]]:
        'Ambil kontrak versi ini'
        return self._request('GET', '/api/v1/openapi.json')

    def register_merchant(self, body: m.RegisterMerchantRequest) -> ApiResponse[m.AuthContextDto]:
        'Daftarkan usaha dan cabang awal'
        return self._request('POST', '/api/v1/auth/register', body=body)

    def login_merchant(self, body: m.LoginRequest) -> ApiResponse[m.AuthContextDto]:
        'Masuk ke aplikasi usaha'
        return self._request('POST', '/api/v1/auth/login', body=body)

    def get_merchant_session(self) -> ApiResponse[m.MerchantSession]:
        'Baca lingkup sesi usaha'
        return self._request('GET', '/api/v1/auth/me', authenticated=True)

    def pair_staff_device(self, body: m.CreateStaffDeviceRequest) -> ApiResponse[m.AuthContextDto]:
        'Daftarkan staf dan perangkat'
        return self._request('POST', '/api/v1/auth/devices/pair', body=body, authenticated=True)

    def update_merchant_data_preferences(self, body: m.DataPreferencesRequest) -> ApiResponse[m.DataPreferencesResponse]:
        'Perbarui persetujuan analitik dan AI'
        return self._request('PUT', '/api/v1/merchants/data-preferences', body=body, authenticated=True)

    def get_sector_benchmark(self) -> ApiResponse[m.SectorBenchmarkResult]:
        'Baca tolok ukur agregat sektor'
        return self._request('GET', '/api/v1/reports/benchmark', authenticated=True)

    def list_products(self) -> ApiResponse[m.CatalogResponse]:
        'Daftar produk aktif pada satu cabang'
        return self._request('GET', '/api/v1/catalog/products', authenticated=True)

    def create_product(self, body: m.CreateProductRequest) -> ApiResponse[m.CreateProductResponse]:
        'Buat barang dengan stok awal'
        return self._request('POST', '/api/v1/catalog/products', body=body, authenticated=True, idempotent=True)

    def adjust_stock(self, body: m.StockAdjustmentRequest) -> ApiResponse[m.StockAdjustmentResponse]:
        'Catat penyesuaian stok'
        return self._request('POST', '/api/v1/inventory/adjust', body=body, authenticated=True, idempotent=True)

    def get_stock_movements(self) -> ApiResponse[m.InventoryLedger]:
        'Ambil sampai 100 mutasi stok terakhir'
        return self._request('GET', '/api/v1/inventory/ledger', authenticated=True)

    def get_inventory_summary(self) -> ApiResponse[m.InventorySummary]:
        'Ringkas stok aktif, menipis dan negatif'
        return self._request('GET', '/api/v1/inventory/summary', authenticated=True)

    def get_product_stock(self, product_id: str) -> ApiResponse[m.ProductStockSnapshot]:
        'Ambil saldo stok barang di cabang'
        return self._request('GET', f'/api/v1/inventory/products/{path_segment(product_id)}', authenticated=True)

    def commit_cash_sale(self, body: m.PushCashSaleCommand) -> ApiResponse[m.PushSaleResponse]:
        'Simpan transaksi tunai'
        return self._request('POST', '/api/v1/sync/push', body=body, authenticated=True, idempotent=True)

    def pull_sync_events(self, *, after_seq: Union[int, None] = None, limit: Union[int, None] = None) -> ApiResponse[m.SyncPullResponse]:
        'Baca event outlet yang sudah tercatat permanen'
        return self._request('GET', '/api/v1/sync/pull', query={'after_seq': after_seq, 'limit': limit}, authenticated=True)

    def list_transactions(
        self,
        *,
        before_seq: Union[int, None] = None,
        limit: Union[int, None] = None,
    ) -> ApiResponse[m.SalesPage]:
        'Daftar transaksi cabang yang sudah tersimpan di cloud'
        return self._request('GET', '/api/v1/sales', query={'before_seq': before_seq, 'limit': limit}, authenticated=True)

    def get_transaction_details(self, sale_id: str) -> ApiResponse[m.SaleTransactionDto]:
        'Baca transaksi dan barang pada struk di cabang'
        return self._request('GET', f'/api/v1/sales/{path_segment(sale_id)}', authenticated=True)

    def refund_sale(self, sale_id: str, body: m.RefundSaleRequest) -> ApiResponse[m.RefundSaleResponse]:
        'Retur penuh transaksi tunai'
        return self._request('POST', f'/api/v1/sales/{path_segment(sale_id)}/refund', body=body, authenticated=True, idempotent=True)

    def get_sales_summary(self) -> ApiResponse[m.FinancialReportSummaryDto]:
        'Ringkasan penjualan dan laba tercatat untuk cabang'
        return self._request('GET', '/api/v1/reports/summary', authenticated=True)

    def list_financial_journals(self) -> ApiResponse[m.FinancialJournals]:
        'Ambil jurnal terbaru di cabang'
        return self._request('GET', '/api/v1/finance/journals', authenticated=True)

    def submit_lesson_quiz(self, lesson_id: str, body: m.QuizSubmission) -> ApiResponse[m.QuizResult]:
        'Kirim jawaban kuis'
        return self._request('POST', f'/api/v1/learning/lessons/{path_segment(lesson_id)}/quiz', body=body, authenticated=True)

    def list_integration_apps(self) -> ApiResponse[m.IntegrationApps]:
        'Lihat sampai 100 aplikasi untuk cabang'
        return self._request('GET', '/api/v1/integrations/apps', authenticated=True)

    def register_integration_app(self, body: m.RegisterIntegrationApp) -> ApiResponse[m.IntegrationApp]:
        'Daftarkan aplikasi untuk cabang'
        return self._request('POST', '/api/v1/integrations/apps', body=body, authenticated=True)

    def revoke_integration_app(self, app_id: str) -> ApiResponse[m.Revoked]:
        'Cabut aplikasi dan semua aksesnya'
        return self._request('POST', f'/api/v1/integrations/apps/{path_segment(app_id)}/revoke', authenticated=True)

    def authorize_integration(self, body: m.IntegrationAuthorizationRequest) -> ApiResponse[m.IntegrationAuthorizationResult]:
        'Setujui izin melalui sesi pengelola usaha'
        return self._request('POST', '/api/v1/integrations/oauth/authorize', body=body, authenticated=True)

    def exchange_integration_token(self, body: m.IntegrationTokenRequest) -> ApiResponse[m.IntegrationTokenResponse]:
        'Tukar kode PKCE atau putar token penyegaran'
        return self._request('POST', '/api/v1/integrations/oauth/token', body=body, form=True)

    def list_integration_connections(self) -> ApiResponse[m.IntegrationConnections]:
        'Riwayat koneksi cabang sampai 100 koneksi terbaru'
        return self._request('GET', '/api/v1/integrations/connections', authenticated=True)

    def revoke_integration_connection(self, connection_id: str) -> ApiResponse[m.Revoked]:
        'Putuskan satu koneksi aplikasi'
        return self._request('POST', f'/api/v1/integrations/connections/{path_segment(connection_id)}/revoke', authenticated=True)

    def run_business_calculator(
        self,
        tool: Literal['hpp', 'margin', 'bep', 'reorder', 'commission'],
        body: Union[m.ProductCostInput, m.ProfitMarginInput, m.BreakEvenInput, m.ReorderPointInput, m.CommissionInput],
    ) -> ApiResponse[Union[m.ProductCostResult, m.ProfitMarginResult, m.BreakEvenResult, m.ReorderPointResult, m.CommissionResult]]:
        'Jalankan kalkulator deterministik'
        return self._request('POST', f'/api/v1/public/tools/{path_segment(tool)}', body=body)

    def download_business_template(
        self,
        slug: Literal['daily-sales', 'stock-opname', 'product-hpp', 'cash-flow'],
    ) -> ApiResponse[str]:
        'Unduh templat CSV usaha'
        return self._request('GET', f'/api/v1/public/templates/{path_segment(slug)}', text=True)

    def get_integration_app(self, app_id: str) -> ApiResponse[m.IntegrationApp]:
        'Baca aplikasi aktif untuk persetujuan pengelola'
        return self._request('GET', f'/api/v1/integrations/apps/{path_segment(app_id)}', authenticated=True)

    def register_webhook(self, body: m.WebhookRegistration) -> ApiResponse[m.WebhookRegistered]:
        'Daftarkan penerima webhook'
        return self._request('POST', '/api/v1/webhooks', body=body, authenticated=True)

    def verify_webhook(self, webhook_id: str) -> ApiResponse[m.WebhookVerified]:
        'Verifikasi penerima webhook'
        return self._request('POST', f'/api/v1/webhooks/{path_segment(webhook_id)}/verify', authenticated=True)

    def rotate_webhook_secret(self, webhook_id: str) -> ApiResponse[m.WebhookRotated]:
        'Ganti kunci tanda tangan webhook'
        return self._request('POST', f'/api/v1/webhooks/{path_segment(webhook_id)}/rotate', authenticated=True)

    def disable_webhook(self, webhook_id: str) -> ApiResponse[m.WebhookDisabled]:
        'Hentikan pengiriman webhook'
        return self._request('POST', f'/api/v1/webhooks/{path_segment(webhook_id)}/disable', authenticated=True)

    def get_webhook_history(self, webhook_id: str) -> ApiResponse[m.WebhookHistory]:
        'Baca riwayat webhook cabang'
        return self._request('GET', f'/api/v1/webhooks/{path_segment(webhook_id)}/history', authenticated=True)

    def retry_webhook_delivery(self, webhook_id: str, delivery_id: str) -> ApiResponse[m.WebhookRetryQueued]:
        'Antrekan kembali pengiriman gagal permanen'
        return self._request('POST', f'/api/v1/webhooks/{path_segment(webhook_id)}/deliveries/{path_segment(delivery_id)}/retry', authenticated=True)

    def list_cashier_shifts(self, *, before: Union[str, None] = None) -> ApiResponse[m.CashierShiftList]:
        'Daftar shift kasir sesuai cakupan peran cabang'
        return self._request('GET', '/api/v1/cashier/shifts', query={'before': before}, authenticated=True)

    def open_cashier_shift(self, body: m.OpenCashierShift) -> ApiResponse[m.CashierShift]:
        'Buka shift dengan saldo awal'
        return self._request('POST', '/api/v1/cashier/shifts', body=body, authenticated=True, idempotent=True)

    def get_cashier_shift(self, shift_id: str, *, before: Union[str, None] = None) -> ApiResponse[m.CashierShiftDetail]:
        'Baca laporan kas dan riwayat shift'
        return self._request('GET', f'/api/v1/cashier/shifts/{path_segment(shift_id)}', query={'before': before}, authenticated=True)

    def record_cashier_movement(self, shift_id: str, body: m.RecordCashierMovement) -> ApiResponse[m.CashierShift]:
        'Catat setoran atau penarikan antara laci dan kas cadangan'
        return self._request('POST', f'/api/v1/cashier/shifts/{path_segment(shift_id)}/movements', body=body, authenticated=True, idempotent=True)

    def close_cashier_shift(self, shift_id: str, body: m.CloseCashierShift) -> ApiResponse[m.CashierShift]:
        'Hitung dan tutup shift dengan salah satu status rekonsiliasi'
        return self._request('POST', f'/api/v1/cashier/shifts/{path_segment(shift_id)}/close', body=body, authenticated=True, idempotent=True)

    def approve_cashier_shift(self, shift_id: str, body: m.ApproveCashierShift) -> ApiResponse[m.CashierShift]:
        'Setujui selisih shift kasir oleh petugas yang berbeda'
        return self._request('POST', f'/api/v1/cashier/shifts/{path_segment(shift_id)}/approve', body=body, authenticated=True, idempotent=True)

    def list_stocktakes(self, *, before: Union[str, None] = None) -> ApiResponse[m.StocktakePage]:
        'Daftar opname cabang'
        return self._request('GET', '/api/v1/inventory/stocktakes', query={'before': before}, authenticated=True)

    def start_stocktake(self, body: m.StartStocktake) -> ApiResponse[m.Stocktake]:
        'Mulai opname dengan snapshot saldo, biaya dan produk'
        return self._request('POST', '/api/v1/inventory/stocktakes', body=body, authenticated=True, idempotent=True)

    def get_stocktake(self, id: str) -> ApiResponse[m.Stocktake]:
        'Baca hitung fisik dan selisih opname'
        return self._request('GET', f'/api/v1/inventory/stocktakes/{path_segment(id)}', authenticated=True)

    def save_stocktake(self, id: str, body: m.SaveStocktake) -> ApiResponse[m.Stocktake]:
        'Simpan hitung fisik pada revisi yang ditinjau'
        return self._request('POST', f'/api/v1/inventory/stocktakes/{path_segment(id)}/counts', body=body, authenticated=True, idempotent=True)

    def apply_stocktake(self, id: str, body: m.FinalizeStocktake) -> ApiResponse[m.Stocktake]:
        'Terapkan hasil hitung ke saldo dan jurnal secara atomik'
        return self._request('POST', f'/api/v1/inventory/stocktakes/{path_segment(id)}/apply', body=body, authenticated=True, idempotent=True)

    def cancel_stocktake(self, id: str, body: m.FinalizeStocktake) -> ApiResponse[m.Stocktake]:
        'Batalkan opname sambil mempertahankan riwayat'
        return self._request('POST', f'/api/v1/inventory/stocktakes/{path_segment(id)}/cancel', body=body, authenticated=True, idempotent=True)

    def list_suppliers(
        self,
        *,
        after_code: Union[str, None] = None,
        q: Union[str, None] = None,
        status: Union[Literal['all', 'active', 'archived'], None] = None,
    ) -> ApiResponse[m.SupplierPage]:
        'Cari pemasok per cabang'
        return self._request('GET', '/api/v1/inventory/suppliers', query={'after_code': after_code, 'q': q, 'status': status}, authenticated=True)

    def create_supplier(self, body: m.CreateSupplier) -> ApiResponse[m.Supplier]:
        'Catat kode unik dan kontak pemasok'
        return self._request('POST', '/api/v1/inventory/suppliers', body=body, authenticated=True, idempotent=True)

    def get_supplier(self, id: str) -> ApiResponse[m.Supplier]:
        'Baca detail pemasok'
        return self._request('GET', f'/api/v1/inventory/suppliers/{path_segment(id)}', authenticated=True)

    def update_supplier(self, id: str, body: m.UpdateSupplier) -> ApiResponse[m.Supplier]:
        'Perbarui kontak dan status arsip dengan revisi'
        return self._request('PUT', f'/api/v1/inventory/suppliers/{path_segment(id)}', body=body, authenticated=True, idempotent=True)

    def list_purchases(self, *, before: Union[str, None] = None) -> ApiResponse[m.PurchasePage]:
        'Daftar pesanan pembelian cabang'
        return self._request('GET', '/api/v1/inventory/purchases', query={'before': before}, authenticated=True)

    def create_purchase(self, body: m.CreatePurchase) -> ApiResponse[m.PurchaseOrder]:
        'Buat draf pesanan pembelian'
        return self._request('POST', '/api/v1/inventory/purchases', body=body, authenticated=True, idempotent=True)

    def get_purchase(self, id: str) -> ApiResponse[m.PurchaseOrder]:
        'Baca pesanan pembelian'
        return self._request('GET', f'/api/v1/inventory/purchases/{path_segment(id)}', authenticated=True)

    def approve_purchase(self, id: str, body: m.UpdatePurchaseStatus) -> ApiResponse[m.PurchaseOrder]:
        'Setujui pesanan pembelian'
        return self._request('POST', f'/api/v1/inventory/purchases/{path_segment(id)}/approve', body=body, authenticated=True, idempotent=True)

    def cancel_purchase(self, id: str, body: m.UpdatePurchaseStatus) -> ApiResponse[m.PurchaseOrder]:
        'Batalkan pesanan pembelian'
        return self._request('POST', f'/api/v1/inventory/purchases/{path_segment(id)}/cancel', body=body, authenticated=True, idempotent=True)

    def receive_purchase(self, id: str, body: m.ReceivePurchase) -> ApiResponse[m.PurchaseOrder]:
        'Terima semua barang pada pesanan pembelian'
        return self._request('POST', f'/api/v1/inventory/purchases/{path_segment(id)}/receive', body=body, authenticated=True, idempotent=True)

    def list_expenses(self, *, before: Union[str, None] = None) -> ApiResponse[m.ExpensePage]:
        'Daftar biaya operasional cabang'
        return self._request('GET', '/api/v1/finance/expenses', query={'before': before}, authenticated=True)

    def create_expense(self, body: m.CreateExpense) -> ApiResponse[m.ExpenseEntry]:
        'Catat biaya operasional'
        return self._request('POST', '/api/v1/finance/expenses', body=body, authenticated=True, idempotent=True)

    def get_expense(self, id: str) -> ApiResponse[m.ExpenseEntry]:
        'Baca detail biaya operasional'
        return self._request('GET', f'/api/v1/finance/expenses/{path_segment(id)}', authenticated=True)

    def reverse_expense(self, id: str, body: m.ReverseExpense) -> ApiResponse[m.ExpenseEntry]:
        'Catat jurnal pembalik biaya'
        return self._request('POST', f'/api/v1/finance/expenses/{path_segment(id)}/reverse', body=body, authenticated=True, idempotent=True)

    def get_period_finance(self, *, from_: str, through: str) -> ApiResponse[m.PeriodFinanceSummary]:
        'Ringkasan jurnal pada periode WIB'
        return self._request('GET', '/api/v1/finance/period-summary', query={'from': from_, 'through': through}, authenticated=True)

    def list_supplier_payables(self, *, before: Union[str, None] = None) -> ApiResponse[m.SupplierPayablePage]:
        'Daftar utang atas penerimaan pembelian'
        return self._request('GET', '/api/v1/finance/supplier-payables', query={'before': before}, authenticated=True)

    def get_supplier_payable(self, id: str, *, before: Union[str, None] = None) -> ApiResponse[m.SupplierPayableDetail]:
        'Baca saldo utang serta riwayat pembayaran'
        return self._request('GET', f'/api/v1/finance/supplier-payables/{path_segment(id)}', query={'before': before}, authenticated=True)

    def record_supplier_payment(self, id: str, body: m.RecordSupplierPayment) -> ApiResponse[m.SupplierPayableDetail]:
        'Catat pembayaran bank pemasok yang sudah dilakukan'
        return self._request('POST', f'/api/v1/finance/supplier-payables/{path_segment(id)}/payments', body=body, authenticated=True, idempotent=True)

    def reverse_supplier_payment(self, id: str, payment_id: str, body: m.ReverseSupplierPayment) -> ApiResponse[m.SupplierPayableDetail]:
        'Catat jurnal pembalik pembayaran pemasok'
        return self._request('POST', f'/api/v1/finance/supplier-payables/{path_segment(id)}/payments/{path_segment(payment_id)}/reverse', body=body, authenticated=True, idempotent=True)
