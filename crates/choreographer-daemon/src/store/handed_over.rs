//! What the user left to the architect to decide. `handed_over.sql` has the table.

use super::plan::newest;
use super::{RunId, Store, now, plan};
use crate::{Error, Result, text};
use choreographer_core::graph::{HandedOver, HandedOverState, ProposalId};
use choreographer_core::project::ProjectId;
use rusqlite::{Connection, OptionalExtension, Row, params};

/// A decision that the architect has to make.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandOver {
    pub id: i64,
    pub project: ProjectId,
    pub proposal: ProposalId,
    /// Milliseconds since the Unix epoch.
    pub since: i64,
}

/// Who decided about a proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecidedBy<'a> {
    User,
    /// The user left it to the architect, which gave this reason.
    Architect {
        reason: &'a str,
    },
}

/// A column of `revisions`: why the architect accepted it, if it did.
pub(super) const ACCEPTED_BY_ARCHITECT: &str = "(
    SELECT h.reason FROM handed_over h JOIN proposals p ON p.id = h.proposal
    WHERE h.project_id = revisions.project_id AND h.state = 'accepted'
        AND p.revision = revisions.number
) AS accepted_by_architect";

const COLUMNS: &str = "id, project_id, proposal, handed_at";

impl Store {
    /// Leaves a proposal, which the user saw on top of `revision`, to the architect.
    pub fn hand_over(&mut self, proposal: ProposalId, revision: i64) -> Result<()> {
        let transaction = self.db.transaction()?;
        let sql = "SELECT project_id FROM proposals WHERE id = ?1 AND state = 'open'";
        let project = transaction.query_row(sql, [proposal.0], |row| row.get(0));
        let project = project.optional()?.map(ProjectId);
        let project = project.ok_or_else(plan::decided)?;
        let sql =
            "SELECT EXISTS (SELECT 1 FROM handed_over WHERE proposal = ?1 AND state = 'open')";
        if transaction.query_row(sql, [proposal.0], |row| row.get(0))? {
            return Err(Error("the architect already has this proposal".into()));
        }
        if newest(&transaction, project)?.0 != revision {
            return Err(Error(
                "the graph has changed. Look at the proposal again".into(),
            ));
        }
        transaction.execute(
            "INSERT INTO handed_over (project_id, proposal, handed_at) VALUES (?1, ?2, ?3)",
            params![project.0, proposal.0, now()],
        )?;
        // The session of the architect is kept there.
        let sql = "INSERT INTO architects (project_id) VALUES (?1) ON CONFLICT DO NOTHING";
        transaction.execute(sql, [project.0])?;
        transaction.commit()?;
        Ok(())
    }

    /// What waits for a decision of the architect, the oldest first.
    pub fn open_hand_overs(&self, project: ProjectId) -> Result<Vec<HandOver>> {
        let sql = format!(
            "SELECT {COLUMNS} FROM handed_over
             WHERE project_id = ?1 AND state = 'open' ORDER BY handed_at, id"
        );
        let mut query = self.db.prepare(&sql)?;
        let rows = query.query_map([project.0], read)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Whether the architect may still decide.
    pub fn is_open_hand_over(&self, id: i64) -> Result<bool> {
        let sql = "SELECT EXISTS (SELECT 1 FROM handed_over WHERE id = ?1 AND state = 'open')";
        Ok(self.db.query_row(sql, [id], |row| row.get(0))?)
    }

    /// Notes which run decides, so that this is known after a crash.
    pub fn start_hand_over(&mut self, id: i64, run: RunId) -> Result<()> {
        let sql = "UPDATE handed_over SET run_id = ?2 WHERE id = ?1";
        self.db.execute(sql, [id, run.0])?;
        Ok(())
    }

    /// What this run was for, also if it has been decided. Nothing if it answered a question.
    pub fn hand_over_of(&self, run: RunId) -> Result<Option<HandOver>> {
        let sql = format!("SELECT {COLUMNS} FROM handed_over WHERE run_id = ?1");
        Ok(self.db.query_row(&sql, [run.0], read).optional()?)
    }

    /// Gives the decision back to the user, with the advice of the architect.
    pub fn leave_to_user(&mut self, id: i64, advice: &str) -> Result<bool> {
        self.end_hand_over(id, "left", advice)
    }

    /// Gives the decision back to the user, with a sentence that says why there is none. Returns
    /// false if the architect did not have it any more.
    pub fn hand_over_failed(&mut self, id: i64, why: &str) -> Result<bool> {
        self.end_hand_over(id, "failed", why)
    }

    fn end_hand_over(&mut self, id: i64, state: &str, reason: &str) -> Result<bool> {
        let sql = "UPDATE handed_over SET state = ?2, reason = ?3, ended_at = ?4
                   WHERE id = ?1 AND state = 'open'";
        let values = params![id, state, text::clean(reason), now()];
        Ok(self.db.execute(sql, values)? > 0)
    }

    /// The open proposals that the architect has or had, with what came of it last.
    pub fn handed_over(&self, project: ProjectId) -> Result<Vec<HandedOver>> {
        let sql = "SELECT h.proposal, h.state, h.handed_at, coalesce(h.reason, '')
                   FROM handed_over h JOIN proposals p ON p.id = h.proposal
                   WHERE h.project_id = ?1 AND p.state = 'open'
                       AND h.id = (SELECT max(id) FROM handed_over WHERE proposal = p.id)
                   ORDER BY p.id";
        let mut query = self.db.prepare(sql)?;
        let rows = query.query_map([project.0], |row| {
            let state: String = row.get(1)?;
            let reason = row.get(3)?;
            Ok(HandedOver {
                proposal: ProposalId(row.get(0)?),
                state: match state.as_str() {
                    "open" => HandedOverState::Deciding { since: row.get(2)? },
                    "left" => HandedOverState::LeftToUser { advice: reason },
                    _ => HandedOverState::Failed { why: reason },
                },
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

/// Ends the hand-over of a proposal that was accepted or rejected. Nothing happens without one.
pub(super) fn decided(
    db: &Connection,
    proposal: ProposalId,
    state: &str,
    by: DecidedBy<'_>,
) -> Result<()> {
    let (state, reason) = match by {
        DecidedBy::User => ("taken_back", None),
        DecidedBy::Architect { reason } => (state, Some(reason)),
    };
    let sql = "UPDATE handed_over SET state = ?2, reason = ?3, ended_at = ?4
               WHERE proposal = ?1 AND state = 'open'";
    db.execute(sql, params![proposal.0, state, reason, now()])?;
    Ok(())
}

fn read(row: &Row<'_>) -> rusqlite::Result<HandOver> {
    Ok(HandOver {
        id: row.get(0)?,
        project: ProjectId(row.get(1)?),
        proposal: ProposalId(row.get(2)?),
        since: row.get(3)?,
    })
}
