-- Blog MCP client binding + direct publish, media/video, verified real-feature
-- asset registry, and Threads autopost queue.
--
-- Bind every Blog MCP grant to the OAuth client that created it, so an
-- authorization code or refresh token issued to one client (ChatGPT or Muse)
-- cannot be redeemed by the other. Existing grants predate the Muse client
-- and belong to the ChatGPT client with draft-only scope.
ALTER TABLE blog_mcp_grants
  ADD COLUMN client_id TEXT NOT NULL DEFAULT 'new-system-blog';
ALTER TABLE blog_mcp_grants
  ADD COLUMN scopes TEXT NOT NULL DEFAULT 'blog:draft';
-- Muse grants are approved by a logged-in platform user (login + MFA) and are
-- bound to that user; ChatGPT pairing-key grants keep this NULL and can never
-- hold blog:publish.
ALTER TABLE blog_mcp_grants ADD COLUMN platform_user_id TEXT;
ALTER TABLE blog_mcp_grants ADD COLUMN created_at INTEGER;
ALTER TABLE blog_mcp_grants ADD COLUMN revoked_at INTEGER;
ALTER TABLE blog_mcp_grants ADD COLUMN last_used_at INTEGER;

CREATE INDEX idx_blog_mcp_grants_client_id
  ON blog_mcp_grants (client_id);
CREATE INDEX idx_blog_mcp_grants_platform_user
  ON blog_mcp_grants (platform_user_id);

-- Idempotency ledger for mutating MCP tools. One row per
-- (client, platform user, tool, idempotency key); request_hash detects key
-- reuse with a different payload, result_json replays the original result.
CREATE TABLE blog_mcp_operations (
  id TEXT PRIMARY KEY,
  client_id TEXT NOT NULL,
  platform_user_id TEXT NOT NULL DEFAULT '',
  tool TEXT NOT NULL,
  idempotency_key TEXT NOT NULL,
  request_hash TEXT NOT NULL,
  content_id TEXT,
  result_json TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  UNIQUE (client_id, platform_user_id, tool, idempotency_key)
);
CREATE INDEX idx_blog_mcp_operations_created
  ON blog_mcp_operations (client_id, platform_user_id, tool, created_at);

-- Append-only audit trail for MCP editorial actions (draft, publish,
-- unpublish, attach video) including the QA attestation supplied by the
-- caller. Triggers below make UPDATE/DELETE fail at the database level.
CREATE TABLE blog_mcp_audit_logs (
  id TEXT PRIMARY KEY,
  client_id TEXT NOT NULL,
  platform_user_id TEXT,
  tool TEXT NOT NULL,
  content_id TEXT,
  operation_id TEXT,
  detail_json TEXT NOT NULL DEFAULT '{}',
  created_at INTEGER NOT NULL
);
CREATE INDEX idx_blog_mcp_audit_content
  ON blog_mcp_audit_logs (content_id, created_at);
CREATE TRIGGER blog_mcp_audit_no_update
BEFORE UPDATE ON blog_mcp_audit_logs
BEGIN SELECT RAISE(ABORT, 'blog_mcp_audit_logs is append-only'); END;
CREATE TRIGGER blog_mcp_audit_no_delete
BEFORE DELETE ON blog_mcp_audit_logs
BEGIN SELECT RAISE(ABORT, 'blog_mcp_audit_logs is append-only'); END;

-- Self-hosted media (images, posters, vertical videos). Bytes live in the R2
-- bucket bound as MEDIA; this table is the registry. public=1 rows are served
-- unauthenticated at /media/{id} (required by Threads and blog embeds).
CREATE TABLE media_assets (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('image', 'video', 'poster', 'captions')),
  content_type TEXT NOT NULL,
  byte_size INTEGER NOT NULL,
  sha256 TEXT NOT NULL,
  r2_key TEXT NOT NULL UNIQUE,
  width INTEGER,
  height INTEGER,
  duration_seconds REAL,
  public INTEGER NOT NULL DEFAULT 0,
  created_by TEXT,
  created_at INTEGER NOT NULL
);
CREATE INDEX idx_media_assets_sha256 ON media_assets (sha256);

