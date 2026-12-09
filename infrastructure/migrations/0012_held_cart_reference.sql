ALTER TABLE sales_transactions ADD COLUMN held_cart_id TEXT
    CHECK (held_cart_id IS NULL OR held_cart_id = id);
