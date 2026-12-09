# Generated from contracts/openapi.yaml by sdk/python/generate_contract.py.

from typing import Any, Literal, NotRequired, TypedDict, Union

MoneyIdr = int

QuantityMilli = int

RegisterMerchantRequest = TypedDict('RegisterMerchantRequest', {
    'merchant_name': str,
    'outlet_name': str,
    'sector': 'SectorCode',
    'owner_name': str,
    'email': str,
    'password': str,
    'device_name': str,
    'timezone': NotRequired[str],
})

LoginRequest = TypedDict('LoginRequest', {
    'email': str,
    'password': str,
    'device_name': str,
})

CreateStaffDeviceRequest = TypedDict('CreateStaffDeviceRequest', {
    'name': str,
    'email': str,
    'password': str,
    'role': 'Role',
    'device_name': str,
})

AuthContextDto = TypedDict('AuthContextDto', {
    'token': str,
    'expires_at': str,
    'offline_valid_until': str,
    'merchant_id': str,
    'merchant_name': str,
    'outlet_id': str,
    'outlet_name': str,
    'sector': 'SectorCode',
    'currency': str,
    'timezone': str,
    'user_id': str,
    'user_name': str,
    'role': 'Role',
    'device_id': str,
    'device_name': str,
    'latest_outlet_seq': int,
})

ProductDto = TypedDict('ProductDto', {
    'id': str,
    'merchant_id': str,
    'outlet_id': str,
    'sku': str,
    'barcode': Union[str, None],
    'name': str,
    'category': str,
    'unit': str,
    'price_idr': 'MoneyIdr',
    'cost_idr': 'MoneyIdr',
    'stock_milli': 'QuantityMilli',
    'min_stock_milli': 'QuantityMilli',
    'active': bool,
    'version': int,
    'updated_at': str,
})

CreateProductRequest = TypedDict('CreateProductRequest', {
    'idempotency_key': str,
    'sku': str,
    'barcode': NotRequired[Union[str, None]],
    'name': str,
    'category': str,
    'unit': str,
    'price_idr': 'MoneyIdr',
    'cost_idr': 'MoneyIdr',
    'opening_stock_milli': 'QuantityMilli',
    'min_stock_milli': 'QuantityMilli',
})

StockAdjustmentRequest = TypedDict('StockAdjustmentRequest', {
    'idempotency_key': str,
    'product_id': str,
    'delta_milli': 'QuantityMilli',
    'reason': str,
    'unit_cost_idr': NotRequired[Union['MoneyIdr', None]],
})

CatalogResponse = TypedDict('CatalogResponse', {
    'merchant_id': str,
    'outlet_id': str,
    'latest_outlet_seq': int,
    'server_time': str,
    'products': list['ProductDto'],
})

SaleLineInputDto = TypedDict('SaleLineInputDto', {
    'product_id': str,
    'quantity_milli': 'QuantityMilli',
    'discount_idr': NotRequired['MoneyIdr'],
    'custom_unit_price_idr': NotRequired[Union['MoneyIdr', None]],
})

PushCashSaleCommand = TypedDict('PushCashSaleCommand', {
    'transaction_id': str,
    'idempotency_key': str,
    'client_created_at': str,
    'was_offline': bool,
    'items': list['SaleLineInputDto'],
    'order_discount_idr': 'MoneyIdr',
    'tax_bps': int,
    'cash_tendered_idr': 'MoneyIdr',
    'note': NotRequired[Union[str, None]],
    'cashier_shift_id': NotRequired[str],
    'held_cart_id': NotRequired[Union[str, None]],
    'bank_tender': NotRequired[Union['BankTender', None]],
})

SaleItemReceiptDto = TypedDict('SaleItemReceiptDto', {
    'product_id': str,
    'sku': str,
    'name': str,
    'unit': str,
    'quantity_milli': 'QuantityMilli',
    'unit_price_idr': 'MoneyIdr',
    'unit_cost_idr': 'MoneyIdr',
    'discount_idr': 'MoneyIdr',
    'line_total_idr': 'MoneyIdr',
    'line_cogs_idr': 'MoneyIdr',
})

