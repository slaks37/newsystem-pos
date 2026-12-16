-- New System POS D1 Migration 0002: Extended Digital Ecosystem
-- Adds Content Studio CMS, SEO, Business Academy, Marketing Automation Workflows,
-- Remote Personal Merchant MCP (OAuth 2.1 PKCE), Platform Control Center,
-- Controlled Support Access Grants, Privileged Audit Logs, and Privacy-Preserving Market Intelligence.
-- Non-destructive forward migration preserving all 0001 transactional tables.

PRAGMA foreign_keys = ON;

-- 1. Merchant Data Governance Preferences (UU PDP No. 27/2022 explicit opt-in)
CREATE TABLE IF NOT EXISTS merchant_data_preferences (
    merchant_id TEXT PRIMARY KEY NOT NULL REFERENCES merchants(id),
    analytics_opt_in INTEGER NOT NULL DEFAULT 0 CHECK (analytics_opt_in IN (0, 1)),
    ai_assistant_opt_in INTEGER NOT NULL DEFAULT 0 CHECK (ai_assistant_opt_in IN (0, 1)),
    updated_at TEXT NOT NULL
);

-- 2. Isolated Platform Administration & Marketing Accounts (never shared with merchant users)
CREATE TABLE IF NOT EXISTS platform_users (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    email TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN (
        'platform_owner', 'platform_admin', 'support_agent', 'security_analyst',
        'finance_admin', 'market_research_analyst', 'marketing_admin',
        'content_editor', 'content_writer', 'content_publisher', 'devops_engineer'
    )),
    mfa_enrolled INTEGER NOT NULL DEFAULT 0 CHECK (mfa_enrolled IN (0, 1)),
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS platform_sessions (
    id TEXT PRIMARY KEY NOT NULL,
    platform_user_id TEXT NOT NULL REFERENCES platform_users(id),
    expires_at TEXT NOT NULL,
    revoked_at TEXT,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_platform_sessions_user ON platform_sessions(platform_user_id);

-- 3. Controlled Support Access Grants & Immutable Privileged Access Audit Log
CREATE TABLE IF NOT EXISTS support_access_grants (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT REFERENCES outlets(id),
    support_user_id TEXT NOT NULL REFERENCES platform_users(id),
    granted_by_user_id TEXT NOT NULL REFERENCES platform_users(id),
    purpose TEXT NOT NULL,
    read_only INTEGER NOT NULL DEFAULT 1 CHECK (read_only IN (0, 1)),
    expires_at TEXT NOT NULL,
    revoked_at TEXT,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_support_grants_lookup ON support_access_grants(support_user_id, merchant_id, revoked_at);

CREATE TABLE IF NOT EXISTS privileged_access_logs (
    id TEXT PRIMARY KEY NOT NULL,
    actor_user_id TEXT NOT NULL REFERENCES platform_users(id),
    actor_role TEXT NOT NULL,
    action TEXT NOT NULL,
    purpose TEXT NOT NULL,
    merchant_id TEXT,
    outlet_id TEXT,
    entity_id TEXT,
    grant_id TEXT,
    exported INTEGER NOT NULL DEFAULT 0 CHECK (exported IN (0, 1)),
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_priv_audit_time ON privileged_access_logs(created_at DESC);

-- 4. Headless CMS, Revisions, Redirects & SEO Center
CREATE TABLE IF NOT EXISTS content_items (
    id TEXT PRIMARY KEY NOT NULL,
    slug TEXT NOT NULL UNIQUE,
    content_type TEXT NOT NULL CHECK (content_type IN (
        'BLOG_ARTICLE', 'BUSINESS_NEWS', 'GUIDE', 'HELP_ARTICLE',
        'CASE_STUDY', 'TEMPLATE', 'LANDING_PAGE', 'SOCIAL_POST', 'NEWSLETTER'
    )),
    title TEXT NOT NULL,
    excerpt TEXT NOT NULL,
    body_markdown TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT 'Keuangan UMKM',
    tags_json TEXT NOT NULL DEFAULT '[]',
    author_user_id TEXT NOT NULL,
    author_name TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'DRAFT' CHECK (status IN (
        'DRAFT', 'IN_REVIEW', 'REVISION_REQUIRED', 'APPROVED',
        'SCHEDULED', 'PUBLISHED', 'UNPUBLISHED', 'ARCHIVED'
    )),
    seo_title TEXT,
    seo_description TEXT,
    canonical_url TEXT,
    scheduled_at TEXT,
    published_at TEXT,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_content_status_type ON content_items(status, content_type, published_at DESC);

CREATE TABLE IF NOT EXISTS content_revisions (
    id TEXT PRIMARY KEY NOT NULL,
    content_id TEXT NOT NULL REFERENCES content_items(id),
    version INTEGER NOT NULL,
    title TEXT NOT NULL,
    body_markdown TEXT NOT NULL,
    edited_by TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_content_revisions_item ON content_revisions(content_id, version DESC);

CREATE TABLE IF NOT EXISTS content_redirects (
    id TEXT PRIMARY KEY NOT NULL,
    from_path TEXT NOT NULL UNIQUE,
    to_path TEXT NOT NULL,
    status_code INTEGER NOT NULL DEFAULT 301 CHECK (status_code IN (301, 302)),
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS seo_keywords (
    id TEXT PRIMARY KEY NOT NULL,
    keyword TEXT NOT NULL UNIQUE,
    intent TEXT NOT NULL DEFAULT 'informational',
    cluster TEXT NOT NULL DEFAULT 'Umum',
    target_path TEXT,
    notes TEXT,
    created_at TEXT NOT NULL
);

-- 5. Business Academy (Courses, Public/Member Lessons, Quizzes & Progress)
CREATE TABLE IF NOT EXISTS academy_courses (
    id TEXT PRIMARY KEY NOT NULL,
    slug TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    category TEXT NOT NULL,
    description TEXT NOT NULL,
    level TEXT NOT NULL DEFAULT 'Pemula',
    published INTEGER NOT NULL DEFAULT 0 CHECK (published IN (0, 1)),
    created_by TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS academy_lessons (
    id TEXT PRIMARY KEY NOT NULL,
    course_id TEXT NOT NULL REFERENCES academy_courses(id),
    slug TEXT NOT NULL,
    title TEXT NOT NULL,
    summary TEXT NOT NULL,
    body_markdown TEXT NOT NULL,
    access_level TEXT NOT NULL DEFAULT 'PUBLIC' CHECK (access_level IN ('PUBLIC', 'MEMBER')),
    sort_order INTEGER NOT NULL DEFAULT 1,
    published INTEGER NOT NULL DEFAULT 0 CHECK (published IN (0, 1)),
    quiz_json TEXT NOT NULL DEFAULT '[]',
    passing_score_pct INTEGER NOT NULL DEFAULT 70 CHECK (passing_score_pct BETWEEN 0 AND 100),
    published_at TEXT,
    updated_at TEXT NOT NULL,
    UNIQUE (course_id, slug)
);
CREATE INDEX IF NOT EXISTS idx_lessons_course ON academy_lessons(course_id, sort_order ASC);

CREATE TABLE IF NOT EXISTS academy_progress (
    id TEXT PRIMARY KEY NOT NULL,
    learner_id TEXT NOT NULL,
    course_id TEXT NOT NULL REFERENCES academy_courses(id),
    lesson_id TEXT NOT NULL REFERENCES academy_lessons(id),
    completed INTEGER NOT NULL DEFAULT 0 CHECK (completed IN (0, 1)),
    quiz_score_pct INTEGER,
    quiz_passed INTEGER NOT NULL DEFAULT 0 CHECK (quiz_passed IN (0, 1)),
    updated_at TEXT NOT NULL,
    UNIQUE (learner_id, lesson_id)
);

-- 6. Marketing Automation Workflows (Idempotent + Human Approval Gate)
CREATE TABLE IF NOT EXISTS marketing_workflows (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    trigger_kind TEXT NOT NULL,
    definition_json TEXT NOT NULL,
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    daily_execution_limit INTEGER NOT NULL DEFAULT 10 CHECK (daily_execution_limit > 0),
    created_by TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS workflow_executions (
    id TEXT PRIMARY KEY NOT NULL,
    workflow_id TEXT NOT NULL REFERENCES marketing_workflows(id),
    idempotency_key TEXT NOT NULL,
    dry_run INTEGER NOT NULL DEFAULT 0 CHECK (dry_run IN (0, 1)),
    status TEXT NOT NULL CHECK (status IN ('RUNNING', 'AWAITING_APPROVAL', 'COMPLETED', 'FAILED', 'PAUSED_QUOTA')),
    result_json TEXT NOT NULL DEFAULT '{}',
    created_by TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (workflow_id, idempotency_key)
);
CREATE INDEX IF NOT EXISTS idx_wf_exec_workflow_day ON workflow_executions(workflow_id, created_at DESC);

-- 7. Personal Merchant Remote MCP (OAuth 2.1 PKCE + SHA-256 Hashed Tokens + Draft POs)
CREATE TABLE IF NOT EXISTS mcp_oauth_codes (
    code TEXT PRIMARY KEY NOT NULL,
    client_id TEXT NOT NULL,
    client_name TEXT NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    user_id TEXT NOT NULL REFERENCES users(id),
    role TEXT NOT NULL,
    granted_scopes_json TEXT NOT NULL,
    code_challenge TEXT NOT NULL,
    expires_at TEXT NOT NULL,
    consumed_at TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS mcp_connections (
    id TEXT PRIMARY KEY NOT NULL,
    client_id TEXT NOT NULL,
    client_name TEXT NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    user_id TEXT NOT NULL REFERENCES users(id),
    role TEXT NOT NULL,
    granted_scopes_json TEXT NOT NULL,
    token_hash TEXT NOT NULL UNIQUE,
    expires_at TEXT NOT NULL,
    revoked_at TEXT,
    call_count INTEGER NOT NULL DEFAULT 0,
    daily_limit INTEGER NOT NULL DEFAULT 500,
    last_used_at TEXT,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_mcp_conn_merchant ON mcp_connections(merchant_id, user_id, revoked_at);

CREATE TABLE IF NOT EXISTS mcp_tool_audit_logs (
    id TEXT PRIMARY KEY NOT NULL,
    connection_id TEXT NOT NULL REFERENCES mcp_connections(id),
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    user_id TEXT NOT NULL,
    tool_name TEXT NOT NULL,
    status TEXT NOT NULL,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_mcp_audit_merchant ON mcp_tool_audit_logs(merchant_id, created_at DESC);

-- Draft-only Purchase Orders created via MCP `draft_purchase_order` (never mutates stock/journals directly)
CREATE TABLE IF NOT EXISTS purchase_order_drafts (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    outlet_id TEXT NOT NULL REFERENCES outlets(id),
    product_id TEXT NOT NULL REFERENCES products(id),
    supplier_name TEXT NOT NULL,
    quantity_units INTEGER NOT NULL CHECK (quantity_units > 0),
    status TEXT NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT', 'APPROVED', 'REJECTED')),
    created_by TEXT NOT NULL,
    source TEXT NOT NULL DEFAULT 'MCP_DRAFT',
    note TEXT,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_po_drafts_merchant ON purchase_order_drafts(merchant_id, outlet_id, created_at DESC);

-- 8. Privacy-Preserving Product Taxonomy Mappings (never mutates products.name)
CREATE TABLE IF NOT EXISTS product_taxonomy_mappings (
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    product_id TEXT NOT NULL REFERENCES products(id),
    original_name TEXT NOT NULL,
    normalized_name TEXT NOT NULL,
    standard_category TEXT NOT NULL,
    standard_subcategory TEXT NOT NULL,
    confidence_bps INTEGER NOT NULL,
    taxonomy_version TEXT NOT NULL,
    needs_manual_review INTEGER NOT NULL DEFAULT 0 CHECK (needs_manual_review IN (0, 1)),
    updated_at TEXT NOT NULL,
    PRIMARY KEY (merchant_id, product_id)
);
