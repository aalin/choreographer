-- One worker can have several related tasks. All of them point to the same assignment.

-- These tasks in their order, each with its result once the work was handed in, as JSON. Empty if
-- the assignment has a single task.
ALTER TABLE assignments ADD COLUMN members TEXT NOT NULL DEFAULT '[]';
-- What the planner wrote about all of them.
ALTER TABLE assignments ADD COLUMN group_text TEXT NOT NULL DEFAULT '';

-- The same as before, but what belongs to an assignment is there once, also if several tasks point
-- to it.
DROP VIEW searchable;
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

-- As before, but the texts stay as long as another task still has this work.
DROP TRIGGER search_work_replaced;
CREATE TRIGGER search_work_replaced AFTER UPDATE OF assignment_id ON tasks
WHEN old.assignment_id <> new.assignment_id
    AND NOT EXISTS (SELECT 1 FROM tasks WHERE assignment_id = old.assignment_id) BEGIN
    DELETE FROM search WHERE rowid IN (
        SELECT (old.project_id << 44) | (4 << 40) | id FROM questions
            WHERE assignment_id = old.assignment_id
        UNION ALL SELECT (old.project_id << 44) | (5 << 40) | id FROM reviews
            WHERE assignment_id = old.assignment_id
        UNION ALL SELECT (old.project_id << 44) | (6 << 40) | old.assignment_id);
END;
