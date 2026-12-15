CREATE TABLE blog_mcp_grants (
 code_hash TEXT PRIMARY KEY,
 challenge TEXT NOT NULL,
 redirect_uri TEXT NOT NULL,
 code_expires INTEGER NOT NULL,
 access_hash TEXT UNIQUE,
 access_expires INTEGER,
 refresh_hash TEXT UNIQUE,
 grant_expires INTEGER NOT NULL
);
