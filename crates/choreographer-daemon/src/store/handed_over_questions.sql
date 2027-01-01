-- The architect can answer a question that the user left to it. A constraint can only be changed
-- with a new table, so this is the same as before with one more decider.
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
    decided_by TEXT NOT NULL CHECK (decided_by IN ('user', 'planner', 'connected', 'architect')),
    -- What the program of a connected agent calls itself. Nobody has verified it.
    agent TEXT,
    -- Empty if none was given. The architect always gives one.
    reason TEXT NOT NULL,
    -- The chosen options, own answers and comments, as JSON. The comment on an approach is in
    -- `approaches`, and the requested changes of finished work are in `reviews`.
    chosen TEXT NOT NULL,
    settled_at INTEGER NOT NULL,
    -- Only used for the decisions of connected agents.
    is_read INTEGER NOT NULL DEFAULT 0,
    CHECK ((worker_question IS NOT NULL) + (approach IS NOT NULL) + (planner_question IS NOT NULL)
        + (idea_question IS NOT NULL) + (review IS NOT NULL) = 1),
    CHECK ((decided_by = 'connected') = (agent IS NOT NULL)),
    CHECK (decided_by <> 'architect' OR reason <> '')
) STRICT;
INSERT INTO new_settled (id, project_id, worker_question, approach, planner_question,
        idea_question, review, decided_by, agent, reason, chosen, settled_at, is_read)
    SELECT id, project_id, worker_question, approach, planner_question,
        idea_question, review, decided_by, agent, reason, chosen, settled_at, is_read FROM settled;
DROP TABLE settled;
ALTER TABLE new_settled RENAME TO settled;
CREATE INDEX settled_by_connected ON settled (project_id, id) WHERE decided_by = 'connected';

-- What the user left to the architect, now with questions. Something can have several rows, one
-- after the other.
CREATE TABLE new_handed_over (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id INTEGER NOT NULL REFERENCES projects (id),
    -- What it is about, in exactly one of these columns.
    proposal INTEGER REFERENCES proposals (id),
    worker_question INTEGER REFERENCES questions (id),
    planner_question INTEGER REFERENCES messages (id),
    idea_question INTEGER REFERENCES idea_messages (id),
    handed_at INTEGER NOT NULL,
    -- The newest run for it. Empty until the first one starts.
    run_id INTEGER REFERENCES runs (id),
    -- `answered`: only for a question. `taken_back`: somebody else decided before the architect, or
    -- the question disappeared. `left`: the architect leaves it to the user. `failed`: there was no
    -- decision.
    state TEXT NOT NULL DEFAULT 'open' CHECK (state IN ('open', 'accepted', 'rejected', 'answered',
        'left', 'failed', 'taken_back')),
    -- Why the architect decided so, its advice, or why there was no decision.
    reason TEXT,
    ended_at INTEGER,
    CHECK ((proposal IS NOT NULL) + (worker_question IS NOT NULL) + (planner_question IS NOT NULL)
        + (idea_question IS NOT NULL) = 1),
    CHECK ((state = 'open') = (ended_at IS NULL))
) STRICT;
INSERT INTO new_handed_over (id, project_id, proposal, handed_at, run_id, state, reason, ended_at)
    SELECT id, project_id, proposal, handed_at, run_id, state, reason, ended_at FROM handed_over;
DROP TABLE handed_over;
ALTER TABLE new_handed_over RENAME TO handed_over;
CREATE UNIQUE INDEX handed_over_once ON handed_over (proposal) WHERE state = 'open';
CREATE UNIQUE INDEX handed_over_worker_once ON handed_over (worker_question) WHERE state = 'open';
CREATE UNIQUE INDEX handed_over_planner_once ON handed_over (planner_question) WHERE state = 'open';
CREATE UNIQUE INDEX handed_over_idea_once ON handed_over (idea_question) WHERE state = 'open';
CREATE INDEX handed_over_proposals ON handed_over (proposal);
CREATE INDEX handed_over_worker_questions ON handed_over (worker_question);
CREATE INDEX handed_over_planner_questions ON handed_over (planner_question);
CREATE INDEX handed_over_idea_questions ON handed_over (idea_question);