SaleTransactionDto = TypedDict('SaleTransactionDto', {
    'id': str,
    'receipt_number': str,
    'merchant_id': str,
    'outlet_id': str,
    'device_id': str,
    'cashier_user_id': str,
    'idempotency_key': str,
    'status': str,
    'sync_state': 'OfflineTxState',
    'payment_method': 'PaymentMethod',
    'payment_verification': 'PaymentVerificationState',
    'subtotal_idr': 'MoneyIdr',
    'discount_idr': 'MoneyIdr',
    'tax_idr': 'MoneyIdr',
    'grand_total_idr': 'MoneyIdr',
    'total_cogs_idr': 'MoneyIdr',
    'gross_profit_idr': 'MoneyIdr',
    'cash_tendered_idr': 'MoneyIdr',
    'change_idr': 'MoneyIdr',
    'was_offline': bool,
    'reconciliation_required': bool,
    'note': Union[str, None],
    'client_created_at': str,
    'accepted_at': str,
    'outlet_seq': int,
    'items': list['SaleItemReceiptDto'],
    'held_cart_id': NotRequired[Union[str, None]],
    'bank_tender': NotRequired[Union['BankTender', None]],
    'bank_refund_reference': NotRequired[Union[str, None]],
})

PushSaleResponse = TypedDict('PushSaleResponse', {
    'deduplicated': bool,
    'transaction': 'SaleTransactionDto',
    'updated_stock': list['ProductStockSnapshot'],
    'journal_entry_id': str,
    'outlet_seq': int,
})

ProductStockSnapshot = TypedDict('ProductStockSnapshot', {
    'product_id': str,
    'stock_milli': 'QuantityMilli',
    'reconciliation_required': bool,
})

RefundSaleRequest = TypedDict('RefundSaleRequest', {
    'idempotency_key': str,
    'reason': str,
    'bank_refund_reference': NotRequired[Union[str, None]],
})

RefundSaleResponse = TypedDict('RefundSaleResponse', {
    'deduplicated': bool,
    'original_transaction_id': str,
    'refund_journal_entry_id': str,
    'refunded_amount_idr': 'MoneyIdr',
    'restored_stock': list['ProductStockSnapshot'],
    'outlet_seq': int,
    'bank_refund_reference': NotRequired[Union[str, None]],
})

SyncEventEnvelope = TypedDict('SyncEventEnvelope', {
    'event_id': str,
    'outlet_seq': int,
    'merchant_id': str,
    'outlet_id': str,
    'device_id': str,
    'actor_id': str,
    'event_type': str,
    'schema_version': int,
    'entity_id': str,
    'entity_version': int,
    'client_timestamp': str,
    'accepted_at': str,
    'idempotency_key': str,
    'payload': Any,
})

SyncPullResponse = TypedDict('SyncPullResponse', {
    'merchant_id': str,
    'outlet_id': str,
    'after_seq': int,
    'latest_outlet_seq': int,
    'events': list['SyncEventEnvelope'],
})

AccountBalanceDto = TypedDict('AccountBalanceDto', {
    'code': str,
    'name': str,
    'category': str,
    'debit_total_idr': 'MoneyIdr',
    'credit_total_idr': 'MoneyIdr',
    'net_balance_idr': 'MoneyIdr',
})

FinancialReportSummaryDto = TypedDict('FinancialReportSummaryDto', {
    'merchant_id': str,
    'outlet_id': str,
    'generated_at': str,
    'latest_outlet_seq': int,
    'sales_count': int,
    'refunded_count': int,
    'gross_sales_idr': 'MoneyIdr',
    'returns_idr': 'MoneyIdr',
    'net_revenue_idr': 'MoneyIdr',
    'total_cogs_idr': 'MoneyIdr',
    'gross_profit_idr': 'MoneyIdr',
    'tax_collected_idr': 'MoneyIdr',
    'cash_balance_idr': 'MoneyIdr',
    'inventory_value_idr': 'MoneyIdr',
    'trial_balance_debit_idr': 'MoneyIdr',
    'trial_balance_credit_idr': 'MoneyIdr',
    'trial_balance_balanced': bool,
    'inventory_ledger_reconciled': bool,
    'inventory_discrepancy_count': int,
    'pending_reconciliation_sales': int,
    'accounts': list['AccountBalanceDto'],
})

