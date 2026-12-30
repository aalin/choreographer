-- What the user discusses before any task exists. Nothing of it is in the normal chat.
CREATE TABLE ideas (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id INTEGER NOT NULL REFERENCES projects (id),
    title TEXT NOT NULL,
    -- Only an open idea can change. One that is not open is planned or closed.
    is_open INTEGER NOT NULL DEFAULT 1,
    -- A draft became tasks. This stays if the idea is opened again.
    was_planned INTEGER NOT NULL DEFAULT 0,
    -- The new milestones and tasks as edits of the graph, in JSON.
    draft TEXT NOT NULL DEFAULT '[]',
    created_at INTEGER NOT NULL,
    changed_at INTEGER NOT NULL
) STRICT;
CREATE INDEX ideas_by_project ON ideas (project_id, id);

-- The columns have the same names and meanings as those of `messages`.
CREATE TABLE idea_messages (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    idea_id INTEGER NOT NULL REFERENCES ideas (id),
    -- An event says that a question was dismissed or withdrawn.
    speaker TEXT NOT NULL CHECK (speaker IN ('user', 'planner', 'event')),
    text TEXT NOT NULL,
    -- Whether a completed turn of the agent has included it.
    delivered INTEGER NOT NULL,
    asks TEXT,
    closes INTEGER REFERENCES idea_messages (id),
    images TEXT NOT NULL DEFAULT '[]',
    unfinished INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
) STRICT;
CREATE INDEX idea_messages_by_idea ON idea_messages (idea_id, id);
CREATE UNIQUE INDEX one_end_per_idea_question ON idea_messages (closes) WHERE closes IS NOT NULL;

CREATE TABLE idea_decisions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    idea_id INTEGER NOT NULL REFERENCES ideas (id),
    text TEXT NOT NULL,
    author TEXT NOT NULL CHECK (author IN ('user', 'planner')),
    question_id INTEGER REFERENCES idea_messages (id)
) STRICT;
CREATE INDEX idea_decisions_by_idea ON idea_decisions (idea_id, id);
