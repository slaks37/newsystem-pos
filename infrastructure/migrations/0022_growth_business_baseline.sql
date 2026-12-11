CREATE TABLE growth_business_baselines (
    merchant_id TEXT PRIMARY KEY NOT NULL REFERENCES merchants(id),
    created_by TEXT NOT NULL REFERENCES users(id),
    idempotency_key TEXT NOT NULL,
    rule_version INTEGER NOT NULL CHECK(rule_version>=1),
    period_end TEXT NOT NULL,
    recorded_at TEXT NOT NULL,
    verified_json TEXT NOT NULL CHECK(json_valid(verified_json) AND json_type(verified_json)='object'),
    owner_context_json TEXT NOT NULL CHECK(json_valid(owner_context_json) AND json_type(owner_context_json)='object')
);

CREATE TRIGGER growth_business_baseline_no_update BEFORE UPDATE ON growth_business_baselines
BEGIN SELECT RAISE(ABORT,'growth_business_baseline_immutable'); END;
CREATE TRIGGER growth_business_baseline_no_delete BEFORE DELETE ON growth_business_baselines
BEGIN SELECT RAISE(ABORT,'growth_business_baseline_immutable'); END;

CREATE TABLE growth_outcome_goals (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    created_by TEXT NOT NULL REFERENCES users(id),
    idempotency_key TEXT NOT NULL,
    label TEXT NOT NULL CHECK(length(label) BETWEEN 1 AND 80),
    metric TEXT NOT NULL CHECK(metric IN ('operating_profit','customer_retention')),
    target_value INTEGER NOT NULL CHECK(
        (metric='operating_profit' AND target_value BETWEEN 1 AND 1000000000000)
        OR (metric='customer_retention' AND target_value BETWEEN 1 AND 10000)
    ),
    starts_on TEXT NOT NULL,
    due_on TEXT NOT NULL CHECK(due_on>=starts_on),
    baseline_start TEXT NOT NULL,
    baseline_end TEXT NOT NULL CHECK(baseline_end<starts_on AND baseline_end>=baseline_start),
    created_at TEXT NOT NULL,
    archived_at TEXT,
    UNIQUE(merchant_id,idempotency_key),
    UNIQUE(merchant_id,id)
);
CREATE INDEX growth_outcome_active ON growth_outcome_goals(merchant_id,created_at DESC,id)
    WHERE archived_at IS NULL;
CREATE INDEX growth_outcome_archive ON growth_outcome_goals(merchant_id,archived_at DESC,id)
    WHERE archived_at IS NOT NULL;

CREATE TABLE growth_outcome_achievements (
    goal_id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL,
    measured_value INTEGER NOT NULL,
    measured_through TEXT NOT NULL,
    recorded_at TEXT NOT NULL,
    evidence_json TEXT NOT NULL CHECK(json_valid(evidence_json) AND json_type(evidence_json)='object'),
    FOREIGN KEY(merchant_id,goal_id) REFERENCES growth_outcome_goals(merchant_id,id)
);

CREATE TRIGGER growth_outcome_achievement_no_update BEFORE UPDATE ON growth_outcome_achievements
BEGIN SELECT RAISE(ABORT,'growth_outcome_achievement_immutable'); END;
CREATE TRIGGER growth_outcome_achievement_no_delete BEFORE DELETE ON growth_outcome_achievements
BEGIN SELECT RAISE(ABORT,'growth_outcome_achievement_immutable'); END;
