//! The steps and notes that workers report. They belong to the assignment and not to a run, so
//! they stay when the work continues later.

use super::{Store, now};
use crate::Result;
use choreographer_core::assignment::AssignmentId;
use choreographer_core::progress::{Note, ProgressReport};
use choreographer_core::project::ProjectId;
use rusqlite::params;
use std::collections::HashMap;

/// How many notes of an assignment are read. The older ones are only in the database.
const NEWEST: usize = 50;

impl Store {
    /// Replaces the steps and adds the note. The report must have been checked.
    pub fn report_progress(&mut self, id: AssignmentId, report: &ProgressReport) -> Result<()> {
        let steps = serde_json::to_string(&report.steps).expect("strings are valid JSON");
        let transaction = self.db.transaction()?;
        transaction.execute(
            "UPDATE assignments SET steps = ?2, steps_done = ?3 WHERE id = ?1",
            params![id.0, steps, report.done as i64],
        )?;
        transaction.execute(
            "INSERT INTO notes (assignment_id, text, created_at) VALUES (?1, ?2, ?3)",
            params![id.0, report.note, now()],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub(super) fn notes_of(&self, id: AssignmentId) -> Result<Vec<Note>> {
        let mut notes = self.notes("SELECT ?1", id.0)?;
        Ok(notes.remove(&id).unwrap_or_default())
    }

    pub(super) fn notes_by_assignment(
        &self,
        project: ProjectId,
    ) -> Result<HashMap<AssignmentId, Vec<Note>>> {
        self.notes(
            "SELECT id FROM assignments WHERE project_id = ?1",
            project.0,
        )
    }

    /// The newest notes of the assignments that a query selects, oldest first.
    fn notes(&self, assignments: &str, id: i64) -> Result<HashMap<AssignmentId, Vec<Note>>> {
        let sql = format!(
            "SELECT assignment_id, created_at, text FROM (
                 SELECT *, row_number() OVER (PARTITION BY assignment_id ORDER BY id DESC) AS place
                 FROM notes WHERE assignment_id IN ({assignments}))
             WHERE place <= {NEWEST} ORDER BY id"
        );
        let mut query = self.db.prepare(&sql)?;
        let mut rows = query.query([id])?;
        let mut notes: HashMap<_, Vec<_>> = HashMap::new();
        while let Some(row) = rows.next()? {
            let (at, text) = (row.get(1)?, row.get(2)?);
            let notes = notes.entry(AssignmentId(row.get(0)?)).or_default();
            notes.push(Note { at, text });
        }
        Ok(notes)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{MIGRATIONS, migrate};
    use super::*;
    use choreographer_core::assignment::{Outcome, RunEnd};
    use choreographer_core::progress::WorkProgress;
    use choreographer_core::protocol::WorkerCall;
    use choreographer_core::usage::RunKind;
    use rusqlite::Connection;
    use std::path::Path;

    fn report(steps: &[&str], done: usize, note: &str) -> ProgressReport {
        let steps = steps.iter().map(|step| (*step).to_owned()).collect();
        let note = note.into();
        ProgressReport { steps, done, note }
    }

    fn texts(progress: &WorkProgress) -> Vec<&str> {
        progress.notes.iter().map(|note| &*note.text).collect()
    }

    fn submit(store: &mut Store, id: AssignmentId) {
        let run = store.start_run(id, RunKind::Work).unwrap();
        let (outcome, summary) = (Outcome::NoChange, "Done".into());
        let call = WorkerCall::SubmitWork {
            outcome,
            summary,
            commit_text: None,
            decision: None,
            tasks: Vec::new(),
        };
        store
            .end_run(run, &RunEnd::Submitted, Some(&call), None)
            .unwrap();
    }

    #[test]
    fn steps_and_notes_survive_a_restart_and_further_runs() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("test.db");
        let mut store = Store::open(&file).unwrap();
        let project = store.project_at(Path::new("/project")).unwrap().id;
        let id = store
            .add_task(project, "Task", "x", Default::default())
            .unwrap();
        let other = store
            .add_task(project, "Other", "x", Default::default())
            .unwrap();
        let run = store.start_run(id, RunKind::Work).unwrap();
        store
            .report_progress(id, &report(&["a", "b"], 0, "One"))
            .unwrap();
        store
            .report_progress(id, &report(&["a", "b"], 1, "Two"))
            .unwrap();
        store
            .end_run(run, &RunEnd::Interrupted, None, None)
            .unwrap();
        drop(store);

        let mut store = Store::open(&file).unwrap();
        store.start_run(id, RunKind::Work).unwrap();
        let progress = store.assignment(id).unwrap().shown.progress;
        assert_eq!((progress.steps.len(), progress.done), (2, 1));
        assert_eq!(texts(&progress), ["One", "Two"]);
        assert!(progress.notes[0].at > 0);
        store
            .report_progress(id, &report(&["a", "b", "c"], 2, "Three"))
            .unwrap();
        let all = store.assignments(project).unwrap();
        assert_eq!(all[0].shown, store.assignment(id).unwrap().shown);
        assert_eq!(all[0].shown.progress.steps, ["a", "b", "c"]);
        assert_eq!(texts(&all[0].shown.progress), ["One", "Two", "Three"]);
        assert_eq!(all[1].shown.id, other);
        assert_eq!(*all[1].shown.progress, WorkProgress::default());
    }

    #[test]
    fn handing_in_the_work_finishes_only_the_last_step() {
        let temp = tempfile::tempdir().unwrap();
        let mut store = Store::open(&temp.path().join("test.db")).unwrap();
        let project = store.project_at(Path::new("/project")).unwrap().id;
        for (steps, done, expected) in [
            (&["a", "b", "c"][..], 2, 3),
            (&["a", "b", "c"], 1, 1),
            (&["a", "b", "c"], 3, 3),
            (&[], 0, 0),
        ] {
            let id = store
                .add_task(project, "Task", "x", Default::default())
                .unwrap();
            if !steps.is_empty() {
                store
                    .report_progress(id, &report(steps, done, "x"))
                    .unwrap();
            }
            submit(&mut store, id);
            assert_eq!(store.assignment(id).unwrap().shown.progress.done, expected);
        }
    }

    #[test]
    fn only_the_newest_notes_are_read() {
        let temp = tempfile::tempdir().unwrap();
        let mut store = Store::open(&temp.path().join("test.db")).unwrap();
        let project = store.project_at(Path::new("/project")).unwrap().id;
        let id = store
            .add_task(project, "Task", "x", Default::default())
            .unwrap();
        for number in 0..=NEWEST {
            store
                .report_progress(id, &report(&["a"], 0, &number.to_string()))
                .unwrap();
        }
        let progress = store.assignment(id).unwrap().shown.progress;
        assert_eq!(progress.notes.len(), NEWEST);
        assert_eq!(progress.notes[0].text, "1");
        assert_eq!(progress.notes[NEWEST - 1].text, NEWEST.to_string());
    }

    #[test]
    fn work_from_before_there_were_reports_has_none_and_can_get_some() {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db, &MIGRATIONS[..8]).unwrap();
        db.execute_batch(
            "INSERT INTO projects (id, path, created_at) VALUES (1, '/a', 0);
             INSERT INTO assignments (id, project_id, state, prompt, created_at)
                 VALUES (1, 1, 'running', '', 0);
             INSERT INTO tasks (project_id, assignment_id, title, description, created_at)
                 VALUES (1, 1, 'Old', '', 0);",
        )
        .unwrap();
        migrate(&mut db, MIGRATIONS).unwrap();
        let mut store = Store::with(db);
        let id = AssignmentId(1);
        let work = store.assignment(id).unwrap().shown;
        assert_eq!(
            (&*work.title, *work.progress),
            ("Old", WorkProgress::default())
        );
        store
            .report_progress(id, &report(&["a"], 0, "New"))
            .unwrap();
        let progress = store.assignment(id).unwrap().shown.progress;
        assert_eq!(texts(&progress), ["New"]);
    }
}
