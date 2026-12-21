ALTER TABLE blog_mcp_grants ADD COLUMN client_id TEXT NOT NULL DEFAULT 'new-system-blog';
CREATE TABLE blog_automation (
    id INTEGER PRIMARY KEY CHECK(id=1),
    enabled INTEGER NOT NULL DEFAULT 0 CHECK(enabled IN (0,1)),
    enabled_since INTEGER NOT NULL DEFAULT 0,
    pair_hash TEXT,
    pair_until INTEGER,
    last_check TEXT,
    last_error TEXT
);
INSERT INTO blog_automation(id) VALUES(1);
