-- WIB cohorts of confirmed cash sales, exclusive of tax, net of full refunds.
CREATE TABLE growth_daily_sales (
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    sale_day TEXT NOT NULL,
    sale_count INTEGER NOT NULL CHECK (sale_count >= 0),
    net_sales_idr INTEGER NOT NULL,
    PRIMARY KEY (merchant_id, sale_day)
);

-- First sale is a historical achievement. Refunds affect revenue but leave this evidence.
CREATE TABLE growth_xp_ledger (
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    rule_code TEXT NOT NULL,
    rule_version INTEGER NOT NULL CHECK (rule_version >= 1),
    evidence_sale_id TEXT NOT NULL REFERENCES sales_transactions(id),
    earned_at TEXT NOT NULL,
    xp INTEGER NOT NULL CHECK (xp > 0),
    PRIMARY KEY (merchant_id, rule_code)
);

CREATE TABLE growth_targets (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    created_by TEXT NOT NULL REFERENCES users(id),
    idempotency_key TEXT NOT NULL,
    label TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 80),
    target_idr INTEGER NOT NULL CHECK (target_idr BETWEEN 1 AND 1000000000000),
    starts_on TEXT NOT NULL,
    due_on TEXT NOT NULL CHECK (due_on >= starts_on),
    baseline_start TEXT NOT NULL,
    baseline_end TEXT NOT NULL,
    baseline_idr INTEGER,
    created_at TEXT NOT NULL,
    archived_at TEXT,
    UNIQUE (merchant_id, idempotency_key)
);
CREATE INDEX growth_active_targets ON growth_targets(merchant_id, created_at DESC, id)
    WHERE archived_at IS NULL;

INSERT INTO growth_daily_sales (merchant_id, sale_day, sale_count, net_sales_idr)
SELECT merchant_id, date(accepted_at, '+7 hours'), COUNT(*), SUM(grand_total_idr - tax_idr)
FROM sales_transactions
WHERE payment_method = 'CASH' AND status = 'COMPLETED' AND payment_verification = 'PAID_VERIFIED'
  AND reconciliation_required = 0 AND date(accepted_at, '+7 hours') IS NOT NULL
GROUP BY merchant_id, date(accepted_at, '+7 hours');

INSERT INTO growth_xp_ledger (merchant_id, rule_code, rule_version, evidence_sale_id, earned_at, xp)
SELECT merchant_id, 'first-sale', 1, id, accepted_at, 50
FROM (
    SELECT merchant_id, id, accepted_at,
           ROW_NUMBER() OVER (PARTITION BY merchant_id ORDER BY accepted_at, id) AS position
    FROM sales_transactions
    WHERE payment_method = 'CASH' AND grand_total_idr > 0 AND reconciliation_required = 0
      AND ((status = 'COMPLETED' AND payment_verification = 'PAID_VERIFIED')
           OR (status = 'REFUNDED' AND payment_verification = 'REFUNDED'))
)
WHERE position = 1;

CREATE TRIGGER growth_record_cash_sale
AFTER INSERT ON sales_transactions
WHEN NEW.payment_method = 'CASH' AND NEW.status = 'COMPLETED'
     AND NEW.payment_verification = 'PAID_VERIFIED' AND NEW.reconciliation_required = 0
     AND date(NEW.accepted_at, '+7 hours') IS NOT NULL
BEGIN
    INSERT INTO growth_daily_sales (merchant_id, sale_day, sale_count, net_sales_idr)
    VALUES (NEW.merchant_id, date(NEW.accepted_at, '+7 hours'), 1,
            NEW.grand_total_idr - NEW.tax_idr)
    ON CONFLICT (merchant_id, sale_day) DO UPDATE SET
        sale_count = sale_count + 1,
        net_sales_idr = net_sales_idr + excluded.net_sales_idr;

    INSERT INTO growth_xp_ledger (merchant_id, rule_code, rule_version, evidence_sale_id, earned_at, xp)
    SELECT NEW.merchant_id, 'first-sale', 1, NEW.id, NEW.accepted_at, 50
    WHERE NEW.grand_total_idr > 0 AND NOT EXISTS (
        SELECT 1 FROM growth_xp_ledger WHERE merchant_id = NEW.merchant_id AND rule_code = 'first-sale'
    )
    ON CONFLICT (merchant_id, rule_code) DO NOTHING;
END;

CREATE TRIGGER growth_reverse_cash_sale
AFTER UPDATE OF status ON sales_transactions
WHEN OLD.payment_method = 'CASH' AND OLD.status = 'COMPLETED'
     AND OLD.payment_verification = 'PAID_VERIFIED' AND OLD.reconciliation_required = 0
     AND NEW.status = 'REFUNDED'
BEGIN
    UPDATE growth_daily_sales
    SET sale_count = sale_count - 1,
        net_sales_idr = net_sales_idr - (OLD.grand_total_idr - OLD.tax_idr)
    WHERE merchant_id = OLD.merchant_id AND sale_day = date(OLD.accepted_at, '+7 hours');
END;
