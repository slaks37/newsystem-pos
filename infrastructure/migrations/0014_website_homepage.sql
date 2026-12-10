-- Preserve the approved homepage when an editor saves the next draft.
ALTER TABLE content_items ADD COLUMN homepage_active_revision_id TEXT REFERENCES content_revisions(id);
