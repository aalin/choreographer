-- What connected agents recommend about questions and approaches. It settles nothing.
CREATE TABLE recommendations (
    -- A newer one of the same agent gets a new number, so the order is that of the time.
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    -- The question, or the version of an approach, written like an `AskedId`.
    asked TEXT NOT NULL,
    -- What the program of the agent calls itself. Nobody has verified it, and it can be empty.
    agent TEXT NOT NULL,
    -- Only for an approach: `approve` or `request_changes`, and what should be different.
    decision TEXT CHECK (decision IN ('approve', 'request_changes')),
    changes TEXT NOT NULL,
    -- As JSON.
    answers TEXT NOT NULL,
    reason TEXT NOT NULL,
    recommended_at INTEGER NOT NULL,
    UNIQUE (asked, agent)
) STRICT;
