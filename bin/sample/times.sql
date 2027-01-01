/* All work of the sample is a few seconds old. This moves it back, each task further than the one
   before, so that the times after the states differ. Each run becomes some minutes longer. */
UPDATE runs SET started_at = started_at - 1100000 * assignment_id - 240000,
	ended_at = ended_at - 1100000 * assignment_id
WHERE id > 0 AND assignment_id IS NOT NULL;
UPDATE assignments SET state_since = state_since - 1100000 * id, paused_at = paused_at - 1100000 * id;
UPDATE questions SET waits_since = waits_since - 1100000 * assignment_id;
UPDATE idea_messages SET created_at = created_at - 5400000 WHERE asks IS NOT NULL;
UPDATE idea_drafts SET created_at = created_at - 7200000;
