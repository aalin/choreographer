//! What connected agents recommended and decided about finished work, and who decided about it.

use super::recommended::read_recommendation;
use super::settled::read_by;
use super::{Store, StoredAssignment};
use crate::Result;
use choreographer_core::assignment::{AssignmentId, AssignmentState};
use choreographer_core::recommended::{Advice, WorkAdvice};
use choreographer_core::settled::{SettledBy, WorkDecision};
use rusqlite::{OptionalExtension, params};

/// A decision about a version of finished work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reviewed {
    pub by: SettledBy,
    pub is_approved: bool,
    /// What has to change. Empty if it was approved.
    pub changes: String,
}

impl Store {
    /// The last decision of the user or a connected agent about this version.
    pub fn reviewed(&self, id: AssignmentId, commit: &str) -> Result<Option<Reviewed>> {
        let sql = "SELECT r.approved, r.comment, s.decided_by, s.agent
                   FROM reviews r LEFT JOIN settled s ON s.review = r.id
                   WHERE r.assignment_id = ?1 AND r.work_commit = ?2 AND r.reviewer <> 'agent'
                   ORDER BY r.id DESC LIMIT 1";
        let found = self.db.query_row(sql, params![id.0, commit], |row| {
            Ok(Reviewed {
                // Before it was recorded, only the user could decide.
                by: read_by(row)?.unwrap_or(SettledBy::User),
                is_approved: row.get("approved")?,
                changes: row.get("comment")?,
            })
        });
        Ok(found.optional()?)
    }

    /// The changes that connected agents have requested since the user last decided about this work,
    /// oldest first.
    pub fn connected_requests(&self, id: AssignmentId) -> Result<Vec<String>> {
        let sql = "SELECT comment FROM reviews WHERE assignment_id = ?1 AND reviewer = 'connected'
                   AND NOT approved AND id > coalesce((SELECT max(id) FROM reviews
                       WHERE assignment_id = ?1 AND reviewer = 'user'), 0) ORDER BY id";
        let mut query = self.db.prepare(sql)?;
        let rows = query.query_map([id.0], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Keeps a recommendation about finished work, which must be clean and checked. It replaces the
    /// earlier one of an agent with the same name about the same version.
    pub fn recommend_for_work(
        &mut self,
        id: AssignmentId,
        commit: &str,
        agent: &str,
        advice: &Advice,
    ) -> Result<()> {
        self.keep_recommendation(&format!("work-{}-{commit}", id.0), agent, advice)
    }

    /// Adds what connected agents recommended and decided about this work.
    pub(super) fn read_reviewed(&self, work: &mut StoredAssignment) -> Result<()> {
        let id = work.shown.id;
        let waits = work.shown.state == AssignmentState::InReview;
        let start = format!("work-{}-", id.0);
        // The next character after the last `-`, so this finds everything that begins like that.
        let end = format!("work-{}.", id.0);
        let sql = "SELECT * FROM recommendations WHERE asked >= ?1 AND asked < ?2 ORDER BY id";
        let mut query = self.db.prepare_cached(sql)?;
        let rows = query.query_map([&start, &end], |row| {
            let asked: String = row.get("asked")?;
            let commit = asked[start.len()..].to_owned();
            Ok(WorkAdvice {
                is_current: waits && work.commit.as_ref() == Some(&commit),
                commit,
                recommendation: read_recommendation(row)?,
            })
        })?;
        let advice = rows.collect::<rusqlite::Result<_>>()?;

        let sql = "SELECT r.work_commit, r.approved, r.comment,
                       s.decided_by, s.agent, s.reason, s.settled_at
                   FROM reviews r JOIN settled s ON s.review = r.id
                   WHERE r.assignment_id = ?1 AND s.decided_by = 'connected' ORDER BY r.id";
        let mut query = self.db.prepare_cached(sql)?;
        let rows = query.query_map([id.0], |row| {
            Ok(WorkDecision {
                by: read_by(row)?.expect("every row says who decided"),
                at: row.get("settled_at")?,
                commit: row.get("work_commit")?,
                is_approved: row.get("approved")?,
                changes: row.get("comment")?,
                reason: row.get("reason")?,
            })
        })?;
        work.shown.work_decisions = rows.collect::<rusqlite::Result<_>>()?;
        work.shown.work_advice = advice;
        Ok(())
    }
}
