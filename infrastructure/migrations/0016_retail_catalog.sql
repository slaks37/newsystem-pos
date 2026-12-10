-- Preserve the original sector CHECK and historical customer data.
ALTER TABLE merchants ADD COLUMN retail_format TEXT CHECK (retail_format IS NULL OR (retail_format = 'minimarket' AND sector = 'retail'));
ALTER TABLE products ADD COLUMN brand TEXT;
ALTER TABLE products ADD COLUMN item_code TEXT;
CREATE UNIQUE INDEX product_item_code_unique
    ON products(merchant_id, outlet_id, item_code COLLATE NOCASE) WHERE item_code IS NOT NULL;
CREATE INDEX product_sku_folded_lookup ON products(merchant_id, outlet_id, sku COLLATE NOCASE);
