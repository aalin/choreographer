-- What the user left to the architect to decide, and what came of it. A proposal can have several
-- rows, one after the other. What else can be handed over later gets a column of its own, so
-- `proposal` may be empty then.
CREATE TABLE handed_over (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id INTEGER NOT NULL REFERENCES projects (id),
    proposal INTEGER REFERENCES proposals (id),
    handed_at INTEGER NOT NULL,
    -- The newest run for it. Empty until the first one starts.
    run_id INTEGER REFERENCES runs (id),
    -- `taken_back`: the user decided before the architect. `left`: the architect leaves it to the
    -- user. `failed`: there was no decision.
    state TEXT NOT NULL DEFAULT 'open'
        CHECK (state IN ('open', 'accepted', 'rejected', 'left', 'failed', 'taken_back')),
    -- Why the architect decided so, its advice, or why there was no decision.
    reason TEXT,
    ended_at INTEGER,
    CHECK ((state = 'open') = (ended_at IS NULL))
) STRICT;
CREATE UNIQUE INDEX handed_over_once ON handed_over (proposal) WHERE state = 'open';
CREATE INDEX handed_over_proposals ON handed_over (proposal);
