# Generated from contracts/openapi.yaml by sdk/python/generate_contract.py.

from typing import Any, Literal, NotRequired, TypedDict, Union

OperationMetric = Literal['outlet_expansion', 'stock_accuracy', 'team_training']

CreateOperationGoal = TypedDict('CreateOperationGoal', {
    'idempotency_key': str,
    'label': str,
    'metric': 'OperationMetric',
    'target_value': int,
    'starts_on': str,
    'due_on': str,
})

OperationEvidence1 = TypedDict('OperationEvidence1', {
    'metric': Literal['outlet_expansion'],
    'evidence': dict[str, Any],
})

OperationEvidence2 = TypedDict('OperationEvidence2', {
    'metric': Literal['stock_accuracy'],
    'evidence': dict[str, Any],
})

OperationEvidence3 = TypedDict('OperationEvidence3', {
    'metric': Literal['team_training'],
    'evidence': dict[str, Any],
})

OperationEvidence = Union[OperationEvidence1, OperationEvidence2, OperationEvidence3]

OperationAchievement = TypedDict('OperationAchievement', {
    'measured_through': str,
    'recorded_at': str,
    'evidence': 'OperationEvidence',
})

OperationGoal = TypedDict('OperationGoal', {
    'id': str,
    'label': str,
    'metric': 'OperationMetric',
    'target_value': int,
    'starts_on': str,
    'due_on': str,
    'baseline_start': str,
    'baseline_end': str,
    'measured_through': Union[str, None],
    'baseline': Union['OperationEvidence', None],
    'progress': Union['OperationEvidence', None],
    'achievement': Union['OperationAchievement', None],
    'archived_at': Union[str, None],
})

GrowthOperationsWorkspace = TypedDict('GrowthOperationsWorkspace', {
    'today': str,
    'goals': list['OperationGoal'],
    'archived_goals': list['OperationGoal'],
})

CreateGrowthOutlet = TypedDict('CreateGrowthOutlet', {
    'idempotency_key': str,
    'name': str,
    'address': NotRequired[Union[str, None]],
})

GrowthOutlet = TypedDict('GrowthOutlet', {
    'id': str,
    'name': str,
    'address': Union[str, None],
    'created_at': str,
})

TrainingLesson = TypedDict('TrainingLesson', {
    'id': str,
    'course_title': str,
    'title': str,
    'summary': str,
    'body_markdown': str,
    'passing_score_pct': int,
    'first_passed_at': Union[str, None],
    'questions': list['TrainingQuestion'],
})

TrainingQuestion = TypedDict('TrainingQuestion', {
    'prompt': str,
    'options': list[str],
})

MembershipLookup = TypedDict('MembershipLookup', {
    'member_code': str,
})

CustomerMembership = TypedDict('CustomerMembership', {
    'customer_id': str,
    'member_code': str,
})

OutcomeMetric = Literal['operating_profit', 'customer_retention']

OperatingProfitEvidence = TypedDict('OperatingProfitEvidence', {
    'amount_idr': Union[int, None],
    'net_sales_idr': Union[int, None],
    'cogs_idr': Union[int, None],
    'expenses_idr': Union[int, None],
    'confirmed_sales': int,
    'sales_with_hpp': int,
    'expense_records': int,
})

CustomerRetention = TypedDict('CustomerRetention', {
    'cohort_start': str,
    'cohort_end': str,
    'followup_start': str,
    'followup_end': str,
    'cohort_customers': int,
    'returning_customers': int,
    'cohort_sales': int,
    'cohort_linked_sales': int,
    'followup_sales': int,
    'followup_linked_sales': int,
    'minimum_cohort': int,
    'minimum_link_bps': int,
    'retention_bps': Union[int, None],
})

OutcomeMeasurement1 = TypedDict('OutcomeMeasurement1', {
    'metric': Literal['operating_profit'],
    'evidence': 'OperatingProfitEvidence',
})

OutcomeMeasurement2 = TypedDict('OutcomeMeasurement2', {
    'metric': Literal['customer_retention'],
    'evidence': 'CustomerRetention',
})

OutcomeMeasurement = Union[OutcomeMeasurement1, OutcomeMeasurement2]

CreateOutcomeGoal = TypedDict('CreateOutcomeGoal', {
    'idempotency_key': str,
    'label': str,
    'metric': 'OutcomeMetric',
    'target_value': int,
    'starts_on': str,
    'due_on': str,
})