InventoryMovementDto = TypedDict('InventoryMovementDto', {
    'id': str,
    'product_id': str,
    'sku': str,
    'product_name': str,
    'movement_type': str,
    'quantity_delta_milli': 'QuantityMilli',
    'unit_cost_idr': 'MoneyIdr',
    'reference_id': str,
    'note': Union[str, None],
    'created_at': str,
})

JournalLineDto = TypedDict('JournalLineDto', {
    'account_code': str,
    'account_name': str,
    'debit_idr': 'MoneyIdr',
    'credit_idr': 'MoneyIdr',
})

JournalEntryDto = TypedDict('JournalEntryDto', {
    'id': str,
    'entry_type': str,
    'reference_id': str,
    'description': str,
    'total_debit_idr': 'MoneyIdr',
    'total_credit_idr': 'MoneyIdr',
    'created_at': str,
    'lines': list['JournalLineDto'],
})

ApiErrorBody = TypedDict('ApiErrorBody', {
    'code': str,
    'message': str,
    'details': NotRequired[Union[Any, None]],
})

ProductCostInput = TypedDict('ProductCostInput', {
    'material_cost_idr': 'MoneyIdr',
    'packaging_cost_idr': 'MoneyIdr',
    'direct_labor_idr': 'MoneyIdr',
    'overhead_idr': 'MoneyIdr',
    'yield_units': int,
    'target_margin_pct': int,
})

ProductCostResult = TypedDict('ProductCostResult', {
    'total_batch_cost_idr': 'MoneyIdr',
    'hpp_per_unit_idr': 'MoneyIdr',
    'recommended_selling_price_idr': 'MoneyIdr',
    'gross_profit_per_unit_idr': 'MoneyIdr',
    'target_margin_pct': int,
    'disclaimer': str,
})

ProfitMarginInput = TypedDict('ProfitMarginInput', {
    'selling_price_idr': 'MoneyIdr',
    'cost_idr': 'MoneyIdr',
})

ProfitMarginResult = TypedDict('ProfitMarginResult', {
    'gross_profit_idr': 'MoneyIdr',
    'margin_bps': int,
    'markup_bps': int,
    'margin_display': str,
    'markup_display': str,
    'health_note': str,
})

BreakEvenInput = TypedDict('BreakEvenInput', {
    'monthly_fixed_cost_idr': 'MoneyIdr',
    'selling_price_per_unit_idr': 'MoneyIdr',
    'variable_cost_per_unit_idr': 'MoneyIdr',
})

BreakEvenResult = TypedDict('BreakEvenResult', {
    'contribution_margin_per_unit_idr': 'MoneyIdr',
    'break_even_units': int,
    'break_even_revenue_idr': 'MoneyIdr',
    'daily_units_target_30d': int,
    'summary_id': str,
})

ReorderPointInput = TypedDict('ReorderPointInput', {
    'avg_daily_sales_units': int,
    'max_daily_sales_units': int,
    'avg_lead_time_days': int,
    'max_lead_time_days': int,
    'current_stock_units': int,
})

ReorderPointResult = TypedDict('ReorderPointResult', {
    'safety_stock_units': int,
    'reorder_point_units': int,
    'estimated_days_until_stockout': int,
    'recommended_order_qty_units': int,
    'action_required': bool,
})

CommissionInput = TypedDict('CommissionInput', {
    'gross_sales_idr': 'MoneyIdr',
    'commission_bps': int,
    'fixed_bonus_idr': 'MoneyIdr',
})

CommissionResult = TypedDict('CommissionResult', {
    'percentage_commission_idr': 'MoneyIdr',
    'total_commission_idr': 'MoneyIdr',
})

