-- Connected agents write to workers, too. SQLite cannot change a check, so the table is copied.
CREATE TABLE new_work_messages (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    assignment_id INTEGER NOT NULL REFERENCES assignments (id),
    author TEXT NOT NULL CHECK (author IN ('user', 'planner', 'mcp')),
    -- What the program of a connected agent calls itself, if it has a name.
    agent TEXT,
    text TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    -- The last run that began with it. Only a reaction of the worker shows that it was read.
    run_id INTEGER REFERENCES runs (id),
    delivered_at INTEGER
) STRICT;
INSERT INTO new_work_messages (id, assignment_id, author, text, created_at, run_id, delivered_at)
    SELECT id, assignment_id, author, text, created_at, run_id, delivered_at FROM work_messages;
DROP TABLE work_messages;
ALTER TABLE new_work_messages RENAME TO work_messages;
CREATE INDEX work_messages_by_assignment ON work_messages (assignment_id, id);
