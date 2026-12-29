-- The full-text index over everything that was written in a project.
--
-- Triggers keep it complete, because then no code that writes a text can forget it, and a text and
-- its entry change in the same transaction. The view `searchable` is the only place that says what
-- can be found. The triggers copy single rows of it into the index, and this migration all of them.
--
-- The number of an entry has its project, its source and the ID of the row. A search therefore
-- reads only the entries of one project, and an entry is found without reading its text.
--
-- The index has a copy of the texts, which costs some disk space. In return SQLite can cut out the
-- passage that matches, also where the text has several parts, such as a question.

-- When the text of a task changed last.
ALTER TABLE tasks ADD COLUMN changed_at INTEGER;
UPDATE tasks SET changed_at = (
    SELECT max(r.created_at) FROM revisions r, json_each(r.edits) e
    WHERE r.project_id = tasks.project_id AND json_extract(e.value, '$.task') = tasks.id
        AND json_extract(e.value, '$.edit') IN ('set_specification', 'update_task')
);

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
JOIN tasks t ON t.assignment_id = a.id
UNION ALL
SELECT (a.project_id << 44) | (5 << 40) | r.id, a.project_id, 5, r.id,
    CASE WHEN a.merges IS NULL THEN t.id END, a.id, r.created_at, r.comment
FROM reviews r JOIN assignments a ON a.id = r.assignment_id
JOIN tasks t ON t.assignment_id = a.id WHERE r.comment <> ''
UNION ALL
SELECT (a.project_id << 44) | (6 << 40) | a.id, a.project_id, 6, a.id,
    CASE WHEN a.merges IS NULL THEN t.id END, a.id,
    coalesce((SELECT max(ended_at) FROM runs WHERE assignment_id = a.id AND kind = 'work'),
        a.created_at), a.summary
FROM assignments a JOIN tasks t ON t.assignment_id = a.id WHERE a.summary <> ''
UNION ALL
SELECT (project_id << 44) | (7 << 40) | id, project_id, 7, id, NULL, NULL, at, message
FROM events WHERE message <> '';

-- Finds the rows for the triggers and the view.
CREATE INDEX tasks_by_assignment ON tasks (assignment_id);
CREATE INDEX questions_by_assignment ON questions (assignment_id);
CREATE INDEX reviews_by_assignment ON reviews (assignment_id);

-- The tokenizer ignores case and accents. The prefixes make the first letters of a word fast.
CREATE VIRTUAL TABLE search USING fts5(
    text, tokenize = 'unicode61 remove_diacritics 2', prefix = '1 2 3'
);
INSERT INTO search (rowid, text) SELECT key, text FROM searchable;

CREATE TRIGGER search_message_added AFTER INSERT ON messages BEGIN
    INSERT INTO search (rowid, text)
        SELECT key, text FROM searchable WHERE source IN (1, 2) AND id = new.id;
END;
CREATE TRIGGER search_message_changed AFTER UPDATE OF text ON messages BEGIN
    DELETE FROM search WHERE rowid IN (
        (old.project_id << 44) | (1 << 40) | old.id, (old.project_id << 44) | (2 << 40) | old.id);
    INSERT INTO search (rowid, text)
        SELECT key, text FROM searchable WHERE source IN (1, 2) AND id = new.id;
END;
CREATE TRIGGER search_message_removed AFTER DELETE ON messages BEGIN
    DELETE FROM search WHERE rowid IN (
        (old.project_id << 44) | (1 << 40) | old.id, (old.project_id << 44) | (2 << 40) | old.id);
END;

-- A new task gets its text with an update. All tasks are updated with each revision of the plan.
CREATE TRIGGER search_task_changed AFTER UPDATE OF description ON tasks
WHEN old.description <> new.description BEGIN
    DELETE FROM search WHERE rowid = (old.project_id << 44) | (3 << 40) | old.id;
    INSERT INTO search (rowid, text)
        SELECT key, text FROM searchable WHERE source = 3 AND id = new.id;
END;
CREATE TRIGGER search_task_removed AFTER DELETE ON tasks BEGIN
    DELETE FROM search WHERE rowid = (old.project_id << 44) | (3 << 40) | old.id;