OutcomeAchievement = TypedDict('OutcomeAchievement', {
    'measured_through': str,
    'recorded_at': str,
    'evidence': 'OutcomeMeasurement',
})

OutcomeGoal = TypedDict('OutcomeGoal', {
    'id': str,
    'label': str,
    'metric': 'OutcomeMetric',
    'target_value': int,
    'starts_on': str,
    'due_on': str,
    'baseline_start': str,
    'baseline_end': str,
    'measured_through': Union[str, None],
    'baseline': Union['OutcomeMeasurement', None],
    'progress': Union['OutcomeMeasurement', None],
    'achievement': Union['OutcomeAchievement', None],
    'archived_at': Union[str, None],
})

BusinessPriority = Literal['revenue', 'gross_margin', 'cash_reserve', 'operating_profit', 'customer_retention']

OwnerBaselineContext = TypedDict('OwnerBaselineContext', {
    'priority': Union['BusinessPriority', None],
    'note': Union[str, None],
})

SaveBusinessBaseline = TypedDict('SaveBusinessBaseline', {
    'idempotency_key': str,
    'period_end': str,
    'owner_context': 'OwnerBaselineContext',
})

BusinessCondition = TypedDict('BusinessCondition', {
    'period_start': str,
    'period_end': str,
    'evaluated_at': str,
    'latest_sale_at': Union[str, None],
    'sale_days': int,
    'gross_margin_bps': Union[int, None],
    'operating_profit': 'OperatingProfitEvidence',
    'cash_reserve_idr': Union[int, None],
    'registered_outlets': int,
    'active_staff': int,
    'recorded_sales': int,
    'reconciled_sales': int,
    'stocktake_lines': int,
    'matching_stocktake_lines': int,
    'retention': 'CustomerRetention',
    'active_priorities': list['BusinessPriority'],
})

BusinessBaseline = TypedDict('BusinessBaseline', {
    'rule_version': int,
    'recorded_at': str,
    'verified': 'BusinessCondition',
    'owner_context': 'OwnerBaselineContext',
})

GrowthBusinessWorkspace = TypedDict('GrowthBusinessWorkspace', {
    'today': str,
    'baseline_minimum_days': int,
    'baseline_minimum_sales': int,
    'current': 'BusinessCondition',
    'baseline': Union['BusinessBaseline', None],
    'goals': list['OutcomeGoal'],
    'archived_goals': list['OutcomeGoal'],
})

FinancialGoalMetric = Literal['gross_margin', 'cash_reserve']

CreateFinancialGoal = TypedDict('CreateFinancialGoal', {
    'idempotency_key': str,
    'label': str,
    'metric': 'FinancialGoalMetric',
    'target_value': int,
    'starts_on': str,
    'due_on': str,
})

FinancialMeasurement = TypedDict('FinancialMeasurement', {
    'value': Union[int, None],
    'verified_records': int,
    'total_records': int,
})

FinancialGoalCompletion = TypedDict('FinancialGoalCompletion', {
    'measured_value': int,
    'measured_through': str,
    'recorded_at': str,
})

FinancialGoal = TypedDict('FinancialGoal', {
    'id': str,
    'label': str,
    'metric': 'FinancialGoalMetric',
    'target_value': int,
    'starts_on': str,
    'due_on': str,
    'baseline_start': str,
    'baseline_end': str,
    'archived_at': Union[str, None],
    'baseline': 'FinancialMeasurement',
    'progress': 'FinancialMeasurement',
    'measured_through': Union[str, None],
    'completion': Union['FinancialGoalCompletion', None],
})

FinancialGoalArchive = TypedDict('FinancialGoalArchive', {
    'archived': bool,
})

BusinessLevel = Literal['starter', 'builder', 'grower', 'scaler', 'expander', 'investment_ready']

GrowthMeasureUnit = Literal['records', 'days', 'basis_points', 'rupiah']

LevelCriterion = TypedDict('LevelCriterion', {
    'label': str,
    'observed': Union[int, None],
    'minimum': int,
    'unit': 'GrowthMeasureUnit',
})

LevelRequirements = TypedDict('LevelRequirements', {
    'level': 'BusinessLevel',
    'criteria': list['LevelCriterion'],
})

LevelAchievement = TypedDict('LevelAchievement', {
    'level': 'BusinessLevel',
    'rule_version': int,
    'earned_at': str,
    'measured_through': str,
    'criteria': list['LevelCriterion'],
})

MissionVerification = Literal['system', 'academy']

