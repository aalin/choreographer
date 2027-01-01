//! Whether the work on a task is paused. It is kept next to the state, so that paused work does not
//! lose what it waits for.

use super::Store;
use crate::{Error, Result};
use choreographer_core::assignment::{AssignmentId, Pause};
use choreographer_core::graph::Author;
use choreographer_core::project::ProjectId;
use rusqlite::{Connection, Row, params};
use std::collections::HashMap;

impl Store {
    pub fn pause_work(&mut self, id: AssignmentId, pause: &Pause) -> Result<()> {
        let work = self.assignment(id)?.shown;
        work.state.may_be_paused().map_err(Error)?;
        if work.pause.is_some() {
            return Err(Error("this work is already paused".into()));
        }
        let sql = "UPDATE assignments SET paused_by = ?2, pause_reason = ?3 WHERE id = ?1";
        let params = params![id.0, pause.by.as_str(), pause.reason];
        self.db.execute(sql, params)?;
        Ok(())
    }

    pub fn resume_work(&mut self, id: AssignmentId) -> Result<()> {
        // Also tells if there is no such work.
        if self.assignment(id)?.shown.pause.is_none() {
            return Err(Error("this work is not paused".into()));
        }
        let sql = "UPDATE assignments SET paused_by = NULL, pause_reason = NULL WHERE id = ?1";
        self.db.execute(sql, [id.0])?;
        Ok(())
    }

    /// The paused work of a project.
    pub fn pauses(&self, project: ProjectId) -> Result<HashMap<AssignmentId, Pause>> {
        let sql = "SELECT id, paused_by, pause_reason, paused_at FROM assignments
                   WHERE project_id = ?1 AND paused_by IS NOT NULL";
        let mut query = self.db.prepare(sql)?;
        let rows = query.query_map([project.0], |row| {
            let id = AssignmentId(row.get("id")?);
            Ok(read(row)?.map(|pause| (id, pause)))
        })?;
        let rows = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows.into_iter().flatten().collect())
    }
}

pub(super) fn read(row: &Row<'_>) -> rusqlite::Result<Option<Pause>> {
    let by: Option<String> = row.get("paused_by")?;
    let reason = row.get("pause_reason")?;
    let since = row.get("paused_at")?;
    Ok(by.map(|by| Pause {
        by: Author::parse(&by).expect("the schema only allows known authors"),
        reason,
        since,
    }))
}

/// Removes the pause of work that no agent goes on with. Otherwise it would still be there when the
/// work comes back to its worker.
pub(super) fn end(db: &Connection, id: AssignmentId) -> Result<()> {
    let sql = "UPDATE assignments SET paused_by = NULL, pause_reason = NULL
               WHERE id = ?1 AND state IN ('in_review', 'approved', 'done', 'failed', 'cancelled')";
    db.execute(sql, [id.0])?;
    Ok(())
}
