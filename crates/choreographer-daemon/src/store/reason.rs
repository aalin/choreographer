//! Why the next run of a worker starts. It is kept with the work, and each run gets it when it
//! starts. So whatever only lets the work go on, such as an answer, has nothing to do here.

use crate::Result;
use choreographer_core::assignment::{AssignmentId, Misfit, RunEnd};
use choreographer_core::usage::WorkReason;
use rusqlite::{Transaction, params};

pub(super) fn of_misfit(misfit: &Misfit) -> WorkReason {
    match misfit {
        Misfit::Conflicts(_) => WorkReason::Conflicts,
        Misfit::Check { .. } => WorkReason::FailedChecks,
    }
}

/// The same if somebody requested changes. The work may not fit either, and only conflicts are more
/// important.
pub(super) fn of_changes(misfit: Option<&Misfit>) -> WorkReason {
    match misfit {
        Some(Misfit::Conflicts(_)) => WorkReason::Conflicts,
        _ => WorkReason::RequestedChanges,
    }
}

/// Keeps why the work goes back to its worker after a run that ended like this.
pub(super) fn after(transaction: &Transaction<'_>, id: AssignmentId, end: &RunEnd) -> Result<()> {
    match end {
        RunEnd::Outdated(_, misfit) => set(transaction, id, of_misfit(misfit)),
        RunEnd::ChangesRequested(_) => set(transaction, id, of_changes(None)),
        _ => Ok(()),
    }
}

