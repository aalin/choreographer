-- Workers also suggest changes to the documentation. SQLite cannot change a check, so the table is
-- copied. All findings keep their numbers, and no number is used again, also if the highest are gone.
CREATE TABLE new_findings (
    -- Never used again, because changes of the plan can refer to it.
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    assignment_id INTEGER NOT NULL REFERENCES assignments (id),
    run_id INTEGER NOT NULL REFERENCES runs (id),
    kind TEXT NOT NULL CHECK (kind IN ('problem', 'discovery', 'documentation')),
    title TEXT NOT NULL,
    details TEXT NOT NULL,
    is_urgent INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    -- The last turn of the planner that began with it. It counts as delivered once that completed.
    told_in INTEGER REFERENCES runs (id)
) STRICT;
INSERT INTO new_findings
        (id, assignment_id, run_id, kind, title, details, is_urgent, created_at, told_in)
    SELECT id, assignment_id, run_id, kind, title, details, is_urgent, created_at, told_in
    FROM findings;
-- Copying has only noted the highest number that is left. Dropping removes the old note.
DELETE FROM sqlite_sequence WHERE name = 'new_findings';
INSERT INTO sqlite_sequence (name, seq)
    SELECT 'new_findings', seq FROM sqlite_sequence WHERE name = 'findings';
DROP TABLE findings;
-- This renames it in sqlite_sequence, too.
ALTER TABLE new_findings RENAME TO findings;
CREATE INDEX findings_by_assignment ON findings (assignment_id, id);