END;
CREATE TRIGGER search_plan_changed AFTER INSERT ON revisions BEGIN
    DELETE FROM search WHERE rowid IN (
        SELECT (project_id << 44) | (3 << 40) | id FROM tasks
        WHERE project_id = new.project_id AND id NOT IN (
            SELECT json_extract(value, '$.id') FROM json_each(new.graph, '$.tasks')));
END;
-- Another attempt replaces the work on a task.
CREATE TRIGGER search_work_replaced AFTER UPDATE OF assignment_id ON tasks
WHEN old.assignment_id <> new.assignment_id BEGIN
    DELETE FROM search WHERE rowid IN (
        SELECT (old.project_id << 44) | (4 << 40) | id FROM questions
            WHERE assignment_id = old.assignment_id
        UNION ALL SELECT (old.project_id << 44) | (5 << 40) | id FROM reviews
            WHERE assignment_id = old.assignment_id
        UNION ALL SELECT (old.project_id << 44) | (6 << 40) | old.assignment_id);
END;

CREATE TRIGGER search_question_added AFTER INSERT ON questions BEGIN
    INSERT INTO search (rowid, text)
        SELECT key, text FROM searchable WHERE source = 4 AND id = new.id;
END;
CREATE TRIGGER search_question_changed
AFTER UPDATE OF question, options, parts, recommendation, answer ON questions BEGIN
    DELETE FROM search WHERE rowid = (
        SELECT (project_id << 44) | (4 << 40) | old.id FROM assignments
        WHERE id = old.assignment_id);
    INSERT INTO search (rowid, text)
        SELECT key, text FROM searchable WHERE source = 4 AND id = new.id;
END;
CREATE TRIGGER search_question_removed AFTER DELETE ON questions BEGIN
    DELETE FROM search WHERE rowid = (
        SELECT (project_id << 44) | (4 << 40) | old.id FROM assignments
        WHERE id = old.assignment_id);
END;

CREATE TRIGGER search_review_added AFTER INSERT ON reviews BEGIN
    INSERT INTO search (rowid, text)
        SELECT key, text FROM searchable WHERE source = 5 AND id = new.id;
END;
CREATE TRIGGER search_review_changed AFTER UPDATE OF comment ON reviews BEGIN
    DELETE FROM search WHERE rowid = (
        SELECT (project_id << 44) | (5 << 40) | old.id FROM assignments
        WHERE id = old.assignment_id);
    INSERT INTO search (rowid, text)
        SELECT key, text FROM searchable WHERE source = 5 AND id = new.id;
END;
CREATE TRIGGER search_review_removed AFTER DELETE ON reviews BEGIN
    DELETE FROM search WHERE rowid = (
        SELECT (project_id << 44) | (5 << 40) | old.id FROM assignments
        WHERE id = old.assignment_id);
END;

-- Work begins without a summary.
CREATE TRIGGER search_summary_changed AFTER UPDATE OF summary ON assignments
WHEN old.summary IS NOT new.summary BEGIN
    DELETE FROM search WHERE rowid = (old.project_id << 44) | (6 << 40) | old.id;
    INSERT INTO search (rowid, text)
        SELECT key, text FROM searchable WHERE source = 6 AND id = new.id;
END;
CREATE TRIGGER search_summary_removed AFTER DELETE ON assignments BEGIN
    DELETE FROM search WHERE rowid = (old.project_id << 44) | (6 << 40) | old.id;
END;

CREATE TRIGGER search_event_added AFTER INSERT ON events BEGIN
    INSERT INTO search (rowid, text)
        SELECT key, text FROM searchable WHERE source = 7 AND id = new.id;
END;
CREATE TRIGGER search_event_changed AFTER UPDATE OF message ON events BEGIN
    DELETE FROM search WHERE rowid = (old.project_id << 44) | (7 << 40) | old.id;
    INSERT INTO search (rowid, text)
        SELECT key, text FROM searchable WHERE source = 7 AND id = new.id;
END;
CREATE TRIGGER search_event_removed AFTER DELETE ON events BEGIN
    DELETE FROM search WHERE rowid = (old.project_id << 44) | (7 << 40) | old.id;
END;
