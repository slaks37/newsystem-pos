CREATE TABLE growth_financial_goals (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    created_by TEXT NOT NULL REFERENCES users(id),
    idempotency_key TEXT NOT NULL,
    label TEXT NOT NULL CHECK(length(label) BETWEEN 1 AND 80),
    metric TEXT NOT NULL CHECK(metric IN ('gross_margin','cash_reserve')),
    target_value INTEGER NOT NULL CHECK(
        (metric='gross_margin' AND target_value BETWEEN 1 AND 10000)
        OR (metric='cash_reserve' AND target_value BETWEEN 1 AND 1000000000000)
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
CREATE INDEX growth_financial_goal_active ON growth_financial_goals(merchant_id,created_at DESC,id)
    WHERE archived_at IS NULL;
CREATE INDEX growth_financial_goal_archive ON growth_financial_goals(merchant_id,archived_at DESC,id)
    WHERE archived_at IS NOT NULL;
CREATE INDEX growth_journal_merchant_time ON journal_entries(merchant_id,created_at);

CREATE TABLE growth_financial_goal_completions (
    goal_id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL,
    measured_value INTEGER NOT NULL,
    measured_through TEXT NOT NULL,
    recorded_at TEXT NOT NULL,
    FOREIGN KEY(merchant_id,goal_id) REFERENCES growth_financial_goals(merchant_id,id)
);

CREATE TABLE growth_level_achievements (
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    level TEXT NOT NULL CHECK(level IN ('starter','builder','grower','scaler','expander','investment_ready')),
    rule_version INTEGER NOT NULL CHECK(rule_version>=1),
    earned_at TEXT NOT NULL,
    measured_through TEXT NOT NULL,
    criteria_json TEXT NOT NULL CHECK(json_valid(criteria_json) AND json_type(criteria_json)='array'),
    PRIMARY KEY(merchant_id,level)
);

CREATE TABLE growth_mission_awards (
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    mission_code TEXT NOT NULL,
    title TEXT NOT NULL,
    verification TEXT NOT NULL CHECK(verification IN ('system','academy')),
    rule_version INTEGER NOT NULL CHECK(rule_version>=1),
    xp INTEGER NOT NULL CHECK(xp>0),
    actual INTEGER NOT NULL CHECK(actual>=0),
    required INTEGER NOT NULL CHECK(required>0 AND actual>=required),
    measured_from TEXT NOT NULL,
    measured_through TEXT NOT NULL CHECK(measured_through>=measured_from),
    earned_at TEXT NOT NULL,
    PRIMARY KEY(merchant_id,mission_code)
);

CREATE TRIGGER growth_financial_goal_completion_no_update
BEFORE UPDATE ON growth_financial_goal_completions
BEGIN SELECT RAISE(ABORT,'growth_goal_completion_immutable'); END;
CREATE TRIGGER growth_financial_goal_completion_no_delete
BEFORE DELETE ON growth_financial_goal_completions
BEGIN SELECT RAISE(ABORT,'growth_goal_completion_immutable'); END;
CREATE TRIGGER growth_level_achievement_no_update
BEFORE UPDATE ON growth_level_achievements
BEGIN SELECT RAISE(ABORT,'growth_level_achievement_immutable'); END;
CREATE TRIGGER growth_level_achievement_no_delete
BEFORE DELETE ON growth_level_achievements
BEGIN SELECT RAISE(ABORT,'growth_level_achievement_immutable'); END;
CREATE TRIGGER growth_mission_award_no_update
BEFORE UPDATE ON growth_mission_awards
BEGIN SELECT RAISE(ABORT,'growth_mission_award_immutable'); END;
CREATE TRIGGER growth_mission_award_no_delete
BEFORE DELETE ON growth_mission_awards
BEGIN SELECT RAISE(ABORT,'growth_mission_award_immutable'); END;

-- Preserve the verified first sale date for businesses that already reached Starter.
INSERT INTO growth_level_achievements(merchant_id,level,rule_version,earned_at,measured_through,criteria_json)
SELECT merchant_id,'starter',rule_version,earned_at,date(earned_at,'+7 hours'),
       '[{"label":"Penjualan terverifikasi pertama","observed":1,"minimum":1,"unit":"records"}]'
FROM growth_xp_ledger WHERE rule_code='first-sale' AND date(earned_at,'+7 hours') IS NOT NULL;
