//! The agent that resolves the conflicts of finished work, if it is not the one of the task.

use super::Store;
use crate::Result;
use crate::conflicts::Resolver;
use choreographer_core::assignment::AssignmentId;
use choreographer_core::usage::RunKind;
use rusqlite::{OptionalExtension, params};

impl Store {
    /// Lets the next run begin a new session with this message. The runs of the old one keep its
    /// name. `resolver` is whose session it will be, or nothing for the agent of the task. All in
    /// one step, so that a crash cannot leave a session to another agent.
    pub fn begin_session(
        &mut self,
        id: AssignmentId,
        prompt: &str,
        resolver: Option<&Resolver>,
    ) -> Result<()> {
        let resolver = resolver
            .map(|agent| serde_json::to_string(agent).expect("the name of a model is valid JSON"));
        let sql = "UPDATE assignments SET prompt = ?2, resolver = ?3, session = NULL,
                       is_new_to_session = 0
                   WHERE id = ?1";
        self.db.execute(sql, params![id.0, prompt, resolver])?;
        Ok(())
    }

    /// Whether the last run of the worker failed, for example because its model does not exist.
    pub fn last_work_failed(&self, id: AssignmentId) -> Result<bool> {
        let sql = "SELECT coalesce(ending LIKE 'Failed(%', 0) FROM runs
                   WHERE assignment_id = ?1 AND kind = ?2 ORDER BY id DESC LIMIT 1";
        let values = params![id.0, RunKind::Work.as_str()];
        let failed = self.db.query_row(sql, values, |row| row.get(0));
        Ok(failed.optional()?.unwrap_or(false))
    }
}
