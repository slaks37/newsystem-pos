ALTER TABLE purchase_receipts ADD COLUMN due_on TEXT;
CREATE INDEX supplier_receipt_due_on ON purchase_receipts(due_on) WHERE due_on IS NOT NULL;
CREATE TABLE supplier_product_codes (
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    supplier_id TEXT NOT NULL REFERENCES suppliers(id),
    supplier_sku TEXT NOT NULL COLLATE NOCASE,
    product_id TEXT NOT NULL REFERENCES products(id),
    PRIMARY KEY (merchant_id, outlet_id, supplier_id, supplier_sku)
);

ALTER TABLE purchase_receipts ADD COLUMN prevent_duplicate_reference INTEGER NOT NULL DEFAULT 0
    CHECK (prevent_duplicate_reference IN (0,1));
CREATE INDEX purchase_receipt_reference ON purchase_receipts(document_reference COLLATE NOCASE);
CREATE TRIGGER purchase_receipt_unique_supplier_document BEFORE INSERT ON purchase_receipts
WHEN EXISTS (
    SELECT 1 FROM purchase_orders o
    JOIN purchase_orders prior ON prior.merchant_id=o.merchant_id AND prior.outlet_id=o.outlet_id
        AND prior.supplier_id=o.supplier_id
    JOIN purchase_receipts r ON r.order_id=prior.id
    WHERE o.id=NEW.order_id AND r.document_reference=NEW.document_reference COLLATE NOCASE
      AND (NEW.prevent_duplicate_reference=1 OR r.prevent_duplicate_reference=1)
)
BEGIN
    SELECT RAISE(ABORT, 'purchase_document_already_received');
END;
