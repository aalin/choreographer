-- What connected agents can follow. Triggers write it, so each event is recorded in the same
-- transaction as the change itself, wherever that is made. Nothing from before is in it.
CREATE TABLE happened (
    -- Never used again, because agents keep it as their cursor.
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id INTEGER NOT NULL REFERENCES projects (id),
    at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
    kind TEXT NOT NULL CHECK (kind IN ('question', 'approach', 'passed_on', 'settled', 'finished',
        'merged', 'failed')),
    -- The question or approach, written like an `AskedId`.
    asked TEXT,
    -- Empty for questions of the planner and of ideas.
    assignment_id INTEGER REFERENCES assignments (id)
) STRICT;
CREATE INDEX happened_by_project ON happened (project_id, id);

CREATE TRIGGER happened_question_added AFTER INSERT ON questions WHEN NEW.answer IS NULL BEGIN
    INSERT INTO happened (project_id, kind, asked, assignment_id)
    SELECT project_id, 'question', 'worker-' || NEW.id, id FROM assignments
    WHERE id = NEW.assignment_id;
END;
CREATE TRIGGER happened_question_passed_on AFTER UPDATE OF waits_for ON questions
WHEN OLD.waits_for = 'planner' AND NEW.waits_for = 'user' AND NEW.answer IS NULL BEGIN
    INSERT INTO happened (project_id, kind, asked, assignment_id)
    SELECT project_id, 'passed_on', 'worker-' || NEW.id, id FROM assignments
    WHERE id = NEW.assignment_id;
END;
CREATE TRIGGER happened_question_settled AFTER UPDATE OF answer ON questions
WHEN OLD.answer IS NULL AND NEW.answer IS NOT NULL BEGIN
    INSERT INTO happened (project_id, kind, asked, assignment_id)
    SELECT project_id, 'settled', 'worker-' || NEW.id, id FROM assignments
    WHERE id = NEW.assignment_id;
END;

CREATE TRIGGER happened_approach_added AFTER INSERT ON approaches WHEN NEW.state = 'waiting' BEGIN
    INSERT INTO happened (project_id, kind, asked, assignment_id)
    SELECT project_id, 'approach', 'approach-' || id || '-' || NEW.version, id FROM assignments
    WHERE id = NEW.assignment_id;
END;
CREATE TRIGGER happened_approach_settled AFTER UPDATE OF state ON approaches
WHEN OLD.state = 'waiting' AND NEW.state <> 'waiting' BEGIN
    INSERT INTO happened (project_id, kind, asked, assignment_id)
    SELECT project_id, 'settled', 'approach-' || id || '-' || NEW.version, id FROM assignments
    WHERE id = NEW.assignment_id;
END;
-- An approach that nobody decided does not wait any more when its work ends.
CREATE TRIGGER happened_approach_closed AFTER UPDATE OF state ON assignments
WHEN OLD.state = 'needs_input' AND NEW.state <> 'needs_input' BEGIN
    INSERT INTO happened (project_id, kind, asked, assignment_id)
    SELECT NEW.project_id, 'settled', 'approach-' || NEW.id || '-' || version, NEW.id
    FROM approaches WHERE assignment_id = NEW.id AND state = 'waiting';
END;

-- The planner's message exists before it is known that it asks something.
CREATE TRIGGER happened_planner_asked AFTER UPDATE OF asks ON messages
WHEN OLD.asks IS NULL AND NEW.asks IS NOT NULL BEGIN
    INSERT INTO happened (project_id, kind, asked)
    VALUES (NEW.project_id, 'question', 'planner-' || NEW.id);
END;
CREATE TRIGGER happened_planner_settled AFTER UPDATE OF closes ON messages
WHEN OLD.closes IS NULL AND NEW.closes IS NOT NULL BEGIN
    INSERT INTO happened (project_id, kind, asked)
    VALUES (NEW.project_id, 'settled', 'planner-' || NEW.closes);
END;

CREATE TRIGGER happened_idea_asked AFTER INSERT ON idea_messages WHEN NEW.asks IS NOT NULL BEGIN
    INSERT INTO happened (project_id, kind, asked)
    SELECT project_id, 'question', 'idea-' || NEW.id FROM ideas WHERE id = NEW.idea_id;
END;
CREATE TRIGGER happened_idea_settled AFTER INSERT ON idea_messages
WHEN NEW.closes IS NOT NULL BEGIN
    INSERT INTO happened (project_id, kind, asked)
    SELECT project_id, 'settled', 'idea-' || NEW.closes FROM ideas WHERE id = NEW.idea_id;
END;
-- An open question can only be answered while its idea is open.
CREATE TRIGGER happened_idea_opened_or_closed AFTER UPDATE OF is_open ON ideas
WHEN OLD.is_open <> NEW.is_open BEGIN
    INSERT INTO happened (project_id, kind, asked)
    SELECT NEW.project_id, iif(NEW.is_open, 'question', 'settled'), 'idea-' || q.id
    FROM idea_messages q WHERE q.idea_id = NEW.id AND q.asks IS NOT NULL
        AND NOT EXISTS (SELECT 1 FROM idea_messages c WHERE c.closes = q.id)
    ORDER BY q.id;
END;

-- Work is complete when it waits for the user's review, or is approved or done without one. It
-- waits again if it could not be merged.
CREATE TRIGGER happened_work_finished AFTER UPDATE OF state ON assignments
WHEN (NEW.state = 'in_review' AND OLD.state <> 'in_review')
    OR (NEW.state IN ('approved', 'done') AND OLD.state NOT IN ('in_review', 'approved', 'done'))
BEGIN
    INSERT INTO happened (project_id, kind, assignment_id)
    VALUES (NEW.project_id, 'finished', NEW.id);
END;
CREATE TRIGGER happened_work_merged AFTER UPDATE OF state ON assignments
WHEN NEW.state = 'done' AND OLD.state IN ('in_review', 'approved') BEGIN
    INSERT INTO happened (project_id, kind, assignment_id)
    VALUES (NEW.project_id, 'merged', NEW.id);
END;
CREATE TRIGGER happened_work_failed AFTER UPDATE OF state ON assignments
WHEN NEW.state = 'failed' AND OLD.state <> 'failed' BEGIN
    INSERT INTO happened (project_id, kind, assignment_id)
    VALUES (NEW.project_id, 'failed', NEW.id);
END;
