-- Connected agents write in ideas by themselves, and not only as an answer. What the program of the
-- agent calls itself, which can be empty. Nobody has verified it.
ALTER TABLE idea_messages ADD COLUMN agent TEXT;
-- The revision of the draft that the message gives feedback on.
ALTER TABLE idea_messages ADD COLUMN revision INTEGER;

-- New drafts are events, too. SQLite cannot change a check, so the table is copied. It is not
-- renamed, because SQLite refuses that while triggers of other tables write to it. All events keep
-- their numbers, and so does the next one, because agents keep them as their cursors.
CREATE TABLE old_happened AS SELECT * FROM happened;
CREATE TABLE old_sequence AS SELECT seq FROM sqlite_sequence WHERE name = 'happened';
DROP TABLE happened;
CREATE TABLE happened (
    -- Never used again, because agents keep it as their cursor.
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id INTEGER NOT NULL REFERENCES projects (id),
    at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
    kind TEXT NOT NULL CHECK (kind IN ('question', 'approach', 'passed_on', 'settled', 'finished',
        'merged', 'failed', 'draft')),
    -- The question or approach, written like an `AskedId`.
    asked TEXT,
    -- Empty for questions of the planner and of ideas, and for drafts.
    assignment_id INTEGER REFERENCES assignments (id),
    -- Only for a draft.
    idea_id INTEGER REFERENCES ideas (id),
    revision INTEGER,
    CHECK ((kind = 'draft') = (idea_id IS NOT NULL AND revision IS NOT NULL))
) STRICT;
INSERT INTO happened (id, project_id, at, kind, asked, assignment_id)
    SELECT id, project_id, at, kind, asked, assignment_id FROM old_happened;
DELETE FROM sqlite_sequence WHERE name = 'happened';
INSERT INTO sqlite_sequence (name, seq) SELECT 'happened', seq FROM old_sequence;
DROP TABLE old_happened;
DROP TABLE old_sequence;
CREATE INDEX happened_by_project ON happened (project_id, id);

-- Also a removal is a revision. Putting a draft into the plan is none.
CREATE TRIGGER happened_draft_changed AFTER INSERT ON idea_drafts BEGIN
    INSERT INTO happened (project_id, kind, idea_id, revision)
    SELECT project_id, 'draft', NEW.idea_id, NEW.revision FROM ideas WHERE id = NEW.idea_id;
END;
