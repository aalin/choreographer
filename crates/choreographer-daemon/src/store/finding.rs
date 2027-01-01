//! What workers noticed outside of their tasks. A finding belongs to the next turn of the planner
//! until a turn that began with it has completed.

use super::{RunId, Store, StoredAssignment, now, usage};
use crate::Result;
use crate::planner::date;
use choreographer_core::assignment::{AssignmentId, RunEnd};
use choreographer_core::finding::{FindingId, FindingKind, FindingReport, Suggestion};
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

    /// Suggestions for the documentation that no change of the plan is based on yet, oldest first.
    /// A rejected proposal does not count.
    pub fn open_suggestions(&self, project: ProjectId) -> Result<Vec<Finding>> {
        let sql = "WITH changes AS (
                       SELECT causes FROM revisions WHERE project_id = ?1
                       UNION ALL
                       SELECT causes FROM proposals WHERE project_id = ?1 AND state = 'open'
                   )
                   SELECT f.* FROM findings f JOIN assignments a ON a.id = f.assignment_id
                   WHERE a.project_id = ?1 AND f.kind = ?2 AND f.id NOT IN (
                       SELECT json_extract(cause.value, '$.number')
                       FROM changes, json_each(changes.causes) cause
                       WHERE json_extract(cause.value, '$.kind') = 'finding'
                   )
                   ORDER BY f.id";
        let mut query = self.db.prepare(sql)?;
        let kind = FindingKind::Documentation.as_str();
        let rows = query.query_map(params![project.0, kind], read)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Adds what the worker suggests for the documentation, but not its other findings.
    pub(super) fn read_suggestions(&self, work: &mut StoredAssignment) -> Result<()> {
        let sql = "SELECT title, details FROM findings
                   WHERE assignment_id = ?1 AND kind = ?2 ORDER BY id";
        let mut query = self.db.prepare_cached(sql)?;
        let kind = FindingKind::Documentation.as_str();
        let rows = query.query_map(params![work.shown.id.0, kind], |row| {
            Ok(Suggestion {
                title: row.get(0)?,
                details: row.get(1)?,
            })
        })?;
        work.shown.suggestions = rows.collect::<rusqlite::Result<_>>()?;
        Ok(())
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

#[cfg(test)]
mod tests {
    use super::super::{MIGRATIONS, migrate};
    use super::*;
    use choreographer_core::usage::RunKind;
    use rusqlite::Connection;

    #[test]
    fn old_findings_keep_their_numbers_and_none_is_used_again() {
        let mut db = Connection::open_in_memory().unwrap();
        db.pragma_update(None, "foreign_keys", true).unwrap();
        let sql = include_str!("suggestions.sql");
        let before = MIGRATIONS.iter().position(|one| *one == sql).unwrap();
        migrate(&mut db, &MIGRATIONS[..before]).unwrap();
        db.execute_batch(
            "INSERT INTO projects (id, path, created_at) VALUES (1, '/a', 0);
             INSERT INTO assignments (id, project_id, state, prompt, created_at)
                 VALUES (1, 1, 'done', '', 0);
             INSERT INTO runs (id, assignment_id, kind, started_at, ended_at)
                 VALUES (5, 1, 'work', 0, 0);
             INSERT INTO findings
                 (id, assignment_id, run_id, kind, title, details, is_urgent, created_at, told_in)
                 VALUES (3, 1, 5, 'problem', 'A', 'B', 1, 7, 5),
                        (9, 1, 5, 'discovery', 'C', 'D', 0, 8, NULL);
             DELETE FROM findings WHERE id = 9;",
        )
        .unwrap();
        let rows = |db: &Connection| {
            let sql = "SELECT concat_ws('|', id, assignment_id, run_id, kind, title, details,
                           is_urgent, created_at, told_in) FROM findings";
            db.query_row(sql, [], |row| row.get::<_, String>(0))
                .unwrap()
        };
        let old = rows(&db);
        migrate(&mut db, MIGRATIONS).unwrap();
        assert_eq!(rows(&db), old);
        let sql = "SELECT count(*) FROM sqlite_schema WHERE name = 'findings_by_assignment'";
        let indexes: i64 = db.query_row(sql, [], |row| row.get(0)).unwrap();
        assert_eq!(indexes, 1);

        let mut store = Store::with(db);
        let work = AssignmentId(1);
        let run = store.start_run(work, RunKind::Work).unwrap();
        let report = FindingReport {
            kind: FindingKind::Documentation,
            title: "E".into(),
            details: "F".into(),
            is_urgent: false,
        };
        assert_eq!(store.add_finding(work, run, &report).unwrap().0, 10);
    }
}
