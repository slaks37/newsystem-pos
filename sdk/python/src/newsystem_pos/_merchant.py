# Generated from contracts/openapi.yaml by sdk/python/generate_contract.py.

from __future__ import annotations

from typing import Any, Literal, Union

from . import models as m
from ._transport import ApiResponse, Transport, path_segment


class MerchantClient(Transport):
    """Methods generated from the merchant OpenAPI contract."""

    def get_growth_operations(self) -> ApiResponse[m.GrowthOperationsWorkspace]:
        'Baca target outlet, stok, dan tim'
        return self._request('GET', '/api/v1/growth/operations', authenticated=True)

    def verify_growth_operations(self) -> ApiResponse[m.GrowthOperationsWorkspace]:
        'Verifikasi dan simpan bukti target operasional'
        return self._request('POST', '/api/v1/growth/operations/verify', authenticated=True)

    def create_growth_operation_goal(self, body: m.CreateOperationGoal) -> ApiResponse[m.OperationGoal]:
        'Buat target operasional'
        return self._request('POST', '/api/v1/growth/operation-goals', body=body, authenticated=True)

    def archive_growth_operation_goal(self, id: str) -> ApiResponse[m.GrowthTargetArchive]:
        'Arsipkan target operasional'
        return self._request('POST', f'/api/v1/growth/operation-goals/{path_segment(id)}/archive', authenticated=True)

    def list_growth_outlets(self) -> ApiResponse[list[m.GrowthOutlet]]:
        'Baca outlet yang dikelola pemilik'
        return self._request('GET', '/api/v1/growth/outlets', authenticated=True)

    def create_growth_outlet(self, body: m.CreateGrowthOutlet) -> ApiResponse[m.GrowthOutlet]:
        'Buat outlet baru dan inisialisasi sinkronisasi'
        return self._request('POST', '/api/v1/growth/outlets', body=body, authenticated=True)

    def list_team_training_lessons(self) -> ApiResponse[list[m.TrainingLesson]]:
        'Baca materi dan soal kuis yang dapat diakses staf'
        return self._request('GET', '/api/v1/team-training/lessons', authenticated=True)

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
        tool: Literal['hpp', 'margin', 'bep', 'reorder', 'commission', 'cash-flow', 'cash-runway', 'revenue-target', 'daily-sales-target', 'outlet-expansion', 'capital-requirement'],
        body: Union[m.ProductCostInput, m.ProfitMarginInput, m.BreakEvenInput, m.ReorderPointInput, m.CommissionInput, m.CashFlowPlanInput, m.CashRunwayInput, m.RevenueTargetPlanInput, m.DailySalesTargetPlanInput, m.OutletExpansionPlanInput, m.CapitalRequirementPlanInput],
    ) -> ApiResponse[Union[m.ProductCostResult, m.ProfitMarginResult, m.BreakEvenResult, m.ReorderPointResult, m.CommissionResult, m.CashFlowPlanResult, m.CashRunwayResult, m.RevenueTargetPlanResult, m.DailySalesTargetPlanResult, m.OutletExpansionPlanResult, m.CapitalRequirementPlanResult]]:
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

    def list_purchases(
        self,
        *,
        before: Union[str, None] = None,
        sort: Union[Literal['due_on'], None] = None,
    ) -> ApiResponse[m.PurchasePage]:
        'Daftar pesanan pembelian cabang'
        return self._request('GET', '/api/v1/inventory/purchases', query={'before': before, 'sort': sort}, authenticated=True)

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

    def get_growth_profile(self) -> ApiResponse[m.GrowthProfile]:
        'Perkembangan pemilik usaha'
        return self._request('GET', '/api/v1/growth/profile', authenticated=True)

    def create_growth_target(self, body: m.CreateGrowthTarget) -> ApiResponse[m.GrowthTarget]:
        'Simpan target omzet bersih tunai'
        return self._request('POST', '/api/v1/growth/targets', body=body, authenticated=True)

    def archive_growth_target(self, id: str) -> ApiResponse[m.GrowthTargetArchive]:
        'Arsipkan target'
        return self._request('POST', f'/api/v1/growth/targets/{path_segment(id)}/archive', authenticated=True)

    def save_supplier_product_code(self, body: m.SupplierProductCode) -> ApiResponse[m.SupplierProductCode]:
        'Simpan padanan kode barang pemasok'
        return self._request('PUT', '/api/v1/inventory/supplier-product-codes', body=body, authenticated=True)

    def match_purchase_codes(self, body: m.MatchPurchaseCodes) -> ApiResponse[list[m.PurchaseCodeMatch]]:
        'Cari semua padanan aktif dari kode nota'
        return self._request('POST', '/api/v1/inventory/supplier-product-codes/match', body=body, authenticated=True)

    def list_customers(self, *, q: Union[str, None] = None, after: Union[str, None] = None) -> ApiResponse[m.CustomerPage]:
        'Cari pelanggan dan anggota cabang'
        return self._request('GET', '/api/v1/crm/customers', query={'q': q, 'after': after}, authenticated=True)

    def create_customer(self, body: m.SaveCustomer) -> ApiResponse[m.Customer]:
        'Tambah pelanggan dan keanggotaan opsional'
        return self._request('POST', '/api/v1/crm/customers', body=body, authenticated=True)

    def update_customer(self, id: str, body: m.SaveCustomer) -> ApiResponse[m.Customer]:
        'Perbarui kontak dan kode anggota memakai revisi'
        return self._request('PUT', f'/api/v1/crm/customers/{path_segment(id)}', body=body, authenticated=True)

    def list_customer_receivables(
        self,
        *,
        customer_id: Union[str, None] = None,
        after: Union[str, None] = None,
        status: Union[Literal['open', 'paid'], None] = None,
    ) -> ApiResponse[m.ReceivablePage]:
        'Daftar tagihan pelanggan menurut jatuh tempo'
        return self._request('GET', '/api/v1/crm/receivables', query={'customer_id': customer_id, 'after': after, 'status': status}, authenticated=True)

    def create_customer_receivable(self, body: m.CreateReceivable) -> ApiResponse[m.CustomerReceivable]:
        'Catat tagihan pelanggan di buku tagihan'
        return self._request('POST', '/api/v1/crm/receivables', body=body, authenticated=True)

    def mark_customer_receivable_paid(self, id: str) -> ApiResponse[m.CustomerReceivable]:
        'Tandai tagihan sudah dibayar penuh'
        return self._request('POST', f'/api/v1/crm/receivables/{path_segment(id)}/paid', authenticated=True)

    def get_published_score_method(self) -> ApiResponse[m.PublishedScoreMethod]:
        'Metode Growth Score aktif'
        return self._request('GET', '/api/v1/public/growth/score-method')

    def lookup_customer_membership(self, body: m.MembershipLookup) -> ApiResponse[m.CustomerMembership]:
        'Temukan anggota berdasarkan kode di cabang aktif'
        return self._request('POST', '/api/v1/crm/membership/lookup', body=body, authenticated=True)

    def get_growth_business_workspace(self) -> ApiResponse[m.GrowthBusinessWorkspace]:
        'Baca baseline, kondisi terkini, dan sasaran usaha'
        return self._request('GET', '/api/v1/growth/business', authenticated=True)

    def verify_growth_business(self) -> ApiResponse[m.GrowthBusinessWorkspace]:
        'Verifikasi progres dan catat hasil sasaran usaha'
        return self._request('POST', '/api/v1/growth/business/verify', authenticated=True)

    def save_growth_business_baseline(self, body: m.SaveBusinessBaseline) -> ApiResponse[m.BusinessBaseline]:
        'Simpan baseline awal yang terverifikasi dan konteks pemilik'
        return self._request('POST', '/api/v1/growth/baseline', body=body, authenticated=True)

    def get_growth_customer_retention(self) -> ApiResponse[m.CustomerRetention]:
        'Baca retensi 30 hari lengkap dengan pembanding dalam WIB'
        return self._request('GET', '/api/v1/growth/customer-retention', authenticated=True)

    def create_growth_outcome_goal(self, body: m.CreateOutcomeGoal) -> ApiResponse[m.OutcomeGoal]:
        'Buat sasaran laba operasional atau retensi pelanggan'
        return self._request('POST', '/api/v1/growth/outcome-goals', body=body, authenticated=True)

    def archive_growth_outcome_goal(self, id: str) -> ApiResponse[m.FinancialGoalArchive]:
        'Arsipkan sasaran laba atau retensi dan simpan hasil'
        return self._request('POST', f'/api/v1/growth/outcome-goals/{path_segment(id)}/archive', authenticated=True)

    def get_growth_progression(self) -> ApiResponse[m.GrowthProgression]:
        'Baca target keuangan, level, dan misi usaha'
        return self._request('GET', '/api/v1/growth/progression', authenticated=True)

    def verify_growth_progression(self) -> ApiResponse[m.GrowthProgression]:
        'Hitung ulang dan catat bukti progres'
        return self._request('POST', '/api/v1/growth/progression/refresh', authenticated=True)

    def create_financial_growth_goal(self, body: m.CreateFinancialGoal) -> ApiResponse[m.FinancialGoal]:
        'Simpan target margin kotor atau cadangan kas'
        return self._request('POST', '/api/v1/growth/financial-goals', body=body, authenticated=True)

    def archive_financial_growth_goal(self, id: str) -> ApiResponse[m.FinancialGoalArchive]:
        'Arsipkan target keuangan dan simpan riwayat'
        return self._request('POST', f'/api/v1/growth/financial-goals/{path_segment(id)}/archive', authenticated=True)

    def get_growth_score(self) -> ApiResponse[m.GrowthScoreProfile]:
        'Baca penilaian usaha dan riwayat sebagai pemilik'
        return self._request('GET', '/api/v1/growth/score', authenticated=True)

    def save_growth_score_snapshot(self) -> ApiResponse[m.GrowthScoreProfile]:
        'Simpan perubahan penilaian sebagai snapshot'
        return self._request('POST', '/api/v1/growth/score/snapshot', authenticated=True)

    def list_partnership_applications(self, *, before: Union[str, None] = None) -> ApiResponse[m.PartnershipWorkspace]:
        'Daftar pengajuan usaha dan status penerimaan'
        return self._request('GET', '/api/v1/partnership/applications', query={'before': before}, authenticated=True)

    def create_partnership_draft(self, body: m.SavePartnershipApplication) -> ApiResponse[m.PartnershipApplication]:
        'Buat draf pengajuan kemitraan'
        return self._request('POST', '/api/v1/partnership/applications', body=body, authenticated=True)

    def get_partnership_application(self, id: str) -> ApiResponse[m.PartnershipDetail]:
        'Baca pengajuan, riwayat, dan persetujuan usaha'
        return self._request('GET', f'/api/v1/partnership/applications/{path_segment(id)}', authenticated=True)

    def update_partnership_application(self, id: str, body: m.SavePartnershipApplication) -> ApiResponse[m.PartnershipApplication]:
        'Simpan perubahan draf atau lengkapi informasi'
        return self._request('PUT', f'/api/v1/partnership/applications/{path_segment(id)}', body=body, authenticated=True)

    def submit_partnership_application(self, id: str, body: m.PartnershipRevision) -> ApiResponse[m.PartnershipApplication]:
        'Kirim pengajuan untuk penelaahan'
        return self._request('POST', f'/api/v1/partnership/applications/{path_segment(id)}/submit', body=body, authenticated=True)

    def withdraw_partnership_application(self, id: str, body: m.PartnershipRevision) -> ApiResponse[m.PartnershipApplication]:
        'Tarik pengajuan dan cabut semua izin ringkasan'
        return self._request('POST', f'/api/v1/partnership/applications/{path_segment(id)}/withdraw', body=body, authenticated=True)

    def grant_partnership_consent(self, id: str, body: m.GrantPartnershipConsent) -> ApiResponse[m.PartnershipDetail]:
        'Setujui kategori ringkasan untuk peninjau kasus'
        return self._request('POST', f'/api/v1/partnership/applications/{path_segment(id)}/consent', body=body, authenticated=True)

    def revoke_partnership_consent(self, id: str, body: m.PartnershipRevoke) -> ApiResponse[m.PartnershipDetail]:
        'Cabut persetujuan berbagi ringkasan'
        return self._request('POST', f'/api/v1/partnership/applications/{path_segment(id)}/consent/revoke', body=body, authenticated=True)

    def get_drive_picker_config(self) -> ApiResponse[m.DrivePickerConfig]:
        'Baca konfigurasi browser Google Picker yang aktif'
        return self._request('GET', '/api/v1/public/catalog-drive/config')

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
