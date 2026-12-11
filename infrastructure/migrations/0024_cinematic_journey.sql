-- Anonymous public engagement. No source address, cookie, account or form value.
CREATE TABLE IF NOT EXISTS journey_daily_counts (
    day_wib TEXT NOT NULL,
    event TEXT NOT NULL CHECK (event IN (
        'homepage_view','first_chapter','chapter_view','industry_selected',
        'simulator_started','simulator_completed','demo_started','demo_completed','signup_started'
    )),
    detail TEXT NOT NULL,
    count INTEGER NOT NULL CHECK (count > 0),
    PRIMARY KEY (day_wib, event, detail)
) WITHOUT ROWID;

CREATE INDEX IF NOT EXISTS journey_merchant_signup_time ON merchants(created_at);
CREATE INDEX IF NOT EXISTS journey_merchant_first_product ON products(merchant_id, created_at);
