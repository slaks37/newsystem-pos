ALTER TABLE payments ADD COLUMN bank_reference TEXT;
CREATE UNIQUE INDEX payments_bank_reference ON payments(merchant_id,outlet_id,bank_reference COLLATE NOCASE)
WHERE method='BANK_TRANSFER' AND bank_reference IS NOT NULL;
CREATE UNIQUE INDEX payments_one_bank_per_sale ON payments(transaction_id)
WHERE method='BANK_TRANSFER' AND bank_reference IS NOT NULL;

CREATE TRIGGER sale_bank_tender_guard BEFORE INSERT ON payments
WHEN NEW.method='BANK_TRANSFER' AND NEW.bank_reference IS NOT NULL
BEGIN
    SELECT CASE WHEN NOT EXISTS (
        SELECT 1 FROM sales_transactions s
        JOIN users u ON u.id=s.cashier_user_id AND u.active=1 AND u.role IN ('owner','admin','outlet_manager','supervisor')
        JOIN devices d ON d.id=s.device_id AND d.user_id=u.id AND d.revoked_at IS NULL
        WHERE s.id=NEW.transaction_id AND s.merchant_id=NEW.merchant_id AND s.outlet_id=NEW.outlet_id
          AND u.merchant_id=s.merchant_id AND u.outlet_id=s.outlet_id
          AND d.merchant_id=s.merchant_id AND d.outlet_id=s.outlet_id
          AND s.status='COMPLETED' AND s.payment_method='SPLIT' AND NEW.verification_state='MANUALLY_CONFIRMED'
          AND NEW.amount_idr>0 AND NEW.amount_idr<s.grand_total_idr
    ) THEN RAISE(ABORT,'sale_bank_tender_ineligible') END;
END;

CREATE TABLE sale_bank_refunds (
    sale_id TEXT PRIMARY KEY NOT NULL REFERENCES sales_transactions(id),
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    bank_reference TEXT NOT NULL COLLATE NOCASE CHECK (length(bank_reference) BETWEEN 1 AND 100),
    amount_idr INTEGER NOT NULL CHECK (amount_idr>0),
    recorded_by TEXT NOT NULL REFERENCES users(id),
    device_id TEXT NOT NULL REFERENCES devices(id),
    recorded_at TEXT NOT NULL,
    UNIQUE (merchant_id,outlet_id,bank_reference)
);
CREATE TRIGGER sale_bank_refund_guard BEFORE INSERT ON sale_bank_refunds
BEGIN
    SELECT CASE WHEN NOT EXISTS (
        SELECT 1 FROM sales_transactions s JOIN payments p ON p.transaction_id=s.id AND p.method='BANK_TRANSFER'
        JOIN users u ON u.id=NEW.recorded_by AND u.active=1 AND u.role IN ('owner','admin','outlet_manager','supervisor')
        JOIN devices d ON d.id=NEW.device_id AND d.user_id=u.id AND d.revoked_at IS NULL
        WHERE s.id=NEW.sale_id AND s.merchant_id=NEW.merchant_id AND s.outlet_id=NEW.outlet_id
          AND u.merchant_id=s.merchant_id AND u.outlet_id=s.outlet_id
          AND d.merchant_id=s.merchant_id AND d.outlet_id=s.outlet_id
          AND s.status='COMPLETED' AND s.payment_method='SPLIT' AND p.amount_idr=NEW.amount_idr
    ) THEN RAISE(ABORT,'sale_bank_refund_ineligible') END;
END;
CREATE TRIGGER sale_split_requires_bank_refund BEFORE UPDATE OF status ON sales_transactions
WHEN OLD.payment_method='SPLIT' AND OLD.status='COMPLETED' AND NEW.status='REFUNDED'
BEGIN
    SELECT CASE WHEN NOT EXISTS (
        SELECT 1 FROM sale_bank_refunds b WHERE b.sale_id=OLD.id
          AND b.merchant_id=OLD.merchant_id AND b.outlet_id=OLD.outlet_id
    ) THEN RAISE(ABORT,'sale_split_requires_bank_refund') END;
END;
CREATE TRIGGER sale_bank_refunds_append_only_update BEFORE UPDATE ON sale_bank_refunds
BEGIN SELECT RAISE(ABORT,'sale_bank_refunds_append_only'); END;
CREATE TRIGGER sale_bank_refunds_append_only_delete BEFORE DELETE ON sale_bank_refunds
BEGIN SELECT RAISE(ABORT,'sale_bank_refunds_append_only'); END;