pub(super) fn set(
    transaction: &Transaction<'_>,
    id: AssignmentId,
    reason: WorkReason,
) -> Result<()> {
    let sql = "UPDATE assignments SET reason = ?2 WHERE id = ?1";
    transaction.execute(sql, params![id.0, reason.as_str()])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::fit::Compared;
    use super::super::{By, MIGRATIONS, Store, migrate};
    use super::*;
    use choreographer_core::assignment::{Fit, Found};
    use choreographer_core::project::ProjectId;
    use choreographer_core::protocol::WorkerCall;
    use choreographer_core::question::{Answer, Part};
    use choreographer_core::usage::{Purpose, RunKind};
    use rusqlite::Connection;
    use std::path::Path;

    const TO_REVIEW: RunEnd = RunEnd::ForReview { by_agent: false };

    fn conflict() -> Misfit {
        Misfit::Conflicts(vec!["file".into()])
    }

    fn check(alone: bool) -> Misfit {
        Misfit::Check {
            command: "test".into(),
            output: String::new(),
            alone,
        }
    }

    struct Work {
        _temp: tempfile::TempDir,
        store: Store,
        project: ProjectId,
        id: AssignmentId,
    }

    impl Work {
        fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let mut store = Store::open(&temp.path().join("test.db")).unwrap();
            let project = store.project_at(Path::new("/a")).unwrap().id;
            let id = store.add_task(project, "Task", "x", Default::default());
            Self {
                _temp: temp,
                store,
                project,
                id: id.unwrap(),
            }
        }

        fn run(&mut self, kind: RunKind, end: &RunEnd) {
            let run = self.store.start_run(self.id, kind).unwrap();
            if kind == RunKind::Work {
                let set = self.store.set_work(self.id, "base", "work", &[], None);
                set.unwrap();
            }
            self.store.end_run(run, end, None, None).unwrap();
        }

        /// The reason of the newest run.
        fn last(&self) -> Option<WorkReason> {
            let runs = self.store.token_runs(self.project).unwrap();
            runs.last().unwrap().reason
        }
    }

    #[test]
    fn each_run_knows_why_it_started() {
        use WorkReason::{Conflicts, FailedChecks, First, RequestedChanges};
        let mut work = Work::new();
        let outdated = |misfit| RunEnd::Outdated(Found::BeforeApproval, misfit);
        work.run(RunKind::Work, &outdated(check(true)));
        assert_eq!(work.last(), Some(First));
        work.run(RunKind::Work, &RunEnd::ForReview { by_agent: true });
        assert_eq!(work.last(), Some(FailedChecks));
        let changes = RunEnd::ChangesRequested("Shorter".into());
        work.run(RunKind::Review, &changes);
        assert_eq!(work.last(), None, "only work has a reason");
        work.run(RunKind::Work, &TO_REVIEW);
        assert_eq!(work.last(), Some(RequestedChanges));

        // The check of waiting work, and the merge of approved work.
        work.run(RunKind::Check, &outdated(conflict()));
        work.run(RunKind::Work, &TO_REVIEW);
        assert_eq!(work.last(), Some(Conflicts));
        work.store.review(work.id, "work", None, By::User).unwrap();
        work.run(RunKind::Merge, &outdated(check(false)));
        work.run(RunKind::Work, &TO_REVIEW);
        assert_eq!(work.last(), Some(FailedChecks));

        // The user wants changes of work that does not fit.
        for (misfit, expected) in [(check(false), RequestedChanges), (conflict(), Conflicts)] {
            let compared = Compared {
                integrated: "tip".into(),
                tree: None,
                fit: Fit::Misfit(misfit),
                checks: None,
                ..Compared::default()
            };
            let kept = work.store.set_compared(work.id, "work", &compared);
            assert!(kept.unwrap());
            work.store
                .review(work.id, "work", Some("Shorter"), By::User)
                .unwrap();
            work.run(RunKind::Work, &TO_REVIEW);
            assert_eq!(work.last(), Some(expected));
        }
    }

    #[test]
    fn a_run_that_only_goes_on_keeps_the_reason() {
        let mut work = Work::new();
        let outdated = RunEnd::Outdated(Found::BeforeApproval, conflict());
        work.run(RunKind::Work, &outdated);
        let run = work.store.start_run(work.id, RunKind::Work).unwrap();
        let question = WorkerCall::AskQuestion {
            parts: vec![Part::new("Which one?", &[])],
        };
        let ended = work
            .store
            .end_run(run, &RunEnd::Asked, Some(&question), None);
        ended.unwrap();
        let shown = work.store.assignment(work.id).unwrap().shown;
        let (question, answers) = (shown.question.unwrap().id, [Answer::own("Both")]);
        let answered = work.store.answer(work.id, question, &answers, By::User);
        answered.unwrap();
        for end in [
            RunEnd::Interrupted,
            RunEnd::LimitReached,
            RunEnd::Crashed,
            RunEnd::Failed("x".into()),
        ] {
            work.run(RunKind::Work, &end);
            assert_eq!(work.last(), Some(WorkReason::Conflicts), "before {end:?}");
        }
        work.store.retry(work.id).unwrap();
        work.run(RunKind::Work, &TO_REVIEW);
        assert_eq!(work.last(), Some(WorkReason::Conflicts));
    }

    #[test]
    fn nobody_guesses_the_reason_of_earlier_runs() {
        let mut db = Connection::open_in_memory().unwrap();
        let ours = |sql: &&str| sql.contains("ALTER TABLE runs ADD COLUMN reason ");
        let before = MIGRATIONS.iter().position(ours).unwrap();
        migrate(&mut db, &MIGRATIONS[..before]).unwrap();
        db.execute_batch(
            "INSERT INTO projects (id, path, created_at) VALUES (1, '/a', 0);
             INSERT INTO assignments (id, project_id, prompt, created_at)
                 VALUES (1, 1, '', 0), (2, 1, '', 0);
             INSERT INTO runs (assignment_id, kind, started_at, ended_at, ending)
                 VALUES (1, 'work', 0, 1, 'Interrupted');",
        )
        .unwrap();
        migrate(&mut db, MIGRATIONS).unwrap();
        let mut store = Store::with(db);
        // One goes on with the old work, and the other one begins.
        store.start_run(AssignmentId(1), RunKind::Work).unwrap();
        store.start_run(AssignmentId(2), RunKind::Work).unwrap();
        let runs = store.token_runs(ProjectId(1)).unwrap();
        let runs: Vec<_> = runs.iter().map(|run| (run.purpose, run.reason)).collect();
        let work = |reason| (Purpose::Work, reason);
        assert_eq!(
            runs,
            [work(None), work(None), work(Some(WorkReason::First))]
        );
    }
}
