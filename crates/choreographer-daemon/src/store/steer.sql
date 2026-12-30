-- What the user and the planner wrote to the worker while it had the work.
CREATE TABLE work_messages (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    assignment_id INTEGER NOT NULL REFERENCES assignments (id),
    author TEXT NOT NULL CHECK (author IN ('user', 'planner')),
    text TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    -- The last run that began with it. Only a reaction of the worker shows that it was read.
    run_id INTEGER REFERENCES runs (id),
    delivered_at INTEGER
) STRICT;
CREATE INDEX work_messages_by_assignment ON work_messages (assignment_id, id);
