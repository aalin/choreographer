-- What workers noticed outside of their tasks.
CREATE TABLE findings (
    -- Never used again, because changes of the plan can refer to it.
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    assignment_id INTEGER NOT NULL REFERENCES assignments (id),
    run_id INTEGER NOT NULL REFERENCES runs (id),
    kind TEXT NOT NULL CHECK (kind IN ('problem', 'discovery')),
    title TEXT NOT NULL,
    details TEXT NOT NULL,
    is_urgent INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    -- The last turn of the planner that began with it. It counts as delivered once that completed.
    told_in INTEGER REFERENCES runs (id)
) STRICT;
CREATE INDEX findings_by_assignment ON findings (assignment_id, id);
