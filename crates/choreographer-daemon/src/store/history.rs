//! Parts of the history of a graph, for agents that need only some of its revisions.

use super::Store;
use super::handed_over::ACCEPTED_BY_ARCHITECT;
use super::plan::{author, causes, from_json};
use crate::Result;
use choreographer_core::graph::{Edit, Reference, Revision, TaskId};
use choreographer_core::project::ProjectId;
use rusqlite::params;
use std::collections::BTreeSet;

/// Which revisions are wanted. Without any of these, it is all of them.
#[derive(Debug, Clone, Copy, Default)]
pub struct Wanted {
    /// Only revisions after this number.
    pub since: Option<i64>,
    /// Only revisions before this number.
    pub before: Option<i64>,
    /// Only revisions with an edit about this task.
    pub task: Option<TaskId>,
}

impl Store {
    /// The newest revisions that are wanted, newest first and at most `limit`.
    pub fn newest_revisions(
        &self,
        project: ProjectId,
        wanted: Wanted,
        limit: usize,
    ) -> Result<Vec<Revision>> {
        // An edit that adds tasks only has their keys, so these revisions need a closer look.
        let sql = format!(
            "SELECT number, author, reason, causes, edits, created_at, {ACCEPTED_BY_ARCHITECT}
                   FROM revisions
                   WHERE project_id = ?1 AND number > ?2 AND number < ?3
                       AND (?4 IS NULL OR EXISTS (
                           SELECT 1 FROM json_each(edits) edit
                           WHERE json_extract(edit.value, '$.task') = ?4
                               OR json_extract(edit.value, '$.edit') IN ('add_task', 'split_task')
                               OR EXISTS (SELECT 1 FROM json_each(edit.value, '$.tasks') WHERE value = ?4)))
                   ORDER BY number DESC"
        );
        let mut query = self.db.prepare(&sql)?;
        let mut rows = query.query(params![
            project.0,
            wanted.since.unwrap_or(0),
            wanted.before.unwrap_or(i64::MAX),
            wanted.task.map(|task| task.0),
        ])?;
        let mut revisions = Vec::new();
        while revisions.len() < limit {
            let Some(row) = rows.next()? else { break };
            let revision = Revision {
                number: row.get("number")?,
                author: author(row)?,
                reason: row.get("reason")?,
                causes: causes(row)?,
                edits: from_json(&row.get::<_, String>("edits")?)?,
                accepted_by_architect: row.get("accepted_by_architect")?,
                at: row.get("created_at")?,
            };
            let Some(task) = wanted.task else {
                revisions.push(revision);
                continue;
            };
            let names_it = |edit: &Edit| subjects(edit).contains(&Reference::Id(task.0));
            if revision.edits.iter().any(names_it) {
                revisions.push(revision);
            } else if self.added_tasks(project, &revision)?.contains(&task) {
                revisions.push(revision);
                // Nothing older can be about it.
                break;
            }
        }
        Ok(revisions)
    }

    /// The numbers of the tasks that a revision added. They are not stored with its edits, but new
    /// tasks are those that the graph did not have before.
    fn added_tasks(&self, project: ProjectId, revision: &Revision) -> Result<BTreeSet<TaskId>> {
        let before = self.task_ids(project, revision.number - 1)?;
        let mut added = self.task_ids(project, revision.number)?;
        added.retain(|id| !before.contains(id));

        // A task that the same change removed or split again is in neither graph. New tasks are
        // numbered without gaps in the order of their keys, so its neighbors tell its number.
        let keys = new_keys(&revision.edits);
        let is_gone = |key: &str| {
            revision.edits.iter().any(|edit| {
                matches!(edit, Edit::RemoveTask { task: Reference::Key(gone) }
                    | Edit::SplitTask { task: Reference::Key(gone), .. } if gone == key)
            })
        };
        let left = (0..).zip(&keys).filter(|(_, key)| !is_gone(key));
        let left: Vec<i64> = left.map(|(index, _)| index).collect();
        if let (Some(id), Some(index)) = (added.first(), left.first()) {
            let first = id.0 - index;
            let expected = left.iter().map(|index| TaskId(first + index));
            if expected.eq(added.iter().copied()) {
                return Ok((first..).zip(&keys).map(|(id, _)| TaskId(id)).collect());
            }
        }
        Ok(added)
    }

