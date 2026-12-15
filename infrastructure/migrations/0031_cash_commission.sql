ALTER TABLE installments ADD COLUMN method TEXT NOT NULL DEFAULT 'BANK' CHECK(method IN ('BANK','CASH'));
ALTER TABLE installments ADD COLUMN shift_id TEXT REFERENCES cashier_shifts(id);
ALTER TABLE installments ADD COLUMN device_id TEXT REFERENCES devices(id);

DROP TRIGGER post_deposit;
CREATE TRIGGER post_deposit AFTER INSERT ON installments
BEGIN
 SELECT CASE WHEN NOT EXISTS(SELECT 1 FROM deposits WHERE id=NEW.deposit AND settled IS NULL
 AND target>=(SELECT SUM(amount) FROM installments WHERE deposit=NEW.deposit))
 OR EXISTS(SELECT 1 FROM payments WHERE merchant_id=NEW.merchant_id AND outlet_id=NEW.outlet_id AND bank_reference=NEW.ref COLLATE NOCASE)
 THEN RAISE(ABORT,'invalid_deposit') END;
 INSERT OR IGNORE INTO accounts(id,merchant_id,code,name,category,created_at)
 VALUES('advance:'||NEW.merchant_id,NEW.merchant_id,'2200','Uang muka pelanggan','LIABILITY',NEW.created);
 INSERT INTO journal_entries VALUES('dp:'||NEW.id,NEW.merchant_id,NEW.outlet_id,'ADVANCE',NEW.deposit,CASE WHEN NEW.method='CASH' THEN 'Uang muka tunai' ELSE 'Uang muka via transfer' END,NEW.amount,NEW.amount,NEW.created);
 INSERT INTO journal_lines VALUES('dpd:'||NEW.id,NEW.merchant_id,NEW.outlet_id,'dp:'||NEW.id,CASE WHEN NEW.method='CASH' THEN '1000' ELSE '1100' END,NEW.amount,0);
 INSERT INTO journal_lines VALUES('dpc:'||NEW.id,NEW.merchant_id,NEW.outlet_id,'dp:'||NEW.id,'2200',0,NEW.amount);

 SELECT CASE WHEN NEW.method='CASH' AND (NEW.shift_id IS NULL OR NEW.device_id IS NULL)
 THEN RAISE(ABORT,'cashier_shift_not_eligible') END;
 INSERT INTO cashier_shift_entries(id,shift_id,merchant_id,outlet_id,actor_user_id,device_id,kind,amount_idr,note,created_at)
 SELECT 'advance:'||NEW.id,NEW.shift_id,NEW.merchant_id,NEW.outlet_id,NEW.actor,NEW.device_id,'DEPOSIT',NEW.amount,
        'DP tunai · '||NEW.ref,NEW.created WHERE NEW.method='CASH';
END;

-- Preserve the original rate and allocate its rupiah amount only once per receipt.
CREATE TABLE commission_splits(
 sale TEXT PRIMARY KEY REFERENCES earned_commissions(sale),
 actor TEXT NOT NULL REFERENCES users(id), created TEXT NOT NULL,
 parts TEXT NOT NULL CHECK(json_valid(parts) AND json_type(parts)='array' AND json_array_length(parts) BETWEEN 2 AND 20)
);
CREATE TRIGGER validate_split BEFORE INSERT ON commission_splits BEGIN
 SELECT CASE WHEN (SELECT SUM(json_extract(value,'$.bps')) FROM json_each(NEW.parts)) != 10000
 OR (SELECT COUNT(DISTINCT json_extract(value,'$.staff')) FROM json_each(NEW.parts)) != json_array_length(NEW.parts)
 OR EXISTS (SELECT 1 FROM json_each(NEW.parts) j WHERE json_type(j.value,'$.bps') IS NOT 'integer'
    OR json_extract(j.value,'$.bps') NOT BETWEEN 1 AND 9999
    OR NOT EXISTS (SELECT 1 FROM sales_transactions s JOIN users u ON u.merchant_id=s.merchant_id AND u.outlet_id=s.outlet_id
       WHERE s.id=NEW.sale AND s.status='COMPLETED' AND u.id=json_extract(j.value,'$.staff') AND u.active=1))
 THEN RAISE(ABORT,'invalid_commission_split') END;
END;

-- Round cumulative shares and subtract the preceding boundary so even Rp1 is conserved.
CREATE VIEW commission_allocations AS
WITH spans AS (
 SELECT c.sale,c.amount,json_extract(j.value,'$.staff') AS staff,json_extract(j.value,'$.bps') AS bps,
 SUM(json_extract(j.value,'$.bps')) OVER(PARTITION BY c.sale ORDER BY j.key) AS edge
 FROM commission_splits x JOIN earned_commissions c ON x.sale=c.sale JOIN json_each(x.parts) j
)
SELECT sale,staff,(amount/10000)*bps + ((amount%10000)*edge+5000)/10000
 - ((amount%10000)*(edge-bps)+5000)/10000 AS amount FROM spans
UNION ALL
SELECT sale,staff,amount FROM earned_commissions c WHERE NOT EXISTS(SELECT 1 FROM commission_splits x WHERE x.sale=c.sale);
