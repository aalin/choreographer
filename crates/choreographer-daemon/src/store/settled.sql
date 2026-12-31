-- Who settled the questions and approaches, and why. A row is written in the same transaction as
-- the decision itself. Those from before have none, because it is not known who decided them. A
-- dismissed or withdrawn question has none either, because nobody decided it.
CREATE TABLE settled (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id INTEGER NOT NULL REFERENCES projects (id),
    -- What it was about, in exactly one of these columns.
    worker_question INTEGER UNIQUE REFERENCES questions (id),
    approach INTEGER UNIQUE REFERENCES approaches (id),
    planner_question INTEGER UNIQUE REFERENCES messages (id),
    idea_question INTEGER UNIQUE REFERENCES idea_messages (id),
    decided_by TEXT NOT NULL CHECK (decided_by IN ('user', 'planner', 'connected')),
    -- What the program of a connected agent calls itself. Nobody has verified it.
    agent TEXT,
    -- Empty if none was given.
    reason TEXT NOT NULL,
    -- The chosen options, own answers and comments, as JSON. The comment on an approach is in
    -- `approaches`.
    chosen TEXT NOT NULL,
    settled_at INTEGER NOT NULL,
    -- Only used for the decisions of connected agents.
    is_read INTEGER NOT NULL DEFAULT 0,
    CHECK ((worker_question IS NOT NULL) + (approach IS NOT NULL) + (planner_question IS NOT NULL)
        + (idea_question IS NOT NULL) = 1),
    CHECK ((decided_by = 'connected') = (agent IS NOT NULL))
) STRICT;
CREATE INDEX settled_by_connected ON settled (project_id, id) WHERE decided_by = 'connected';

-- A connected agent can answer the questions of an idea, so it can be a speaker, as in `messages`.
ALTER TABLE idea_messages ADD COLUMN new_speaker TEXT NOT NULL DEFAULT 'event'
    CHECK (new_speaker IN ('user', 'planner', 'event', 'mcp'));
UPDATE idea_messages SET new_speaker = speaker;
ALTER TABLE idea_messages DROP COLUMN speaker;
ALTER TABLE idea_messages RENAME COLUMN new_speaker TO speaker;
