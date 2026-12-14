ALTER TABLE products ADD COLUMN is_service INTEGER NOT NULL DEFAULT 0 CHECK(is_service IN (0,1));
CREATE TRIGGER service_no_inventory BEFORE INSERT ON inventory_movements
WHEN EXISTS (SELECT 1 FROM products p WHERE p.id=NEW.product_id AND p.is_service=1)
BEGIN SELECT RAISE(ABORT,'service_has_no_inventory'); END;