SectorBenchmarkResult = TypedDict('SectorBenchmarkResult', {
    'sector': str,
    'available': bool,
    'suppression_reason': Union[str, None],
    'cohort_merchant_count': Union[int, None],
    'benchmark_avg_revenue_idr': Union['MoneyIdr', None],
    'benchmark_avg_margin_bps': Union[int, None],
    'merchant_revenue_idr': 'MoneyIdr',
    'merchant_margin_bps': int,
})

SectorCode = Literal['food_beverage', 'retail', 'laundry', 'carwash', 'salon']

Role = Literal['owner', 'admin', 'finance', 'outlet_manager', 'supervisor', 'cashier', 'warehouse', 'kitchen', 'service_staff']

OfflineTxState = Literal['DRAFT', 'LOCALLY_COMMITTED', 'HUB_CONFIRMED', 'PENDING_CLOUD_SYNC', 'SYNCING', 'CLOUD_CONFIRMED', 'RECONCILIATION_REQUIRED']

PaymentMethod = Literal['CASH', 'SPLIT', 'QRIS_DYNAMIC', 'QRIS_STATIC_MANUAL', 'BANK_TRANSFER', 'CARD', 'E_WALLET', 'CREDIT']

PaymentVerificationState = Literal['PENDING', 'PAID_VERIFIED', 'MANUALLY_CONFIRMED', 'FAILED', 'EXPIRED', 'REFUNDED', 'RECONCILED']

Health = TypedDict('Health', {
    'status': Literal['ok'],
    'service': Literal['new-system-pos'],
    'version': str,
    'environment': NotRequired[str],
    'git_commit': NotRequired[Union[str, None]],
    'worker_version': NotRequired[Union[str, None]],
    'schema_migration': NotRequired[Union[str, None]],
    'server_time': str,
    'd1_connected': bool,
})

MerchantSession = TypedDict('MerchantSession', {
    'merchant_id': str,
    'outlet_id': str,
    'user_id': str,
    'device_id': str,
    'role': 'Role',
    'server_time': str,
})

StockAdjustmentResponse = TypedDict('StockAdjustmentResponse', {
    'deduplicated': bool,
    'stock': 'ProductStockSnapshot',
    'outlet_seq': Union[int, None],
})

CreateProductResponse = TypedDict('CreateProductResponse', {
    'deduplicated': bool,
    'product': 'ProductDto',
    'outlet_seq': Union[int, None],
})

SalesPage = TypedDict('SalesPage', {
    'sales': list['SaleTransactionDto'],
    'next_before_seq': Union[int, None],
})

InventoryLedger = TypedDict('InventoryLedger', {
    'movements': list['InventoryMovementDto'],
})

FinancialJournals = TypedDict('FinancialJournals', {
    'journals': list['JournalEntryDto'],
})

InventorySummary = TypedDict('InventorySummary', {
    'merchant_id': str,
    'outlet_id': str,
    'generated_at': str,
    'counts': dict[str, Any],
})

DataPreferencesRequest = TypedDict('DataPreferencesRequest', {
    'analytics_opt_in': bool,
    'ai_assistant_opt_in': NotRequired[bool],
})

DataPreferencesResponse = TypedDict('DataPreferencesResponse', {
    'merchant_id': str,
    'analytics_opt_in': bool,
    'ai_assistant_opt_in': bool,
    'updated_at': str,
})

QuizSubmission = TypedDict('QuizSubmission', {
    'answers': list[int],
})

QuizResult = TypedDict('QuizResult', {
    'lesson_id': str,
    'learner_id': str,
    'total_questions': int,
    'correct_answers': int,
    'score_pct': int,
    'passed': bool,
    'progress_persisted': bool,
})

RedirectUri = str

ScopeList = str

RegisterIntegrationApp = TypedDict('RegisterIntegrationApp', {
    'display_name': str,
    'redirect_uri': 'RedirectUri',
    'scope': 'ScopeList',
})

IntegrationApp = TypedDict('IntegrationApp', {
    'id': str,
    'display_name': str,
    'redirect_uri': 'RedirectUri',
    'allowed_scopes': 'ScopeList',
    'created_at': str,
    'revoked_at': Union[str, None],
})

