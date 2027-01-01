//! What workers noticed outside of their tasks. A finding belongs to the next turn of the planner
//! until a turn that began with it has completed.

use super::{RunId, Store, now, usage};
use crate::Result;
use crate::planner::date;
use choreographer_core::assignment::{AssignmentId, RunEnd};
use choreographer_core::finding::{FindingId, FindingKind, FindingReport};
use choreographer_core::graph::TaskId;
use choreographer_core::project::ProjectId;
use rusqlite::{Row, params};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub id: FindingId,
    pub assignment: AssignmentId,
    pub kind: FindingKind,
    pub title: String,
    pub details: String,
    pub is_urgent: bool,
    /// Milliseconds since the Unix epoch.
    pub at: i64,
}

impl Finding {
    /// For an agent that reads the task.
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "kind": self.kind,
            "title": self.title,
            "details": self.details,
            "is_urgent": self.is_urgent,
            "reported_at": date(self.at),
        })
    }
}

/// Selects the findings `f` of project `?1` that no completed turn began with. `?2` is how such a
/// turn ended.
const UNREAD: &str = "f.assignment_id IN (SELECT id FROM assignments WHERE project_id = ?1)
    AND NOT EXISTS (SELECT 1 FROM runs WHERE id = f.told_in AND ending = ?2)";

fn completed() -> String {
    format!("{:?}", RunEnd::Incomplete)
}

impl Store {
    /// Keeps what a worker noticed in this run. The report must have been checked.
    pub fn add_finding(
        &mut self,
        id: AssignmentId,
        run: RunId,
        report: &FindingReport,
    ) -> Result<FindingId> {
        let sql = "INSERT INTO findings
                       (assignment_id, run_id, kind, title, details, is_urgent, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
        self.db.execute(
            sql,
            params![
                id.0,
                run.0,
                report.kind.as_str(),
                report.title,
                report.details,
                report.is_urgent,
                now()
            ],
        )?;
        Ok(FindingId(self.db.last_insert_rowid()))
    }

    /// What the planner does not know yet, oldest first. It does not matter how the work ended.
    pub fn unread_findings(&self, project: ProjectId) -> Result<Vec<Finding>> {
        let sql = format!("SELECT * FROM findings f WHERE {UNREAD} ORDER BY id");
        let mut query = self.db.prepare(&sql)?;
        let rows = query.query_map(params![project.0, completed()], read)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Whether the planner does not know something yet that other work needs to know now.
    pub fn has_urgent_finding(&self, project: ProjectId) -> Result<bool> {
        let sql = format!("SELECT EXISTS (SELECT 1 FROM findings f WHERE is_urgent AND {UNREAD})");
        let has = self
            .db
            .query_row(&sql, params![project.0, completed()], |row| row.get(0));
        Ok(has?)
    }

    /// Notes that this turn of the planner begins with all unread findings.
    pub fn take_findings(&mut self, project: ProjectId, run: RunId) -> Result<()> {
        let sql = format!("UPDATE findings AS f SET told_in = ?3 WHERE {UNREAD}");
        self.db
            .execute(&sql, params![project.0, completed(), run.0])?;
        Ok(())
    }

    /// The findings of all work on a task, oldest first, also of work that was cancelled.
    pub fn findings_on(&self, project: ProjectId, task: TaskId) -> Result<Vec<Finding>> {
        let sql = "SELECT f.*, a.for_task, a.members
                   FROM findings f JOIN assignments a ON a.id = f.assignment_id
                   WHERE a.project_id = ?1 ORDER BY f.id";
        let mut query = self.db.prepare(sql)?;
        let mut rows = query.query([project.0])?;
        let mut findings = Vec::new();
        while let Some(row) = rows.next()? {
            if usage::tasks(row.get("for_task")?, row.get("members")?)?.contains(&task) {
                findings.push(read(row)?);
            }
        }
        Ok(findings)
    }
}

fn read(row: &Row<'_>) -> rusqlite::Result<Finding> {
    let kind: String = row.get("kind")?;
    Ok(Finding {
        id: FindingId(row.get("id")?),
        assignment: AssignmentId(row.get("assignment_id")?),
        kind: FindingKind::parse(&kind).expect("the schema only allows known kinds"),
        title: row.get("title")?,
        details: row.get("details")?,
        is_urgent: row.get("is_urgent")?,
        at: row.get("created_at")?,
    })
}
