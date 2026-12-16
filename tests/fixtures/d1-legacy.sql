INSERT INTO merchants (id, name, sector, created_at)
VALUES ('legacy-merchant', 'Usaha lama sintetis', 'retail', '2026-01-01T00:00:00Z');
INSERT INTO outlets (id, merchant_id, name, receipt_counter, created_at)
VALUES ('legacy-outlet', 'legacy-merchant', 'Cabang lama', 1, '2026-01-01T00:00:00Z');
INSERT INTO outlet_sync_state (outlet_id, merchant_id, last_seq, updated_at)
VALUES ('legacy-outlet', 'legacy-merchant', 1, '2026-01-01T00:00:00Z');
INSERT INTO users (id, merchant_id, outlet_id, name, email, password_hash, role, created_at)
VALUES ('legacy-operator', 'legacy-merchant', 'legacy-outlet', 'Pemilik usaha', 'legacy-merchant-owner@newsystem-pos.test', '@@PASSWORD_HASH@@', 'owner', '2026-01-01T00:00:00Z'),
       ('legacy-cashier', 'legacy-merchant', 'legacy-outlet', 'Kasir lama', 'legacy-merchant-staff@newsystem-pos.test', '@@PASSWORD_HASH@@', 'cashier', '2026-01-01T00:00:00Z');
INSERT INTO devices (id, merchant_id, outlet_id, user_id, device_name, last_seen_at, created_at)
VALUES ('legacy-device', 'legacy-merchant', 'legacy-outlet', 'legacy-operator', 'Kasir QA', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z');
INSERT INTO products (id, merchant_id, outlet_id, sku, name, price_idr, cost_idr, created_at, updated_at)
VALUES ('legacy-product', 'legacy-merchant', 'legacy-outlet', 'LEGACY-SKU', 'Barang sintetis', 6000, 2000, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z');
INSERT INTO inventory_balances (merchant_id, outlet_id, product_id, quantity_milli, updated_at)
VALUES ('legacy-merchant', 'legacy-outlet', 'legacy-product', 3000, '2026-01-01T00:00:00Z');
INSERT INTO inventory_movements
(id, merchant_id, outlet_id, product_id, movement_type, quantity_delta_milli, unit_cost_idr, reference_id, actor_user_id, created_at)
VALUES ('legacy-opening', 'legacy-merchant', 'legacy-outlet', 'legacy-product', 'OPENING', 4000, 2000, 'legacy-product', 'legacy-operator', '2026-01-01T00:00:00Z'),
       ('legacy-sale-move', 'legacy-merchant', 'legacy-outlet', 'legacy-product', 'SALE_OUT', -1000, 2000, 'legacy-sale', 'legacy-operator', '2026-01-01T00:00:00Z');
INSERT INTO sales_transactions
(id, merchant_id, outlet_id, device_id, cashier_user_id, idempotency_key, receipt_number, status, subtotal_idr, grand_total_idr,
total_cogs_idr, gross_profit_idr, cash_tendered_idr, change_idr, outlet_seq, client_created_at, accepted_at)
VALUES ('legacy-sale', 'legacy-merchant', 'legacy-outlet', 'legacy-device', 'legacy-operator', 'legacy-sale-request',
        'NSP-000001', 'COMPLETED', 6000, 6000, 2000, 4000, 10000, 4000, 1, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z');
INSERT INTO sales_transaction_items
(id, merchant_id, transaction_id, product_id, sku, product_name, unit, quantity_milli, unit_price_idr, unit_cost_idr, line_total_idr, line_cogs_idr)
VALUES ('legacy-item', 'legacy-merchant', 'legacy-sale', 'legacy-product', 'LEGACY-SKU', 'Barang sintetis', 'pcs', 1000, 6000, 2000, 6000, 2000);
INSERT INTO payments
(id, merchant_id, outlet_id, transaction_id, method, verification_state, amount_idr, tendered_idr, change_idr, created_at)
VALUES ('legacy-pay', 'legacy-merchant', 'legacy-outlet', 'legacy-sale', 'CASH', 'PAID_VERIFIED', 6000, 10000, 4000, '2026-01-01T00:00:00Z');
INSERT INTO journal_entries
(id, merchant_id, outlet_id, entry_type, reference_id, description, total_debit_idr, total_credit_idr, created_at)
VALUES ('legacy-journal', 'legacy-merchant', 'legacy-outlet', 'CASH_SALE', 'legacy-sale', 'Penjualan sintetis', 8000, 8000, '2026-01-01T00:00:00Z');
INSERT INTO journal_lines (id, merchant_id, outlet_id, journal_entry_id, account_code, debit_idr, credit_idr)
VALUES ('legacy-dr-cash', 'legacy-merchant', 'legacy-outlet', 'legacy-journal', '1000', 6000, 0),
       ('legacy-cr-sale', 'legacy-merchant', 'legacy-outlet', 'legacy-journal', '4000', 0, 6000),
       ('legacy-dr-cogs', 'legacy-merchant', 'legacy-outlet', 'legacy-journal', '5000', 2000, 0),
       ('legacy-cr-inv', 'legacy-merchant', 'legacy-outlet', 'legacy-journal', '1200', 0, 2000);
INSERT INTO event_outbox
(event_id, merchant_id, outlet_id, outlet_seq, device_id, actor_id, event_type, entity_id, client_timestamp, accepted_at, idempotency_key, payload_json)
VALUES ('legacy-event', 'legacy-merchant', 'legacy-outlet', 1, 'legacy-device', 'legacy-operator', 'SaleCompleted', 'legacy-sale',
        '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', 'legacy-sale-request', '{"transaction_id":"legacy-sale"}');
INSERT INTO platform_users (id, name, email, password_hash, role, mfa_enrolled, active, created_at)
VALUES ('legacy-owner', 'Pemilik platform lama', 'legacy-platform-owner@newsystem-pos.test', '@@PASSWORD_HASH@@', 'platform_owner', 1, 1, '2026-01-01T00:00:00Z');
INSERT INTO platform_sessions (id, platform_user_id, expires_at, created_at)
VALUES ('legacy-session', 'legacy-owner', '2099-01-01T00:00:00Z', '2026-01-01T00:00:00Z');
INSERT INTO privileged_access_logs (id, actor_user_id, actor_role, action, purpose, merchant_id, created_at)
VALUES ('legacy-log', 'legacy-owner', 'platform_owner', 'TRANSACTION_EXPLORER_VIEW', 'Uji migrasi', 'legacy-merchant', '2026-01-01T00:00:00Z');