    /// The tasks of a revision, without reading the rest of its graph into memory.
    fn task_ids(&self, project: ProjectId, revision: i64) -> Result<BTreeSet<TaskId>> {
        let sql = "SELECT json_extract(task.value, '$.id')
                   FROM revisions, json_each(graph, '$.tasks') task
                   WHERE project_id = ?1 AND number = ?2";
        let mut query = self.db.prepare(sql)?;
        let ids = query.query_map([project.0, revision], |row| Ok(TaskId(row.get(0)?)))?;
        Ok(ids.collect::<rusqlite::Result<_>>()?)
    }
}

/// The keys of the tasks that these edits add, in the order in which they get their numbers.
fn new_keys(edits: &[Edit]) -> Vec<&str> {
    let mut keys = Vec::new();
    for edit in edits {
        match edit {
            Edit::AddTask { key, .. } => keys.push(key.as_str()),
            Edit::SplitTask { into, .. } => keys.extend(into.iter().map(|part| part.key.as_str())),
            _ => {}
        }
    }
    keys
}

/// The existing tasks that an edit is about.
fn subjects(edit: &Edit) -> &[Reference] {
    match edit {
        Edit::UpdateTask { task, .. }
        | Edit::RemoveTask { task }
        | Edit::SetDependencies { task, .. }
        | Edit::SetSpecification { task, .. }
        | Edit::SplitTask { task, .. }
        | Edit::MoveTask { task, .. }
        | Edit::HoldTask { task, .. }
        | Edit::ReleaseTask { task }
        | Edit::SetImages { task, .. }
        | Edit::SetModel { task, .. }
        | Edit::SetApproachFirst { task, .. }
        | Edit::UngroupTasks { task } => std::slice::from_ref(task),
        Edit::GroupTasks { tasks, .. } => tasks,
        Edit::AddMilestone { .. }
        | Edit::UpdateMilestone { .. }
        | Edit::RemoveMilestone { .. }
        | Edit::AddTask { .. } => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Change;
    use choreographer_core::graph::{Author, Part};
    use std::path::Path;

    #[test]
    fn the_revisions_of_a_task_include_the_one_that_added_it() {
        let temp = tempfile::tempdir().unwrap();
        let mut store = Store::open(&temp.path().join("test.db")).unwrap();
        let project = store.project_at(Path::new("/project")).unwrap().id;
        let add = |key: &str| Edit::AddTask {
            key: key.into(),
            milestone: None,
            title: key.into(),
            description: String::new(),
            depends_on: Vec::new(),
        };
        let part = |key: &str| Part {
            key: key.into(),
            title: key.into(),
            description: String::new(),
            depends_on: Vec::new(),
        };
        let hold = |task| Edit::HoldTask {
            task,
            reason: String::new(),
        };
        let changes = [
            // Task 2 is gone at once.
            vec![
                add("a"),
                add("b"),
                add("c"),
                Edit::RemoveTask {
                    task: Reference::Key("b".into()),
                },
            ],
            vec![hold(Reference::Id(1))],
            // Becomes tasks 4 and 5.
            vec![Edit::SplitTask {
                task: Reference::Id(3),
                into: vec![part("d"), part("e")],
            }],
            vec![add("f"), hold(Reference::Key("f".into()))],
            vec![hold(Reference::Id(5))],
            vec![Edit::GroupTasks {
                tasks: vec![Reference::Id(4), Reference::Id(6)],
                text: String::new(),
            }],
        ];
        for (base, edits) in (0..).zip(&changes) {
            let change = Change {
                project,
                base,
                edits,
                reason: "because",
                author: Author::User,
                run: None,
                causes: &[],
            };
            store.change(&change).unwrap();
        }
        let numbers = |task, before| {
            let wanted = Wanted {
                task: Some(TaskId(task)),
                before,
                since: None,
            };
            let found = store.newest_revisions(project, wanted, 20).unwrap();
            found.iter().map(|r| r.number).collect::<Vec<_>>()
        };
        let all: Vec<_> = (1..=7).map(|task| numbers(task, None)).collect();
        let expected: [&[i64]; 7] = [&[2, 1], &[1], &[3, 1], &[6, 3], &[5, 3], &[6, 4], &[]];
        assert_eq!(all, expected);
        assert_eq!(numbers(5, Some(5)), [3]);
    }
}