GrowthMissionAward = TypedDict('GrowthMissionAward', {
    'mission_code': str,
    'title': str,
    'verification': 'MissionVerification',
    'rule_version': int,
    'xp': int,
    'actual': int,
    'required': int,
    'measured_from': str,
    'measured_through': str,
    'earned_at': str,
})

GrowthMission = TypedDict('GrowthMission', {
    'code': str,
    'title': str,
    'benefit': str,
    'requirement': str,
    'evidence': str,
    'learn_path': str,
    'verification': 'MissionVerification',
    'minimum_level': Union['BusinessLevel', None],
    'rule_version': int,
    'xp': int,
    'actual': int,
    'required': int,
    'recommended': bool,
    'measured_from': str,
    'measured_through': str,
    'award': Union['GrowthMissionAward', None],
})

GrowthProgression = TypedDict('GrowthProgression', {
    'today': str,
    'period_start': str,
    'period_end': str,
    'level_rule_version': int,
    'current_level': Union['BusinessLevel', None],
    'highest_level': Union['BusinessLevel', None],
    'next_level': Union['LevelRequirements', None],
    'level_history': list['LevelAchievement'],
    'missions': list['GrowthMission'],
    'mission_history': list['GrowthMissionAward'],
    'total_xp': int,
    'financial_goals': list['FinancialGoal'],
    'archived_financial_goals': list['FinancialGoal'],
})

ScoreDimension = Literal['financial_health', 'sales_growth', 'operations', 'governance', 'customer_growth', 'learning']

ScoreCriterion = TypedDict('ScoreCriterion', {
    'dimension': 'ScoreDimension',
    'weight_pct': int,
    'floor_bps': int,
    'target_bps': int,
    'minimum_records': int,
})

ScoreRules = TypedDict('ScoreRules', {
    'window_days': int,
    'min_sale_days': int,
    'min_coverage_pct': int,
    'min_customer_link_pct': int,
    'criteria': list['ScoreCriterion'],
})

PublishedScoreMethod = TypedDict('PublishedScoreMethod', {
    'version': int,
    'published_at': Union[str, None],
    'rules': 'ScoreRules',
})

ScoreEvidence = TypedDict('ScoreEvidence', {
    'period_start': str,
    'period_end': str,
    'baseline_start': str,
    'baseline_end': str,
    'latest_confirmed_sale': Union[str, None],
    'net_sales_idr': Union['MoneyIdr', None],
    'baseline_sales_idr': Union['MoneyIdr', None],
    'cost_idr': Union['MoneyIdr', None],
    'expenses_idr': Union['MoneyIdr', None],
    'sales_count': int,
    'sales_days': int,
    'baseline_count': int,
    'baseline_days': int,
    'costed_sales': int,
    'posted_expenses': int,
    'stocktake_lines': int,
    'matching_stocktake_lines': int,
    'recorded_sales': int,
    'reconciled_sales': int,
    'customer_sales': int,
    'identified_customers': int,
    'repeat_customers': int,
    'crm_contacts': int,
    'members': int,
    'academy_quizzes': int,
    'academy_passes': int,
})

ScoreComponent = TypedDict('ScoreComponent', {
    'dimension': 'ScoreDimension',
    'score': Union[int, None],
    'metric_bps': Union[int, None],
    'weight_pct': int,
    'records': int,
    'reason': str,
    'action': Union[str, None],
})

ScoreReport = TypedDict('ScoreReport', {
    'rule_version': int,
    'assessed_at': str,
    'score': Union[int, None],
    'coverage_pct': int,
    'required_coverage_pct': int,
    'evidence': 'ScoreEvidence',
    'components': list['ScoreComponent'],
    'changes': list[str],
})

ScoreHistoryPoint = TypedDict('ScoreHistoryPoint', {
    'rule_version': int,
    'period_end': str,
    'assessed_at': str,
    'score': Union[int, None],
    'coverage_pct': int,
})

GrowthScoreProfile = TypedDict('GrowthScoreProfile', {
    'report': 'ScoreReport',
    'history': list['ScoreHistoryPoint'],
})

PartnershipAim = Literal['mentoring', 'commercial_collaboration', 'growth_review']

PartnershipStatus = Literal['draft', 'submitted', 'screening', 'needs_info', 'interview', 'due_diligence', 'recommended', 'declined', 'withdrawn', 'closed']

PartnershipScope = Literal['growth_summary', 'financial_summary']

