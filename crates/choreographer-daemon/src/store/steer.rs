//! Messages to the worker of an assignment. A message belongs to the next run until the worker
//! has reacted in a run that began with it.

use super::{RunId, Store, StoredAssignment, now};
use crate::Result;
use choreographer_core::assignment::{AssignmentId, WorkMessage};
use choreographer_core::graph::Author;
use rusqlite::params;
use std::collections::HashSet;

impl Store {
    /// `agent` is the name of a connected agent, if it has one.
    pub fn add_work_message(
        &mut self,
        id: AssignmentId,
        by: Author,
        agent: Option<&str>,
        text: &str,
    ) -> Result<()> {
        let sql = "INSERT INTO work_messages (assignment_id, author, agent, text, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5)";
        self.db
            .execute(sql, params![id.0, by.as_str(), agent, text, now()])?;
        Ok(())
    }

    /// Notes that this run begins with all messages that were not delivered.
    pub fn take_work_messages(&mut self, id: AssignmentId, run: RunId) -> Result<()> {
        let sql = "UPDATE work_messages SET run_id = ?2
                   WHERE assignment_id = ?1 AND delivered_at IS NULL";
        self.db.execute(sql, [id.0, run.0])?;
        Ok(())
    }

    /// The worker has read what this run began with. Returns whether that was a message.
    pub fn deliver_work_messages(&mut self, run: RunId) -> Result<bool> {
        let sql = "UPDATE work_messages SET delivered_at = ?2
                   WHERE run_id = ?1 AND delivered_at IS NULL";
        Ok(self.db.execute(sql, params![run.0, now()])? > 0)
    }

    /// Whether there is a message that came after this run began.
    pub fn has_newer_message(&self, id: AssignmentId, run: RunId) -> Result<bool> {
        let sql = "SELECT EXISTS (SELECT 1 FROM work_messages WHERE assignment_id = ?1
                   AND delivered_at IS NULL AND run_id IS NOT ?2)";
        Ok(self.db.query_row(sql, [id.0, run.0], |row| row.get(0))?)
    }

    /// The runs that began with a message.
    pub fn runs_with_message(&self, id: AssignmentId) -> Result<HashSet<RunId>> {
        let sql = "SELECT DISTINCT run_id FROM work_messages
                   WHERE assignment_id = ?1 AND run_id IS NOT NULL";
        let mut query = self.db.prepare(sql)?;
        let rows = query.query_map([id.0], |row| Ok(RunId(row.get(0)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(super) fn read_messages(&self, assignment: &mut StoredAssignment) -> Result<()> {
        let sql = "SELECT author, agent, text, created_at, delivered_at FROM work_messages
                   WHERE assignment_id = ?1 ORDER BY id";
        let mut query = self.db.prepare_cached(sql)?;
        let rows = query.query_map([assignment.shown.id.0], |row| {
            let by: String = row.get(0)?;
            Ok(WorkMessage {
                by: Author::parse(&by).expect("the schema only allows known authors"),
                agent: row.get(1)?,
                text: row.get(2)?,
                sent_at: row.get(3)?,
                delivered_at: row.get(4)?,
            })
        })?;
        assignment.shown.messages = rows.collect::<rusqlite::Result<_>>()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{MIGRATIONS, migrate};
    use rusqlite::Connection;

    #[test]
    fn earlier_messages_stay_after_connected_agents_can_write() {
        let mut db = Connection::open_in_memory().unwrap();
        let before = MIGRATIONS
            .iter()
            .position(|sql| sql.contains("new_work_messages"));
        migrate(&mut db, &MIGRATIONS[..before.unwrap()]).unwrap();
        db.execute_batch(
            "INSERT INTO projects (id, path, created_at) VALUES (1, '/a', 0);
             INSERT INTO assignments (id, project_id, state, prompt, created_at)
                 VALUES (1, 1, 'queued', '', 0);
             INSERT INTO work_messages (assignment_id, author, text, created_at)
                 VALUES (1, 'planner', 'Before', 5);",
        )
        .unwrap();
        migrate(&mut db, MIGRATIONS).unwrap();
        let sql = "SELECT author || text || created_at || (agent IS NULL) FROM work_messages";
        let kept: String = db.query_row(sql, [], |row| row.get(0)).unwrap();
        assert_eq!(kept, "plannerBefore51");
    }
}
