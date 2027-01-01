-- Since when things are as they are, in milliseconds since the Unix epoch. Triggers keep it, so no
-- code that makes a change can forget it. Empty means that it is not known.

-- The last change of `state`.
ALTER TABLE assignments ADD COLUMN state_since INTEGER;
-- Empty also if the work is not paused.
ALTER TABLE assignments ADD COLUMN paused_at INTEGER;
-- Since when a question waits for whoever `waits_for` names.
ALTER TABLE questions ADD COLUMN waits_since INTEGER;

-- Old work that waits or has ended does so since the end of its last run. A check of finished work
-- only changed something if the work did not fit. Queued and approved work is left out, because it
-- often got there by a decision after the run.
UPDATE assignments SET state_since = (
    SELECT max(ended_at) FROM runs WHERE assignment_id = assignments.id
        AND (kind IS NOT 'check' OR ending LIKE 'Outdated%'))
WHERE state NOT IN ('queued', 'running', 'approved');

-- A question with a message went to the planner first.
UPDATE questions SET waits_since = CASE
    WHEN waits_for = 'planner' OR message_id IS NULL THEN asked_at
    ELSE (SELECT max(at) FROM happened WHERE kind = 'passed_on' AND asked = 'worker-' || questions.id)
END WHERE answer IS NULL;

CREATE TRIGGER times_work_added AFTER INSERT ON assignments BEGIN
    UPDATE assignments SET state_since = NEW.created_at WHERE id = NEW.id;
END;
CREATE TRIGGER times_state_changed AFTER UPDATE OF state ON assignments
WHEN OLD.state <> NEW.state BEGIN
    UPDATE assignments SET state_since = CAST(unixepoch('subsec') * 1000 AS INTEGER)
    WHERE id = NEW.id;
END;
CREATE TRIGGER times_pause_changed AFTER UPDATE OF paused_by ON assignments
WHEN OLD.paused_by IS NOT NEW.paused_by BEGIN
    UPDATE assignments SET paused_at =
        CASE WHEN NEW.paused_by IS NOT NULL THEN CAST(unixepoch('subsec') * 1000 AS INTEGER) END
    WHERE id = NEW.id;
END;
CREATE TRIGGER times_question_added AFTER INSERT ON questions BEGIN
    UPDATE questions SET waits_since = NEW.asked_at WHERE id = NEW.id;
END;
CREATE TRIGGER times_question_passed_on AFTER UPDATE OF waits_for ON questions
WHEN OLD.waits_for <> NEW.waits_for BEGIN
    UPDATE questions SET waits_since = CAST(unixepoch('subsec') * 1000 AS INTEGER)
    WHERE id = NEW.id;
END;
