DROP INDEX payments_bank_reference;
DROP INDEX payments_one_bank_per_sale;
DROP TRIGGER sale_bank_tender_guard;
DROP TRIGGER sale_bank_refund_guard;
DROP TRIGGER sale_split_requires_bank_refund;
CREATE UNIQUE INDEX payments_bank_reference ON payments(merchant_id,outlet_id,bank_reference COLLATE NOCASE)
WHERE method IN ('BANK_TRANSFER','QRIS_STATIC_MANUAL','CARD','E_WALLET') AND bank_reference IS NOT NULL;
CREATE UNIQUE INDEX payments_one_bank_per_sale ON payments(transaction_id)
WHERE method IN ('BANK_TRANSFER','QRIS_STATIC_MANUAL','CARD','E_WALLET') AND bank_reference IS NOT NULL;

CREATE TRIGGER sale_bank_tender_guard BEFORE INSERT ON payments
WHEN NEW.method IN ('BANK_TRANSFER','QRIS_STATIC_MANUAL','CARD','E_WALLET') AND NEW.bank_reference IS NOT NULL
BEGIN
    SELECT CASE WHEN NOT EXISTS (
        SELECT 1 FROM sales_transactions s
        JOIN users u ON u.id=s.cashier_user_id AND u.active=1 AND u.role IN ('owner','admin','outlet_manager','supervisor')
        JOIN devices d ON d.id=s.device_id AND d.user_id=u.id AND d.revoked_at IS NULL
        WHERE s.id=NEW.transaction_id AND s.merchant_id=NEW.merchant_id AND s.outlet_id=NEW.outlet_id
          AND u.merchant_id=s.merchant_id AND u.outlet_id=s.outlet_id
          AND d.merchant_id=s.merchant_id AND d.outlet_id=s.outlet_id
          AND s.status='COMPLETED' AND ((s.payment_method='SPLIT' AND NEW.method='BANK_TRANSFER' AND NEW.amount_idr<s.grand_total_idr) OR (s.payment_method=NEW.method AND NEW.amount_idr=s.grand_total_idr)) AND NEW.verification_state='MANUALLY_CONFIRMED'
          AND NEW.amount_idr>0
    ) THEN RAISE(ABORT,'sale_bank_tender_ineligible') END;
END;

CREATE TRIGGER sale_bank_refund_guard BEFORE INSERT ON sale_bank_refunds
BEGIN
    SELECT CASE WHEN NOT EXISTS (
        SELECT 1 FROM sales_transactions s JOIN payments p ON p.transaction_id=s.id AND p.method IN ('BANK_TRANSFER','QRIS_STATIC_MANUAL','CARD','E_WALLET')
        JOIN users u ON u.id=NEW.recorded_by AND u.active=1 AND u.role IN ('owner','admin','outlet_manager','supervisor')
        JOIN devices d ON d.id=NEW.device_id AND d.user_id=u.id AND d.revoked_at IS NULL
        WHERE s.id=NEW.sale_id AND s.merchant_id=NEW.merchant_id AND s.outlet_id=NEW.outlet_id
          AND u.merchant_id=s.merchant_id AND u.outlet_id=s.outlet_id
          AND d.merchant_id=s.merchant_id AND d.outlet_id=s.outlet_id
          AND s.status='COMPLETED' AND s.payment_method<>'CASH' AND p.amount_idr=NEW.amount_idr
    ) THEN RAISE(ABORT,'sale_bank_refund_ineligible') END;
END;
CREATE TRIGGER sale_split_requires_bank_refund BEFORE UPDATE OF status ON sales_transactions
WHEN OLD.payment_method<>'CASH' AND OLD.status='COMPLETED' AND NEW.status='REFUNDED'
BEGIN
    SELECT CASE WHEN NOT EXISTS (
        SELECT 1 FROM sale_bank_refunds b WHERE b.sale_id=OLD.id
          AND b.merchant_id=OLD.merchant_id AND b.outlet_id=OLD.outlet_id
    ) THEN RAISE(ABORT,'sale_split_requires_bank_refund') END;
END;
