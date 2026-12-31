-- Connected agents can decide about finished work, too. Their decision is not that of the user, nor
-- that of a reviewer that Choreographer runs.
ALTER TABLE reviews ADD COLUMN new_reviewer TEXT NOT NULL DEFAULT 'user'
    CHECK (new_reviewer IN ('user', 'agent', 'connected'));
UPDATE reviews SET new_reviewer = reviewer;
ALTER TABLE reviews DROP COLUMN reviewer;
ALTER TABLE reviews RENAME COLUMN new_reviewer TO reviewer;

-- The same as before, with finished work. A constraint can only be changed with a new table.
CREATE TABLE new_settled (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id INTEGER NOT NULL REFERENCES projects (id),
    -- What it was about, in exactly one of these columns.
    worker_question INTEGER UNIQUE REFERENCES questions (id),
    approach INTEGER UNIQUE REFERENCES approaches (id),
    planner_question INTEGER UNIQUE REFERENCES messages (id),
    idea_question INTEGER UNIQUE REFERENCES idea_messages (id),
    -- The same work can be reviewed several times. Reviews from before this was recorded have none.
    review INTEGER UNIQUE REFERENCES reviews (id),
    decided_by TEXT NOT NULL CHECK (decided_by IN ('user', 'planner', 'connected')),
    -- What the program of a connected agent calls itself. Nobody has verified it.
    agent TEXT,
    -- Empty if none was given.
    reason TEXT NOT NULL,
    -- The chosen options, own answers and comments, as JSON. The comment on an approach is in
    -- `approaches`, and the requested changes of finished work are in `reviews`.
    chosen TEXT NOT NULL,
    settled_at INTEGER NOT NULL,
    -- Only used for the decisions of connected agents.
    is_read INTEGER NOT NULL DEFAULT 0,
    CHECK ((worker_question IS NOT NULL) + (approach IS NOT NULL) + (planner_question IS NOT NULL)
        + (idea_question IS NOT NULL) + (review IS NOT NULL) = 1),
    CHECK ((decided_by = 'connected') = (agent IS NOT NULL))
) STRICT;
INSERT INTO new_settled (id, project_id, worker_question, approach, planner_question,
        idea_question, decided_by, agent, reason, chosen, settled_at, is_read)
    SELECT id, project_id, worker_question, approach, planner_question,
        idea_question, decided_by, agent, reason, chosen, settled_at, is_read FROM settled;
DROP TABLE settled;
ALTER TABLE new_settled RENAME TO settled;
CREATE INDEX settled_by_connected ON settled (project_id, id) WHERE decided_by = 'connected';

-- What `choreographer.toml` said about reviews and checks when the user confirmed that connected
-- agents may approve finished work, as JSON. Stricter rules since then take its place.
ALTER TABLE permissions ADD COLUMN rules TEXT;
