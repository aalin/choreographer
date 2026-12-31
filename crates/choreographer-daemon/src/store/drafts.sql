-- All drafts of ideas. The newest one of an idea is also in `ideas.draft`, until it becomes tasks.
CREATE TABLE idea_drafts (
    idea_id INTEGER NOT NULL REFERENCES ideas (id),
    -- Counts from 1 in each idea.
    revision INTEGER NOT NULL,
    -- Like `ideas.draft`. Empty if this revision removed the draft.
    edits TEXT NOT NULL,
    -- Empty if it is not known, because the draft is older than this table.
    created_at INTEGER,
    -- When it became tasks.
    planned_at INTEGER,
    PRIMARY KEY (idea_id, revision)
) STRICT;
INSERT INTO idea_drafts (idea_id, revision, edits) SELECT id, 1, draft FROM ideas WHERE draft != '[]';
-- The idea is older than this table, so it can have had drafts that were not kept.
ALTER TABLE ideas ADD COLUMN may_lack_drafts INTEGER NOT NULL DEFAULT 0;
UPDATE ideas SET may_lack_drafts = 1;
