-- Images that agents opened. Those that the user attached are in `images`.
CREATE TABLE seen_images (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id INTEGER NOT NULL REFERENCES projects (id),
    run_id INTEGER NOT NULL REFERENCES runs (id),
    -- The number of the call among the entries of the run.
    entry INTEGER NOT NULL,
    file TEXT NOT NULL,
    bytes INTEGER NOT NULL,
    -- The newest message of the conversation at that time. Only for the planner.
    message_id INTEGER REFERENCES messages (id),
    created_at INTEGER NOT NULL,
    UNIQUE (run_id, entry, file)
) STRICT;
CREATE INDEX seen_images_by_project ON seen_images (project_id, id);
