-- The architect answers questions of the planner and of the agents of ideas. Each of these
-- conversations has a session of its own.
CREATE TABLE architects (
    id INTEGER PRIMARY KEY,
    project_id INTEGER NOT NULL REFERENCES projects (id),
    -- Empty for the conversation with the planner.
    idea_id INTEGER REFERENCES ideas (id),
    session TEXT,
    session_provider TEXT NOT NULL DEFAULT 'claude',
    -- How many tokens the session had after its last answer, if that is known.
    context INTEGER,
    -- The message whose question waits for an answer, in `messages` or `idea_messages`, and when it
    -- was asked. Empty if none does.
    question INTEGER,
    asked_at INTEGER,
    CHECK ((question IS NULL) = (asked_at IS NULL))
) STRICT;
CREATE UNIQUE INDEX one_architect_per_conversation ON architects (project_id, coalesce(idea_id, 0));

-- The run is one of the architect. `planner_of` and `idea_id` then say in which conversation.
ALTER TABLE runs ADD COLUMN is_architect INTEGER NOT NULL DEFAULT 0;
-- It can run at the same time as the agent of the idea.
DROP INDEX one_run_per_idea;
CREATE UNIQUE INDEX one_run_per_idea ON runs (idea_id, is_architect)
    WHERE ended_at IS NULL AND idea_id IS NOT NULL;

-- Whether the message is a question to the architect, and not for the user.
ALTER TABLE messages ADD COLUMN for_architect INTEGER NOT NULL DEFAULT 0;
ALTER TABLE idea_messages ADD COLUMN for_architect INTEGER NOT NULL DEFAULT 0;

-- The architect is a new speaker. SQLite cannot change a check, so the column is replaced.
ALTER TABLE idea_messages ADD COLUMN new_speaker TEXT NOT NULL DEFAULT 'event'
    CHECK (new_speaker IN ('user', 'planner', 'event', 'mcp', 'architect'));
UPDATE idea_messages SET new_speaker = speaker;
ALTER TABLE idea_messages DROP COLUMN speaker;
ALTER TABLE idea_messages RENAME COLUMN new_speaker TO speaker;

-- The view for the search uses the column of the other table, which could not be dropped. The
-- triggers need some view with this name all the time.
DROP VIEW searchable;
CREATE VIEW searchable (key, project_id, source, id, task_id, assignment_id, at, text) AS
SELECT NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL;
ALTER TABLE messages ADD COLUMN new_speaker TEXT NOT NULL DEFAULT 'event'
    CHECK (new_speaker IN ('user', 'planner', 'event', 'mcp', 'architect'));
UPDATE messages SET new_speaker = speaker;
ALTER TABLE messages DROP COLUMN speaker;
ALTER TABLE messages RENAME COLUMN new_speaker TO speaker;
DROP VIEW searchable;
-- The same as before.
CREATE VIEW searchable (key, project_id, source, id, task_id, assignment_id, at, text) AS
-- What was said.
SELECT (project_id << 44) | (1 << 40) | id, project_id, 1, id, NULL, NULL, created_at, text
FROM messages WHERE speaker <> 'event' AND text <> ''
UNION ALL
-- What the planner was told about work. It often repeats a question or a summary.
SELECT (project_id << 44) | (2 << 40) | id, project_id, 2, id, NULL, NULL, created_at, text
FROM messages WHERE speaker = 'event' AND text <> ''
UNION ALL
-- `tasks` has the newest text of each task, but also tasks that are not in the plan any more.
SELECT (t.project_id << 44) | (3 << 40) | t.id, t.project_id, 3, t.id, t.id, t.assignment_id,
    coalesce(t.changed_at, t.created_at), t.description
FROM tasks t WHERE t.description <> '' AND t.id IN (
    SELECT json_extract(task.value, '$.id') FROM json_each((
        SELECT graph FROM revisions WHERE project_id = t.project_id ORDER BY number DESC LIMIT 1
    ), '$.tasks') task)
UNION ALL
-- Work that a later attempt has replaced belongs to no task, so it is left out here and below.
SELECT (a.project_id << 44) | (4 << 40) | q.id, a.project_id, 4, q.id,
    CASE WHEN a.merges IS NULL THEN t.id END, a.id, q.asked_at,
    CASE WHEN json_valid(q.parts) THEN (
        SELECT group_concat(json_extract(part.value, '$.question') || coalesce((
            SELECT group_concat(char(10) || '- ' || json_extract(option.value, '$.title')
                || coalesce(': ' || json_extract(option.value, '$.explanation'), '')
                || coalesce(' Recommended: ' || json_extract(option.value, '$.recommendation'), ''),
                '')
            FROM json_each(part.value, '$.options') option), ''), char(10) || char(10))
        FROM json_each(q.parts) part)
    ELSE q.question || coalesce((
        SELECT group_concat(char(10) || '- ' || option.value, '')
        FROM json_each(CASE WHEN json_valid(q.options) THEN q.options ELSE '[]' END) option), '')
    END
    || coalesce(char(10) || char(10) || 'The planner recommends: ' || q.recommendation, '')
    || CASE WHEN q.answer <> '' THEN char(10) || char(10) || 'Answer: ' || q.answer ELSE '' END
FROM questions q JOIN assignments a ON a.id = q.assignment_id
JOIN tasks t ON t.id = (SELECT min(id) FROM tasks WHERE assignment_id = a.id)
UNION ALL
SELECT (a.project_id << 44) | (5 << 40) | r.id, a.project_id, 5, r.id,
    CASE WHEN a.merges IS NULL THEN t.id END, a.id, r.created_at, r.comment
FROM reviews r JOIN assignments a ON a.id = r.assignment_id
JOIN tasks t ON t.id = (SELECT min(id) FROM tasks WHERE assignment_id = a.id) WHERE r.comment <> ''
UNION ALL
SELECT (a.project_id << 44) | (6 << 40) | a.id, a.project_id, 6, a.id,
    CASE WHEN a.merges IS NULL THEN t.id END, a.id,
    coalesce((SELECT max(ended_at) FROM runs WHERE assignment_id = a.id AND kind = 'work'),
        a.created_at), a.summary
FROM assignments a JOIN tasks t ON t.id = (SELECT min(id) FROM tasks WHERE assignment_id = a.id) WHERE a.summary <> ''
UNION ALL
SELECT (project_id << 44) | (7 << 40) | id, project_id, 7, id, NULL, NULL, at, message
FROM events WHERE message <> '';