-- One attached video (with poster + transcript) per article.
CREATE TABLE content_media (
  content_id TEXT PRIMARY KEY,
  video_media_id TEXT NOT NULL REFERENCES media_assets (id),
  poster_media_id TEXT REFERENCES media_assets (id),
  transcript TEXT NOT NULL DEFAULT '',
  feature_keys TEXT NOT NULL DEFAULT '[]',
  qa_json TEXT NOT NULL DEFAULT '{}',
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

-- Verified real-feature asset library. Content that claims or shows a
-- NewSystem POS feature must reference a feature_key with a verified row
-- here (real screenshot/recording from the app, never generic/fake UI).
-- Rows start unverified; verified_at + verified_by are set only after a
-- human confirms the asset shows the real feature.
CREATE TABLE feature_assets (
  id TEXT PRIMARY KEY,
  feature_key TEXT NOT NULL,
  media_id TEXT REFERENCES media_assets (id),
  file_path TEXT,
  asset_kind TEXT NOT NULL CHECK (asset_kind IN ('screenshot', 'recording')),
  source TEXT NOT NULL,
  sha256 TEXT,
  verified_at INTEGER,
  verified_by TEXT,
  -- Provenance for clips/screenshots cut from a long source recording
  -- (e.g. the owner's full app tutorial): never publish the source whole.
  source_video TEXT,
  start_ms INTEGER,
  end_ms INTEGER,
  variant_key TEXT,
  experiment_id TEXT,
  metrics_json TEXT NOT NULL DEFAULT '{}',
  created_at INTEGER NOT NULL,
  CHECK (media_id IS NOT NULL OR file_path IS NOT NULL),
  CHECK (end_ms IS NULL OR start_ms IS NULL OR end_ms > start_ms)
);
CREATE INDEX idx_feature_assets_key
  ON feature_assets (feature_key, verified_at);

-- Threads account token, encrypted at rest (AES-256-GCM, key derived from the
-- TOKEN_ENCRYPTION_KEY Worker secret; ciphertext is base64url iv||ciphertext).
CREATE TABLE threads_accounts (
  id TEXT PRIMARY KEY,
  threads_user_id TEXT NOT NULL,
  username TEXT NOT NULL,
  token_ciphertext TEXT NOT NULL,
  token_issued_at INTEGER NOT NULL,
  token_expires_at INTEGER NOT NULL,
  last_refreshed_at INTEGER,
  revoked_at INTEGER,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

-- Short-lived OAuth state for the Threads connect flow (hashed at rest).
CREATE TABLE threads_oauth_states (
  state_hash TEXT PRIMARY KEY,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL,
  used_at INTEGER
);

-- Threads autopost queue with a persisted state machine so a Worker restart
-- or container expiry resumes instead of double-posting.
CREATE TABLE threads_autopost_jobs (
  id TEXT PRIMARY KEY,
  idempotency_key TEXT NOT NULL UNIQUE,
  caption TEXT NOT NULL,
  format TEXT NOT NULL DEFAULT 'carousel' CHECK (format IN ('carousel', 'reels_video', 'image', 'text')),
  scenario_key TEXT,
  asset_ids TEXT NOT NULL DEFAULT '[]',
  voiceover_status TEXT NOT NULL DEFAULT 'not_applicable'
    CHECK (voiceover_status IN ('not_applicable', 'present', 'missing')),
  subtitle_status TEXT NOT NULL DEFAULT 'not_applicable'
    CHECK (subtitle_status IN ('not_applicable', 'present', 'missing')),
  media_json TEXT NOT NULL,
  feature_keys TEXT NOT NULL DEFAULT '[]',
  qa_json TEXT NOT NULL DEFAULT '{}',
  state TEXT NOT NULL DEFAULT 'queued' CHECK (state IN (
    'queued', 'validating', 'creating_children', 'children_ready',
    'creating_parent', 'parent_ready', 'publishing', 'published',
    'retryable_failed', 'terminal_failed', 'quota_deferred',
    'paused_auth', 'unknown_publish'
  )),
  child_container_ids TEXT NOT NULL DEFAULT '[]',
  parent_container_id TEXT,
  published_id TEXT,
  published_url TEXT,
  attempts INTEGER NOT NULL DEFAULT 0,
  next_attempt_at INTEGER NOT NULL DEFAULT 0,
  lease_until INTEGER NOT NULL DEFAULT 0,
  last_error TEXT,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE INDEX idx_threads_jobs_scenario
  ON threads_autopost_jobs (scenario_key, created_at);
CREATE INDEX idx_threads_jobs_due
  ON threads_autopost_jobs (state, next_attempt_at, created_at);

-- Scene index over long source recordings: each row is one cuttable scene
-- mapped to a feature + scenario. sensitive_data_qa records that on-screen
-- names/emails/numbers/revenue/customer data were blurred, cropped out, or
-- the scene was rejected before any clip derived from it may be verified.
CREATE TABLE feature_asset_scenes (
  id TEXT PRIMARY KEY,
  feature_key TEXT NOT NULL,
  source_video TEXT NOT NULL,
  start_ms INTEGER NOT NULL,
  end_ms INTEGER NOT NULL,
  transcript TEXT NOT NULL DEFAULT '',
  scenario_key TEXT,
  sensitive_data_qa TEXT NOT NULL DEFAULT 'pending'
    CHECK (sensitive_data_qa IN ('pending', 'clean', 'blurred', 'cropped', 'rejected')),
  created_at INTEGER NOT NULL,
  CHECK (end_ms > start_ms)
);
CREATE INDEX idx_feature_scenes_key
  ON feature_asset_scenes (feature_key, scenario_key);

-- A/B variant metrics per published piece (hook/voiceover/cover/duration
-- variants). Winner selection uses views, watch time/retention, likes,
-- comments, shares, saves, and CTA clicks when available.
CREATE TABLE content_metrics (
  id TEXT PRIMARY KEY,
  channel TEXT NOT NULL CHECK (channel IN ('instagram', 'threads', 'blog', 'youtube')),
  external_id TEXT,
  content_id TEXT,
  threads_job_id TEXT,
  variant_key TEXT,
  experiment_id TEXT,
  scenario_key TEXT,
  views INTEGER,
  watch_time_seconds REAL,
  retention_pct REAL,
  likes INTEGER,
  comments INTEGER,
  shares INTEGER,
  saves INTEGER,
  cta_clicks INTEGER,
  recorded_at INTEGER NOT NULL
);
CREATE INDEX idx_content_metrics_experiment
  ON content_metrics (experiment_id, variant_key, recorded_at);
