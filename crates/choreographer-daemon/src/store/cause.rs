//! What is behind a change of the plan. Its text is kept with the change.

use super::Store;
use crate::{Error, Result};
use choreographer_core::assignment::{AssignmentId, AssignmentState};
use choreographer_core::cause::{BecauseOf, Cause, CauseKind, MAX_CAUSES};
use choreographer_core::finding::FindingId;
use choreographer_core::graph::TaskId;
use choreographer_core::project::ProjectId;
use rusqlite::{OptionalExtension, params};

impl Store {
    /// Looks up what the author of a change names. An agent reads the error.
    pub fn causes(&self, project: ProjectId, named: &[BecauseOf]) -> Result<Vec<Cause>> {
        if named.len() > MAX_CAUSES {
            return Err(Error(format!(
                "because_of has {} causes. Name at most {MAX_CAUSES}, the most important ones",
                named.len()
            )));
        }
        let mut causes = Vec::new();
        for one in named {
            let cause = match *one {
                BecauseOf::Finding(id) => self.finding_as_cause(project, id)?,
                BecauseOf::DecisionOf(task) => self.decision_as_cause(project, task)?,
            };
            if !causes.contains(&cause) {
                causes.push(cause);
            }
        }
        Ok(causes)
    }

    fn finding_as_cause(&self, project: ProjectId, id: FindingId) -> Result<Cause> {
        let sql = "SELECT f.title, f.assignment_id
                   FROM findings f JOIN assignments a ON a.id = f.assignment_id
                   WHERE f.id = ?1 AND a.project_id = ?2";
        let found = self.db.query_row(sql, params![id.0, project.0], |row| {
            Ok((row.get(0)?, AssignmentId(row.get(1)?)))
        });
        let (text, work) = found.optional()?.ok_or_else(|| {
            Error(format!(
                "there is no finding {} in this project. read_task has the findings of a task \
                 with their id. Correct because_of, or leave it out",
                id.0
            ))
        })?;
        Ok(Cause {
            kind: CauseKind::Finding,
            number: id.0,
            tasks: self.tasks_for(work)?,
            text,
        })
    }

    fn decision_as_cause(&self, project: ProjectId, task: TaskId) -> Result<Cause> {
        let refused = |why: &str| {
            Error(format!(
                "{why}, so it has no decision to name. read_task has the decision in work, if \
                 there is one. Correct because_of, or leave it out",
            ))
        };
        let id = task.0;
        let work = self.task_assignments(project)?.remove(&task);
        let work = work.ok_or_else(|| refused(&format!("nobody has worked on a task {id}")))?;
        let shown = self.assignment(work)?.shown;
        if shown.state != AssignmentState::Done {
            return Err(refused(&format!("the work on task {id} is not finished")));
        }
        let text = shown
            .decision
            .ok_or_else(|| refused(&format!("the work on task {id} ended with only a summary")))?;
        Ok(Cause {
            kind: CauseKind::Decision,
            number: id,
            tasks: self.tasks_for(work)?,
            text,
        })
    }
}
