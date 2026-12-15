-- Shared tickets carry only product ids and quantities. One device may claim the cart.
ALTER TABLE outlet_board ADD COLUMN cart TEXT;
ALTER TABLE outlet_board ADD COLUMN claimed_by TEXT;
CREATE TABLE recipes (
 merchant_id TEXT NOT NULL, outlet_id TEXT NOT NULL, menu TEXT NOT NULL REFERENCES products(id),
 ingredient TEXT NOT NULL REFERENCES products(id), milli INTEGER NOT NULL CHECK(milli BETWEEN 1 AND 100000000),
 PRIMARY KEY(merchant_id,outlet_id,menu,ingredient)
);
CREATE TABLE staff_rates (
 merchant_id TEXT NOT NULL, outlet_id TEXT NOT NULL, staff TEXT NOT NULL REFERENCES users(id),
 bps INTEGER NOT NULL CHECK(bps BETWEEN 0 AND 10000), PRIMARY KEY(merchant_id,outlet_id,staff)
);
CREATE TABLE earned_commissions (
 sale TEXT PRIMARY KEY REFERENCES sales_transactions(id), staff TEXT NOT NULL REFERENCES users(id),
 bps INTEGER NOT NULL, amount INTEGER NOT NULL CHECK(amount>=0)
);
CREATE TRIGGER commission_on_sale AFTER INSERT ON sales_transactions
BEGIN
 INSERT INTO earned_commissions(sale,staff,bps,amount)
 SELECT NEW.id,staff,bps,((NEW.subtotal_idr-NEW.discount_idr)/10000)*bps+
 (((NEW.subtotal_idr-NEW.discount_idr)%10000)*bps+5000)/10000 FROM staff_rates
 WHERE merchant_id=NEW.merchant_id AND outlet_id=NEW.outlet_id AND staff=NEW.cashier_user_id AND bps>0;
END;

CREATE TABLE salon_slots (
 id TEXT PRIMARY KEY, merchant_id TEXT NOT NULL, outlet_id TEXT NOT NULL, stylist TEXT NOT NULL COLLATE NOCASE,
 service TEXT NOT NULL, starts INTEGER NOT NULL, ends INTEGER NOT NULL CHECK(ends>starts),
 customer TEXT, phone TEXT, consent INTEGER NOT NULL DEFAULT 0, state TEXT NOT NULL DEFAULT 'open'
 CHECK(state IN ('open','requested','confirmed','cancelled')), delivery TEXT
);
CREATE INDEX salon_calendar ON salon_slots(merchant_id,outlet_id,starts,ends);
CREATE TABLE deposits (
 id TEXT PRIMARY KEY, merchant_id TEXT NOT NULL, outlet_id TEXT NOT NULL, label TEXT NOT NULL,
 target INTEGER NOT NULL CHECK(target BETWEEN 1 AND 1000000000000), created TEXT NOT NULL,
 settled TEXT UNIQUE REFERENCES sales_transactions(id), UNIQUE(merchant_id,outlet_id,id)
);
CREATE TABLE installments (
 id TEXT PRIMARY KEY, merchant_id TEXT NOT NULL, outlet_id TEXT NOT NULL,
 deposit TEXT NOT NULL, amount INTEGER NOT NULL CHECK(amount BETWEEN 1 AND 1000000000000),
 ref TEXT NOT NULL COLLATE NOCASE, actor TEXT NOT NULL REFERENCES users(id), created TEXT NOT NULL,
 FOREIGN KEY(merchant_id,outlet_id,deposit) REFERENCES deposits(merchant_id,outlet_id,id),
 UNIQUE(merchant_id,outlet_id,ref)
);
CREATE INDEX installments_account ON installments(deposit);
CREATE TRIGGER post_deposit AFTER INSERT ON installments
BEGIN
 SELECT CASE WHEN NOT EXISTS(SELECT 1 FROM deposits WHERE id=NEW.deposit AND settled IS NULL
 AND target>=(SELECT SUM(amount) FROM installments WHERE deposit=NEW.deposit))
 OR EXISTS(SELECT 1 FROM payments WHERE merchant_id=NEW.merchant_id AND outlet_id=NEW.outlet_id AND bank_reference=NEW.ref COLLATE NOCASE)
 THEN RAISE(ABORT,'invalid_deposit') END;
 INSERT OR IGNORE INTO accounts(id,merchant_id,code,name,category,created_at)
 VALUES('advance:'||NEW.merchant_id,NEW.merchant_id,'2200','Uang muka pelanggan','LIABILITY',NEW.created);
 INSERT INTO journal_entries VALUES('dp:'||NEW.id,NEW.merchant_id,NEW.outlet_id,'ADVANCE',NEW.deposit,'Uang muka via transfer',NEW.amount,NEW.amount,NEW.created);
 INSERT INTO journal_lines VALUES('dpd:'||NEW.id,NEW.merchant_id,NEW.outlet_id,'dp:'||NEW.id,'1100',NEW.amount,0);
 INSERT INTO journal_lines VALUES('dpc:'||NEW.id,NEW.merchant_id,NEW.outlet_id,'dp:'||NEW.id,'2200',0,NEW.amount);
END;
CREATE TRIGGER reserved_transfer BEFORE INSERT ON payments
WHEN NEW.bank_reference IS NOT NULL AND EXISTS(SELECT 1 FROM installments WHERE merchant_id=NEW.merchant_id AND outlet_id=NEW.outlet_id AND ref=NEW.bank_reference)
BEGIN SELECT RAISE(ABORT,'duplicate_transfer'); END;
-- Offset the bank leg of the standard sale journal, leaving one net bank receipt.
CREATE TRIGGER consume_deposit AFTER INSERT ON payments WHEN upper(substr(NEW.bank_reference,1,3))='NS:'
BEGIN
 SELECT CASE WHEN NEW.method!='BANK_TRANSFER' OR NOT EXISTS(
 SELECT 1 FROM deposits d JOIN sales_transactions s ON s.id=NEW.transaction_id
 WHERE d.id=substr(NEW.bank_reference,4) AND d.merchant_id=NEW.merchant_id AND d.outlet_id=NEW.outlet_id
 AND d.settled IS NULL AND d.target=s.grand_total_idr AND d.target=NEW.amount_idr
 AND d.target=(SELECT SUM(amount) FROM installments WHERE deposit=d.id))
 THEN RAISE(ABORT,'invalid_deposit_redemption') END;
 UPDATE deposits SET settled=NEW.transaction_id WHERE id=substr(NEW.bank_reference,4);
 INSERT INTO journal_entries VALUES('apply:'||NEW.id,NEW.merchant_id,NEW.outlet_id,'APPLY_ADVANCE',NEW.transaction_id,'Pelunasan dari uang muka',NEW.amount_idr,NEW.amount_idr,NEW.created_at);
 INSERT INTO journal_lines VALUES('applyd:'||NEW.id,NEW.merchant_id,NEW.outlet_id,'apply:'||NEW.id,'2200',NEW.amount_idr,0);
 INSERT INTO journal_lines VALUES('applyc:'||NEW.id,NEW.merchant_id,NEW.outlet_id,'apply:'||NEW.id,'1100',0,NEW.amount_idr);
END;
CREATE INDEX movement_sale_ref ON inventory_movements(merchant_id,outlet_id,reference_id,movement_type);
