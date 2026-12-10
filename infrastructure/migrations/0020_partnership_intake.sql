CREATE TABLE partnership_applications (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    owner_id TEXT NOT NULL REFERENCES users(id),
    merchant_name TEXT NOT NULL,
    title TEXT NOT NULL CHECK(length(title) BETWEEN 1 AND 100),
    goals TEXT NOT NULL CHECK(length(goals) BETWEEN 1 AND 1000),
    aim TEXT NOT NULL CHECK(aim IN ('mentoring','commercial_collaboration','growth_review')),
    status TEXT NOT NULL DEFAULT 'draft' CHECK(status IN (
        'draft','submitted','screening','needs_info','interview','due_diligence',
        'recommended','declined','withdrawn','closed'
    )),
    reviewer_id TEXT REFERENCES platform_users(id),
    public_message TEXT,
    internal_note TEXT,
    revision INTEGER NOT NULL DEFAULT 1 CHECK(revision>=1),
    mutation_key TEXT,
    actor_domain TEXT NOT NULL CHECK(actor_domain IN ('merchant','platform')),
    actor_id TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX partnership_merchant_cases ON partnership_applications(merchant_id,updated_at DESC,id DESC);
CREATE INDEX partnership_review_cases ON partnership_applications(reviewer_id,updated_at DESC,id DESC);

CREATE TABLE partnership_events (
    application_id TEXT NOT NULL REFERENCES partnership_applications(id),
    revision INTEGER NOT NULL,
    status TEXT NOT NULL,
    actor_domain TEXT NOT NULL CHECK(actor_domain IN ('merchant','platform')),
    actor_id TEXT NOT NULL,
    public_message TEXT,
    internal_note TEXT,
    created_at TEXT NOT NULL,
    PRIMARY KEY (application_id,revision)
);

CREATE TABLE partnership_consents (
    id TEXT PRIMARY KEY NOT NULL,
    application_id TEXT NOT NULL REFERENCES partnership_applications(id),
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    granted_by TEXT NOT NULL REFERENCES users(id),
    recipient_id TEXT NOT NULL REFERENCES platform_users(id),
    purpose TEXT NOT NULL CHECK(purpose='partnership_evaluation'),
    policy_version TEXT NOT NULL,
    scopes_json TEXT NOT NULL CHECK(json_valid(scopes_json) AND json_type(scopes_json)='array'
        AND json_array_length(scopes_json) BETWEEN 1 AND 2),
    granted_at TEXT NOT NULL,
    expires_at TEXT NOT NULL CHECK(expires_at > granted_at),
    revoked_at TEXT,
    revoked_by TEXT
);
CREATE INDEX partnership_active_consents ON partnership_consents(application_id,recipient_id,expires_at)
    WHERE revoked_at IS NULL;

CREATE TABLE partnership_evidence_access (
    id TEXT PRIMARY KEY NOT NULL,
    application_id TEXT NOT NULL REFERENCES partnership_applications(id),
    consent_id TEXT NOT NULL REFERENCES partnership_consents(id),
    reviewer_id TEXT NOT NULL REFERENCES platform_users(id),
    scope TEXT NOT NULL CHECK(scope IN ('growth_summary','financial_summary')),
    accessed_at TEXT NOT NULL
);

CREATE TRIGGER partnership_application_created AFTER INSERT ON partnership_applications
BEGIN
    INSERT INTO partnership_events VALUES (
        NEW.id,NEW.revision,NEW.status,NEW.actor_domain,NEW.actor_id,
        NEW.public_message,NEW.internal_note,NEW.updated_at
    );
END;

CREATE TRIGGER partnership_application_changed AFTER UPDATE OF revision ON partnership_applications
BEGIN
    INSERT INTO partnership_events VALUES (
        NEW.id,NEW.revision,NEW.status,NEW.actor_domain,NEW.actor_id,
        NEW.public_message,NEW.internal_note,NEW.updated_at
    );
    UPDATE partnership_consents SET revoked_at=NEW.updated_at,revoked_by=NEW.actor_domain || ':' || NEW.actor_id
    WHERE application_id=NEW.id AND revoked_at IS NULL
      AND (OLD.reviewer_id IS NOT NEW.reviewer_id OR NEW.status IN ('withdrawn','declined','closed'));
END;

CREATE TRIGGER partnership_events_no_update BEFORE UPDATE ON partnership_events
BEGIN SELECT RAISE(ABORT,'partnership_events_immutable'); END;
CREATE TRIGGER partnership_events_no_delete BEFORE DELETE ON partnership_events
BEGIN SELECT RAISE(ABORT,'partnership_events_immutable'); END;
CREATE TRIGGER partnership_evidence_access_no_update BEFORE UPDATE ON partnership_evidence_access
BEGIN SELECT RAISE(ABORT,'partnership_evidence_audit_immutable'); END;
CREATE TRIGGER partnership_evidence_access_no_delete BEFORE DELETE ON partnership_evidence_access
BEGIN SELECT RAISE(ABORT,'partnership_evidence_audit_immutable'); END;
CREATE TRIGGER partnership_consent_guard BEFORE UPDATE ON partnership_consents
WHEN OLD.revoked_at IS NOT NULL OR NEW.revoked_at IS NULL OR NEW.revoked_by IS NULL
 OR NEW.id IS NOT OLD.id OR NEW.application_id IS NOT OLD.application_id
 OR NEW.merchant_id IS NOT OLD.merchant_id OR NEW.granted_by IS NOT OLD.granted_by
 OR NEW.recipient_id IS NOT OLD.recipient_id OR NEW.purpose IS NOT OLD.purpose
 OR NEW.policy_version IS NOT OLD.policy_version OR NEW.scopes_json IS NOT OLD.scopes_json
 OR NEW.granted_at IS NOT OLD.granted_at OR NEW.expires_at IS NOT OLD.expires_at
BEGIN SELECT RAISE(ABORT,'partnership_consent_reviewable'); END;
CREATE TRIGGER partnership_consent_no_delete BEFORE DELETE ON partnership_consents
BEGIN SELECT RAISE(ABORT,'partnership_consent_history'); END;
