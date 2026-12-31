/* Earlier runs of the last weeks: every fourth one of the planner, the others of the first tasks. They
   have all kinds, also a merge with an agent. */
WITH RECURSIVE n (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 120)
INSERT INTO runs (id, assignment_id, planner_of, kind, reason, session, model, started_at, ended_at, ending,
	largest_context, steps, has_counted, has_steps, cost_usd)
SELECT i - 1000,
	CASE WHEN i % 4 THEN (SELECT a.id FROM assignments a
		WHERE (SELECT count(*) FROM assignments b WHERE b.id < a.id) = i * i % 7) END,
	CASE WHEN i % 4 = 0 THEN 1 END,
	CASE WHEN i % 4 = 0 THEN NULL WHEN i % 25 = 0 THEN 'merge' WHEN i % 5 = 0 THEN 'review'
		ELSE 'work' END,
	CASE WHEN i % 4 AND i % 5 THEN CASE i % 7 WHEN 1 THEN 'conflicts' WHEN 2 THEN 'failed_checks'
		WHEN 3 THEN 'requested_changes' WHEN 4 THEN NULL ELSE 'first' END END,
	'sample-' || i,
	CASE WHEN i % 4 THEN 'claude-opus-5-6' ELSE 'claude-fable-5-2' END,
	unixepoch() * 1000 - (121 - i) * 15000000,
	unixepoch() * 1000 - (121 - i) * 15000000 + 60000 * (3 + i * 7 % 40),
	'Interrupted', 40000 + i * 7919 % 150000, 5 + i * 13 % 60, 1, 1,
	CASE WHEN i % 29 THEN 0.2 + i * 7919 % 400 / 100.0 END
FROM n;
INSERT INTO tokens (run_id, part, model, input, cache_write, cache_read, output)
SELECT id, CASE WHEN id % 29 THEN 'session' ELSE 'after' END, model, 500,
	20000 + (id + 1000) * 7919 % 90000, steps * largest_context / 2,
	3000 + (id + 1000) * 3571 % 20000
FROM runs WHERE id < 0;
