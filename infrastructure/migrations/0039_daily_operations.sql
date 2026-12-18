CREATE TABLE outlet_promos (
 merchant_id TEXT NOT NULL, outlet_id TEXT NOT NULL, code TEXT NOT NULL,
 amount INTEGER NOT NULL CHECK(amount>0), minimum INTEGER NOT NULL CHECK(minimum>=0),
 first_product TEXT, second_product TEXT,
 PRIMARY KEY(merchant_id,outlet_id,code)
);
CREATE TABLE customer_contacts (
 merchant_id TEXT NOT NULL, outlet_id TEXT NOT NULL, customer_id TEXT NOT NULL,
 id TEXT NOT NULL, actor_id TEXT NOT NULL, recorded_at TEXT NOT NULL,
 message TEXT NOT NULL, follow_up TEXT,
 PRIMARY KEY(merchant_id,outlet_id,id)
);
CREATE INDEX contacts_by_customer ON customer_contacts(merchant_id,outlet_id,customer_id,recorded_at DESC,id DESC);
CREATE INDEX crm_sales ON sales_transactions(merchant_id,outlet_id,customer_id,accepted_at DESC);