IntegrationApps = TypedDict('IntegrationApps', {
    'apps': list['IntegrationApp'],
})

IntegrationConnection = TypedDict('IntegrationConnection', {
    'id': str,
    'app_id': str,
    'scopes': 'ScopeList',
    'connected_at': str,
    'revoked_at': Union[str, None],
    'last_used_at': Union[str, None],
})

IntegrationConnections = TypedDict('IntegrationConnections', {
    'connections': list['IntegrationConnection'],
})

IntegrationAuthorizationRequest = TypedDict('IntegrationAuthorizationRequest', {
    'client_id': str,
    'redirect_uri': 'RedirectUri',
    'response_type': Literal['code'],
    'code_challenge': str,
    'code_challenge_method': Literal['S256'],
    'scope': 'ScopeList',
    'state': str,
})

IntegrationAuthorizationResult = TypedDict('IntegrationAuthorizationResult', {
    'code': str,
    'state': str,
    'redirect_uri': 'RedirectUri',
    'scope': 'ScopeList',
    'expires_in': int,
})

IntegrationTokenRequest1 = TypedDict('IntegrationTokenRequest1', {
    'grant_type': Literal['authorization_code'],
    'client_id': str,
    'redirect_uri': 'RedirectUri',
    'code': str,
    'code_verifier': str,
})

IntegrationTokenRequest2 = TypedDict('IntegrationTokenRequest2', {
    'grant_type': Literal['refresh_token'],
    'client_id': str,
    'refresh_token': str,
})

IntegrationTokenRequest = Union[IntegrationTokenRequest1, IntegrationTokenRequest2]

IntegrationTokenResponse = TypedDict('IntegrationTokenResponse', {
    'access_token': str,
    'refresh_token': str,
    'scope': 'ScopeList',
    'token_type': Literal['Bearer'],
    'expires_in': int,
})

OAuthError = TypedDict('OAuthError', {
    'error': Literal['invalid_grant', 'invalid_request'],
    'error_description': NotRequired[str],
})

Revoked = TypedDict('Revoked', {
    'revoked': bool,
})

WebhookRegistration = TypedDict('WebhookRegistration', {
    'url': str,
    'events': list[Literal['transaction.completed', 'transaction.refunded', 'product.created', 'inventory.updated']],
})

WebhookRegistered = TypedDict('WebhookRegistered', {
    'id': str,
    'signing_secret': str,
    'verified': bool,
})

WebhookVerified = TypedDict('WebhookVerified', {
    'verified': bool,
})

WebhookRotated = TypedDict('WebhookRotated', {
    'signing_secret': str,
})

WebhookDisabled = TypedDict('WebhookDisabled', {
    'disabled': bool,
})

WebhookRetryQueued = TypedDict('WebhookRetryQueued', {
    'queued': bool,
    'delivery_id': str,
})

WebhookHistory = TypedDict('WebhookHistory', {
    'subscription': dict[str, Any],
    'deliveries': list[dict[str, Any]],
})

CashierShift = TypedDict('CashierShift', {
    'id': str,
    'outlet_id': str,
    'cashier_user_id': str,
    'cashier_name': str,
    'status': Literal['OPEN', 'REVIEW', 'CLOSED'],
    'opening_cash_idr': int,
    'sales_idr': int,
    'refunds_idr': int,
    'deposits_idr': int,
    'withdrawals_idr': int,
    'late_sales_idr': int,
    'expected_cash_idr': int,
    'actual_cash_idr': Union[int, None],
    'discrepancy_idr': Union[int, None],
    'opened_at': str,
    'closed_at': Union[str, None],
    'approved_at': Union[str, None],
    'approved_by_user_id': Union[str, None],
    'approval_note': Union[str, None],
})

CashierShiftEntry = TypedDict('CashierShiftEntry', {
    'id': str,
    'kind': Literal['SALE', 'REFUND', 'DEPOSIT', 'WITHDRAWAL'],
    'amount_idr': int,
    'transaction_id': Union[str, None],
    'late': bool,
    'note': Union[str, None],
    'created_at': str,
})

