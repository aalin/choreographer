-- What workers want to do before they change anything, and what the user decided about it. All
-- versions stay.
CREATE TABLE approaches (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    assignment_id INTEGER NOT NULL REFERENCES assignments (id),
    -- Counts from 1 within an assignment.
    version INTEGER NOT NULL,
    text TEXT NOT NULL,
    -- The questions of the worker, as JSON.
    parts TEXT NOT NULL,
    -- The commit that the worker read for it.
    base TEXT,
    state TEXT NOT NULL DEFAULT 'waiting' CHECK (state IN ('waiting', 'approved', 'commented')),
    -- The answers as the worker reads them.
    answers TEXT NOT NULL DEFAULT '',
    comment TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    decided_at INTEGER,
    UNIQUE (assignment_id, version)
) STRICT;

-- The worker has to show its approach first. Decided when it got the work.
ALTER TABLE assignments ADD COLUMN approach_first INTEGER NOT NULL DEFAULT 0;
