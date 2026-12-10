ALTER TABLE sales_transactions ADD COLUMN customer_id TEXT REFERENCES customers(id);
CREATE INDEX growth_sales_merchant_period ON sales_transactions(merchant_id, accepted_at);
CREATE INDEX growth_sales_customer_period ON sales_transactions(merchant_id, customer_id, accepted_at)
    WHERE customer_id IS NOT NULL;
CREATE INDEX growth_expenses_merchant_period ON operating_expenses(merchant_id, recorded_at);

CREATE TRIGGER sale_customer_scope BEFORE INSERT ON sales_transactions
WHEN NEW.customer_id IS NOT NULL
 AND NOT EXISTS (
    SELECT 1 FROM customers c WHERE c.id=NEW.customer_id AND c.merchant_id=NEW.merchant_id
        AND c.outlet_id=NEW.outlet_id
 )
BEGIN SELECT RAISE(ABORT,'sale_customer_scope'); END;

CREATE TRIGGER sale_customer_frozen BEFORE UPDATE OF customer_id ON sales_transactions
WHEN NEW.customer_id IS NOT OLD.customer_id
BEGIN SELECT RAISE(ABORT,'sale_customer_frozen'); END;

CREATE TABLE growth_score_rule_versions (
    version INTEGER PRIMARY KEY AUTOINCREMENT,
    revision INTEGER NOT NULL DEFAULT 1 CHECK (revision>=1),
    status TEXT NOT NULL CHECK (status IN ('draft','in_review','approved','published')),
    rules_json TEXT NOT NULL CHECK (json_valid(rules_json) AND json_type(rules_json)='object'),
    change_note TEXT NOT NULL CHECK (length(change_note) BETWEEN 1 AND 300),
    request_id TEXT UNIQUE,
    created_by TEXT REFERENCES platform_users(id),
    edited_by TEXT REFERENCES platform_users(id),
    submitted_by TEXT REFERENCES platform_users(id),
    reviewed_by TEXT REFERENCES platform_users(id),
    changed_by TEXT REFERENCES platform_users(id),
    changed_at TEXT NOT NULL,
    published_at TEXT,
    CHECK ((status='published')=(published_at IS NOT NULL))
);

CREATE TABLE active_growth_score_rule (
    singleton INTEGER PRIMARY KEY CHECK (singleton=1),
    version INTEGER NOT NULL REFERENCES growth_score_rule_versions(version)
);

CREATE TABLE growth_score_rule_history (
    version INTEGER NOT NULL REFERENCES growth_score_rule_versions(version),
    revision INTEGER NOT NULL,
    status TEXT NOT NULL,
    actor_id TEXT REFERENCES platform_users(id),
    change_note TEXT NOT NULL,
    changed_at TEXT NOT NULL,
    PRIMARY KEY (version,revision)
);

CREATE TRIGGER growth_score_rule_created AFTER INSERT ON growth_score_rule_versions
BEGIN
    INSERT INTO growth_score_rule_history VALUES (
        NEW.version,NEW.revision,NEW.status,NEW.changed_by,NEW.change_note,NEW.changed_at
    );
END;
CREATE TRIGGER growth_score_rule_changed AFTER UPDATE ON growth_score_rule_versions
BEGIN
    INSERT INTO growth_score_rule_history VALUES (
        NEW.version,NEW.revision,NEW.status,NEW.changed_by,NEW.change_note,NEW.changed_at
    );
    UPDATE active_growth_score_rule SET version=NEW.version
    WHERE singleton=1 AND NEW.status='published' AND OLD.status<>'published';
END;
CREATE TRIGGER published_growth_rule_immutable BEFORE UPDATE ON growth_score_rule_versions
WHEN OLD.status='published'
BEGIN SELECT RAISE(ABORT,'published_growth_rule_immutable'); END;
CREATE TRIGGER growth_score_rule_not_deleted BEFORE DELETE ON growth_score_rule_versions
BEGIN SELECT RAISE(ABORT,'growth_score_rule_not_deleted'); END;
CREATE TRIGGER growth_score_history_no_update BEFORE UPDATE ON growth_score_rule_history
BEGIN SELECT RAISE(ABORT,'growth_score_history_immutable'); END;
CREATE TRIGGER growth_score_history_no_delete BEFORE DELETE ON growth_score_rule_history
BEGIN SELECT RAISE(ABORT,'growth_score_history_immutable'); END;

INSERT INTO growth_score_rule_versions
    (version,status,rules_json,change_note,changed_at,published_at)
VALUES (1,'published','{
  "window_days":30, "min_sale_days":5, "min_coverage_pct":85, "min_customer_link_pct":35,
  "criteria":[
    {"dimension":"financial_health","weight_pct":30,"floor_bps":0,"target_bps":2000,"minimum_records":10},
    {"dimension":"sales_growth","weight_pct":20,"floor_bps":-1000,"target_bps":2000,"minimum_records":10},
    {"dimension":"operations","weight_pct":20,"floor_bps":5000,"target_bps":9500,"minimum_records":3},
    {"dimension":"governance","weight_pct":15,"floor_bps":7000,"target_bps":10000,"minimum_records":10},
    {"dimension":"customer_growth","weight_pct":10,"floor_bps":1000,"target_bps":6000,"minimum_records":3},
    {"dimension":"learning","weight_pct":5,"floor_bps":0,"target_bps":10000,"minimum_records":1}
  ]
}','Pembobotan awal indikator operasional New System POS.',strftime('%Y-%m-%dT%H:%M:%fZ','now'),strftime('%Y-%m-%dT%H:%M:%fZ','now'));
INSERT INTO active_growth_score_rule VALUES (1,1);

CREATE TABLE growth_score_snapshots (
    id TEXT PRIMARY KEY NOT NULL,
    merchant_id TEXT NOT NULL REFERENCES merchants(id),
    sequence INTEGER NOT NULL CHECK (sequence>=1),
    rule_version INTEGER NOT NULL REFERENCES growth_score_rule_versions(version),
    period_end TEXT NOT NULL,
    assessed_at TEXT NOT NULL,
    score INTEGER CHECK (score BETWEEN 0 AND 100),
    coverage_pct INTEGER NOT NULL CHECK (coverage_pct BETWEEN 0 AND 100),
    evidence_hash TEXT NOT NULL,
    report_json TEXT NOT NULL CHECK (json_valid(report_json) AND json_type(report_json)='object'),
    UNIQUE (merchant_id,sequence)
);
CREATE TRIGGER growth_score_snapshot_immutable BEFORE UPDATE ON growth_score_snapshots
BEGIN SELECT RAISE(ABORT,'growth_score_snapshot_immutable'); END;

ALTER TABLE content_items ADD COLUMN growth_guide_active_revision_id TEXT REFERENCES content_revisions(id);