CashierShiftList = TypedDict('CashierShiftList', {
    'shifts': list['CashierShift'],
    'active_shift': Union['CashierShift', None],
    'next_before': Union[str, None],
})

CashierShiftDetail = TypedDict('CashierShiftDetail', {
    'shift': 'CashierShift',
    'entries': list['CashierShiftEntry'],
    'next_before': Union[str, None],
})

OpenCashierShift = TypedDict('OpenCashierShift', {
    'idempotency_key': str,
    'opening_cash_idr': int,
})

RecordCashierMovement = TypedDict('RecordCashierMovement', {
    'idempotency_key': str,
    'kind': Literal['DEPOSIT', 'WITHDRAWAL'],
    'amount_idr': int,
    'note': str,
})

CloseCashierShift = TypedDict('CloseCashierShift', {
    'idempotency_key': str,
    'actual_cash_idr': int,
})

ApproveCashierShift = TypedDict('ApproveCashierShift', {
    'idempotency_key': str,
    'note': str,
})

StocktakeSummary = TypedDict('StocktakeSummary', {
    'id': str,
    'status': Literal['DRAFT', 'APPLIED', 'CANCELLED'],
    'revision': int,
    'note': str,
    'created_by': str,
    'created_at': str,
    'finalized_at': Union[str, None],
    'finalized_by': Union[str, None],
})

StocktakeLine = TypedDict('StocktakeLine', {
    'product_id': str,
    'sku': str,
    'name': str,
    'unit': str,
    'book_milli': int,
    'counted_milli': Union[int, None],
    'difference_milli': Union[int, None],
    'unit_cost_idr': int,
})

Stocktake = TypedDict('Stocktake', {
    'summary': 'StocktakeSummary',
    'lines': list['StocktakeLine'],
})

StocktakePage = TypedDict('StocktakePage', {
    'stocktakes': list['StocktakeSummary'],
    'next_before': Union[str, None],
})

StartStocktake = TypedDict('StartStocktake', {
    'idempotency_key': str,
    'note': str,
    'product_ids': list[str],
})

StocktakeCount = TypedDict('StocktakeCount', {
    'product_id': str,
    'counted_milli': int,
})

SaveStocktake = TypedDict('SaveStocktake', {
    'idempotency_key': str,
    'revision': int,
    'counts': list['StocktakeCount'],
})

FinalizeStocktake = TypedDict('FinalizeStocktake', {
    'idempotency_key': str,
    'revision': int,
})

Supplier = TypedDict('Supplier', {
    'id': str,
    'code': str,
    'name': str,
    'contact_name': Union[str, None],
    'email': Union[str, None],
    'phone': Union[str, None],
    'note': Union[str, None],
    'active': bool,
    'revision': int,
    'created_at': str,
    'updated_at': str,
})

SupplierPage = TypedDict('SupplierPage', {
    'suppliers': list['Supplier'],
    'next_after_code': Union[str, None],
})

CreateSupplier = TypedDict('CreateSupplier', {
    'idempotency_key': str,
    'code': str,
    'name': str,
    'contact_name': NotRequired[Union[str, None]],
    'email': NotRequired[Union[str, None]],
    'phone': NotRequired[Union[str, None]],
    'note': NotRequired[Union[str, None]],
})

UpdateSupplier = TypedDict('UpdateSupplier', {
    'idempotency_key': str,
    'revision': int,
    'active': bool,
    'name': str,
    'contact_name': NotRequired[Union[str, None]],
    'email': NotRequired[Union[str, None]],
    'phone': NotRequired[Union[str, None]],
    'note': NotRequired[Union[str, None]],
})

PurchaseStatus = Literal['DRAFT', 'APPROVED', 'RECEIVED', 'CANCELLED']

PurchaseLineInput = TypedDict('PurchaseLineInput', {
    'product_id': str,
    'quantity_milli': int,
    'unit_cost_idr': int,
})

PurchaseLine = TypedDict('PurchaseLine', {
    'product_id': str,
    'quantity_milli': int,
    'unit_cost_idr': int,
    'sku': str,
    'name': str,
    'unit': str,
    'line_total_idr': int,
})