PartnershipApplication = TypedDict('PartnershipApplication', {
    'id': str,
    'merchant_name': str,
    'title': str,
    'goals': str,
    'aim': 'PartnershipAim',
    'status': 'PartnershipStatus',
    'revision': int,
    'reviewer_id': Union[str, None],
    'reviewer_name': Union[str, None],
    'public_message': Union[str, None],
    'created_at': str,
    'updated_at': str,
})

SavePartnershipApplication = TypedDict('SavePartnershipApplication', {
    'idempotency_key': str,
    'revision': NotRequired[Union[int, None]],
    'title': str,
    'goals': str,
    'aim': 'PartnershipAim',
})

PartnershipRevision = TypedDict('PartnershipRevision', {
    'revision': int,
})

PartnershipRevoke = TypedDict('PartnershipRevoke', {
    'consent_id': str,
})

PartnershipConsent = TypedDict('PartnershipConsent', {
    'id': str,
    'recipient_id': str,
    'recipient_name': str,
    'scopes': list['PartnershipScope'],
    'policy_version': str,
    'granted_at': str,
    'expires_at': str,
    'revoked_at': Union[str, None],
    'active': bool,
})

GrantPartnershipConsent = TypedDict('GrantPartnershipConsent', {
    'idempotency_key': str,
    'recipient_id': str,
    'scopes': list['PartnershipScope'],
    'days': int,
    'policy_version': str,
})

PartnershipTimelineItem = TypedDict('PartnershipTimelineItem', {
    'status': 'PartnershipStatus',
    'at': str,
    'public_message': Union[str, None],
})

PartnershipDetail = TypedDict('PartnershipDetail', {
    'application': 'PartnershipApplication',
    'timeline': list['PartnershipTimelineItem'],
    'consents': list['PartnershipConsent'],
})

PartnershipWorkspace = TypedDict('PartnershipWorkspace', {
    'intake_enabled': bool,
    'consent_policy_version': str,
    'applications': list['PartnershipApplication'],
    'next_before': Union[str, None],
})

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
    'outlet_id': NotRequired[Union[str, None]],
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
    'brand': NotRequired[Union[str, None]],
    'item_code': NotRequired[Union[str, None]],
    'is_service': NotRequired[bool],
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
    'brand': NotRequired[Union[str, None]],
    'item_code': NotRequired[Union[str, None]],
    'is_service': NotRequired[bool],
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
    'customer_id': NotRequired[Union[str, None]],
    'cashier_shift_id': NotRequired[str],
    'bank_tender': NotRequired[Union['BankTender', None]],
    'held_cart_id': NotRequired[Union[str, None]],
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
    'bank_tender': NotRequired[Union['BankTender', None]],
    'bank_refund_reference': NotRequired[Union[str, None]],
    'held_cart_id': NotRequired[Union[str, None]],
})

