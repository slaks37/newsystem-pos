CREATE TABLE outlet_board (
 merchant_id TEXT NOT NULL, outlet_id TEXT NOT NULL, id TEXT NOT NULL,
 creator TEXT NOT NULL, note TEXT NOT NULL, items TEXT NOT NULL,
 step INTEGER NOT NULL CHECK(step BETWEEN 0 AND last_step),
 last_step INTEGER NOT NULL CHECK(last_step IN (1,3,5)),
 created TEXT NOT NULL, closed INTEGER NOT NULL DEFAULT 0,
 PRIMARY KEY(merchant_id,outlet_id,id)
);
CREATE INDEX outlet_board_active ON outlet_board(merchant_id,outlet_id,closed,created);