PurchaseSummary = TypedDict('PurchaseSummary', {
    'id': str,
    'supplier_id': str,
    'supplier_code': str,
    'supplier_name': str,
    'status': 'PurchaseStatus',
    'revision': int,
    'note': str,
    'total_idr': int,
    'created_at': str,
    'approved_at': Union[str, None],
    'received_at': Union[str, None],
    'document_reference': Union[str, None],
})

PurchaseOrder = TypedDict('PurchaseOrder', {
    'summary': 'PurchaseSummary',
    'lines': list['PurchaseLine'],
})

PurchasePage = TypedDict('PurchasePage', {
    'orders': list['PurchaseSummary'],
    'next_before': Union[str, None],
})

CreatePurchase = TypedDict('CreatePurchase', {
    'idempotency_key': str,
    'supplier_id': str,
    'note': str,
    'lines': list['PurchaseLineInput'],
})

UpdatePurchaseStatus = TypedDict('UpdatePurchaseStatus', {
    'idempotency_key': str,
    'revision': int,
})

ReceivePurchase = TypedDict('ReceivePurchase', {
    'idempotency_key': str,
    'revision': int,
    'document_reference': str,
})

ExpenseCategory = Literal['RENT', 'UTILITIES', 'SUPPLIES', 'TRANSPORT', 'SERVICES', 'OTHER']

ExpenseFunding = Literal['BANK', 'PAYABLE']

ExpenseEntry = TypedDict('ExpenseEntry', {
    'id': str,
    'amount_idr': int,
    'category': 'ExpenseCategory',
    'funding': 'ExpenseFunding',
    'description': str,
    'document_reference': str,
    'recorded_at': str,
    'recorded_by': str,
    'reversed_at': Union[str, None],
    'reversed_by': Union[str, None],
    'reversal_reason': Union[str, None],
})

ExpensePage = TypedDict('ExpensePage', {
    'expenses': list['ExpenseEntry'],
    'next_before': Union[str, None],
})

CreateExpense = TypedDict('CreateExpense', {
    'idempotency_key': str,
    'amount_idr': int,
    'category': 'ExpenseCategory',
    'funding': 'ExpenseFunding',
    'description': str,
    'document_reference': str,
})

ReverseExpense = TypedDict('ReverseExpense', {
    'idempotency_key': str,
    'reason': str,
})

PeriodFinanceSummary = TypedDict('PeriodFinanceSummary', {
    'from': str,
    'through': str,
    'net_sales_idr': int,
    'cogs_idr': int,
    'gross_profit_idr': int,
    'operating_expenses_idr': int,
    'profit_after_expenses_idr': int,
    'cash_ledger_net_idr': int,
    'bank_ledger_net_idr': int,
})

SupplierPayable = TypedDict('SupplierPayable', {
    'order_id': str,
    'supplier_code': str,
    'supplier_name': str,
    'document_reference': str,
    'received_at': str,
    'total_idr': int,
    'paid_idr': int,
    'outstanding_idr': int,
})

SupplierPayablePage = TypedDict('SupplierPayablePage', {
    'payables': list['SupplierPayable'],
    'next_before': Union[str, None],
})

SupplierPayment = TypedDict('SupplierPayment', {
    'id': str,
    'amount_idr': int,
    'bank_reference': str,
    'recorded_at': str,
    'recorded_by': str,
    'reverses_id': Union[str, None],
    'reversal_reason': Union[str, None],
    'reversed_at': Union[str, None],
})

SupplierPayableDetail = TypedDict('SupplierPayableDetail', {
    'payable': 'SupplierPayable',
    'entries': list['SupplierPayment'],
    'next_before': Union[str, None],
})

RecordSupplierPayment = TypedDict('RecordSupplierPayment', {
    'idempotency_key': str,
    'amount_idr': int,
    'bank_reference': str,
})

ReverseSupplierPayment = TypedDict('ReverseSupplierPayment', {
    'idempotency_key': str,
    'reason': str,
})

BankTender = TypedDict('BankTender', {
    'amount_idr': int,
    'reference': str,
})
