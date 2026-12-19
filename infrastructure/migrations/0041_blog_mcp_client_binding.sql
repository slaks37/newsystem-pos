-- Bind every Blog MCP grant to the OAuth client that created it, so an
-- authorization code or refresh token issued to one client (ChatGPT or Muse)
-- cannot be redeemed by the other. Existing grants predate the Muse client
-- and belong to the ChatGPT client.
ALTER TABLE blog_mcp_grants
  ADD COLUMN client_id TEXT NOT NULL DEFAULT 'new-system-blog';

CREATE INDEX idx_blog_mcp_grants_client_id
  ON blog_mcp_grants (client_id);
