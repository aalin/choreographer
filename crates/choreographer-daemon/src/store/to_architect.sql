-- The message belongs to what the user discusses with the architect: a question, its answer, or why
-- there is none. It starts no turn of the agent, which gets it with the user's next message.
ALTER TABLE messages ADD COLUMN with_architect INTEGER NOT NULL DEFAULT 0;
ALTER TABLE idea_messages ADD COLUMN with_architect INTEGER NOT NULL DEFAULT 0;