PushSaleResponse = TypedDict('PushSaleResponse', {
    'deduplicated': bool,
    'transaction': 'SaleTransactionDto',
    'updated_stock': list['ProductStockSnapshot'],
    'journal_entry_id': str,
    'outlet_seq': int,
    'bank_refund_reference': NotRequired[Union[str, None]],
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

SectorCode = Literal['food_beverage', 'retail', 'minimarket', 'laundry', 'carwash', 'salon']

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
    'due_on': NotRequired[Union[str, None]],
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
    'due_on': NotRequired[Union[str, None]],
    'prevent_duplicate_reference': NotRequired[bool],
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

CreateGrowthTarget = TypedDict('CreateGrowthTarget', {
    'idempotency_key': str,
    'label': str,
    'target_idr': int,
    'starts_on': str,
    'due_on': str,
})

GrowthTarget = TypedDict('GrowthTarget', {
    'id': str,
    'label': str,
    'target_idr': int,
    'starts_on': str,
    'due_on': str,
    'baseline_start': str,
    'baseline_end': str,
    'baseline_idr': Union[int, None],
    'progress_idr': Union[int, None],
    'created_at': str,
    'archived_at': Union[str, None],
})

GrowthTargetArchive = TypedDict('GrowthTargetArchive', {
    'archived': Literal[True],
})

FirstSaleAchievement = TypedDict('FirstSaleAchievement', {
    'evidence_sale_id': str,
    'earned_at': str,
    'rule_version': int,
    'xp': int,
})

GrowthProfile = TypedDict('GrowthProfile', {
    'period_start': str,
    'period_end': str,
    'confirmed_sales': int,
    'confirmed_sale_days': int,
    'last_sale_day': Union[str, None],
    'net_sales_idr': Union[int, None],
    'first_sale': Union['FirstSaleAchievement', None],
    'targets': list['GrowthTarget'],
})

CashFlowPlanInput = TypedDict('CashFlowPlanInput', {
    'opening_cash_idr': int,
    'inflows_idr': int,
    'outflows_idr': int,
})

CashFlowPlanResult = TypedDict('CashFlowPlanResult', {
    'net_cash_flow_idr': int,
    'closing_cash_idr': int,
    'shortfall_idr': int,
})

CashRunwayInput = TypedDict('CashRunwayInput', {
    'available_cash_idr': int,
    'monthly_inflows_idr': int,
    'monthly_outflows_idr': int,
})

CashRunwayResult = TypedDict('CashRunwayResult', {
    'monthly_burn_idr': int,
    'runway_months_x100': Union[int, None],
})

RevenueTargetPlanInput = TypedDict('RevenueTargetPlanInput', {
    'monthly_fixed_cost_idr': int,
    'target_operating_profit_idr': int,
    'contribution_margin_pct': int,
})

RevenueTargetPlanResult = TypedDict('RevenueTargetPlanResult', {
    'minimum_monthly_revenue_idr': int,
    'required_contribution_idr': int,
})

DailySalesTargetPlanInput = TypedDict('DailySalesTargetPlanInput', {
    'monthly_revenue_target_idr': int,
    'average_ticket_idr': int,
    'trading_days': int,
})

DailySalesTargetPlanResult = TypedDict('DailySalesTargetPlanResult', {
    'minimum_daily_revenue_idr': int,
    'minimum_daily_transactions': int,
})

OutletExpansionPlanInput = TypedDict('OutletExpansionPlanInput', {
    'setup_idr': int,
    'initial_stock_idr': int,
    'monthly_revenue_idr': int,
    'monthly_fixed_cost_idr': int,
    'contribution_margin_pct': int,
})

OutletExpansionPlanResult = TypedDict('OutletExpansionPlanResult', {
    'initial_cost_idr': int,
    'projected_monthly_operating_profit_idr': int,
    'estimated_payback_months': Union[int, None],
})

CapitalRequirementPlanInput = TypedDict('CapitalRequirementPlanInput', {
    'opening_cost_idr': int,
    'available_cash_idr': int,
    'monthly_inflows_idr': int,
    'monthly_outflows_idr': int,
    'reserve_months': int,
})

CapitalRequirementPlanResult = TypedDict('CapitalRequirementPlanResult', {
    'operating_reserve_idr': int,
    'total_capital_needed_idr': int,
    'funding_gap_idr': int,
})

SupplierProductCode = TypedDict('SupplierProductCode', {
    'supplier_id': str,
    'supplier_sku': str,
    'product_id': str,
})

MatchPurchaseCodes = TypedDict('MatchPurchaseCodes', {
    'supplier_id': str,
    'codes': list[str],
})

PurchaseCodeMatch = TypedDict('PurchaseCodeMatch', {
    'code': str,
    'product_id': str,
})

Customer = TypedDict('Customer', {
    'id': str,
    'revision': int,
    'name': str,
    'phone': Union[str, None],
    'member_code': Union[str, None],
    'note': Union[str, None],
})

SaveCustomer = TypedDict('SaveCustomer', {
    'idempotency_key': str,
    'revision': NotRequired[int],
    'name': str,
    'phone': NotRequired[Union[str, None]],
    'member_code': NotRequired[Union[str, None]],
    'note': NotRequired[Union[str, None]],
})

CustomerPage = TypedDict('CustomerPage', {
    'customers': list['Customer'],
    'next_after': Union[str, None],
})

CreateReceivable = TypedDict('CreateReceivable', {
    'idempotency_key': str,
    'customer_id': str,
    'reference': str,
    'amount_idr': int,
    'due_on': str,
})

CustomerReceivable = TypedDict('CustomerReceivable', {
    'id': str,
    'customer_id': str,
    'customer_name': str,
    'reference': str,
    'amount_idr': int,
    'due_on': str,
    'paid_at': Union[str, None],
})

ReceivablePage = TypedDict('ReceivablePage', {
    'receivables': list['CustomerReceivable'],
    'next_after': Union[str, None],
})

DrivePickerConfig = TypedDict('DrivePickerConfig', {
    'client_id': str,
    'api_key': str,
    'project_number': str,
})

BankTender = TypedDict('BankTender', {
    'amount_idr': int,
    'reference': str,
    'full_method': NotRequired[Literal['QRIS_STATIC_MANUAL', 'BANK_TRANSFER', 'CARD', 'E_WALLET']],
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
