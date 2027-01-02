//! Whether finished work fits what was merged since it was finished.

use super::{Store, approval, plan, reason};
use crate::Result;
use choreographer_core::assignment::{
    AssignmentId, AssignmentState, Besides, Check, Fit, Found, MAX_CRASHES, MAX_MISFITS, Misfit,
    Next, Past, RunEnd, after_check, after_misfit,
};
use rusqlite::{Transaction, params};
use serde::{Deserialize, Serialize};

/// What is known about finished work together with the integration branch.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Compared {
    /// The integrated commit that the work was compared with.
    pub integrated: String,
    /// The files that both result in. Empty if there are conflicts.
    pub tree: Option<String>,
    pub fit: Fit,
    /// The results on `tree`, once the checks ran.
    pub checks: Option<Vec<Check>>,
    /// What a worker has to know to make it fit, besides the reason.
    #[serde(default)]
    pub note: Option<String>,
    /// Generated files that do not belong to the other files of the work, because they had conflicts.
    /// They are built again before anybody gets or merges the work, and stay here until then.
    #[serde(default)]
    pub stale: Vec<String>,
    /// The command for these files failed, so the worker looks for the cause and may build them.
    #[serde(default)]
    pub build_failed: bool,
}

impl Compared {
    pub fn misfit(&self) -> Option<&Misfit> {
        match &self.fit {
            Fit::Misfit(misfit) => Some(misfit),
            _ => None,
        }
    }

    /// What the worker is told if it does not fit. `by_review` says that changes were requested, too.
    pub(super) fn prompt(&self, found: Found, by_review: bool) -> Option<String> {
        let besides = match (self.build_failed, by_review) {
            (true, _) => Besides::FailedBuild,
            (false, true) => Besides::Changes,
            (false, false) => Besides::Nothing,
        };
        Some(self.misfit()?.prompt_besides(found, besides))
    }

    /// What is still true when the user has requested changes: which files have to be built.
    pub(super) fn after_review(self) -> Option<Self> {
        (!self.stale.is_empty()).then(|| Self {
            integrated: self.integrated,
            stale: self.stale,
            build_failed: self.build_failed,
            ..Self::default()
        })
    }

    pub(super) fn to_json(&self) -> String {
        serde_json::to_string(self).expect("a comparison is valid JSON")
    }

    /// What cannot be read is found out again.
    pub(super) fn parse(text: Option<String>) -> Option<Self> {
        serde_json::from_str(&text?).ok()
    }
}

/// What is recorded about finished work.
pub(super) fn read(transaction: &Transaction<'_>, id: AssignmentId) -> Result<Option<Compared>> {
    let sql = "SELECT compared FROM assignments WHERE id = ?1";
    let compared = transaction.query_row(sql, [id.0], |row| row.get(0))?;
    Ok(Compared::parse(compared))
}

/// Replaces what a worker is told about its conflicts if the command for generated files failed.
pub(super) fn explain(
    transaction: &Transaction<'_>,
    id: AssignmentId,
    found: Found,
    next: &mut Next,
) -> Result<()> {
    if next.prompt.is_some()
        && let Some(compared) = read(transaction, id)?.filter(|known| known.build_failed)
    {
        next.prompt = compared.prompt(found, false).or(next.prompt.take());
    }
    Ok(())
}

impl Store {
    /// Remembers which generated files have to be built again before finished work can be used. The
    /// work was just applied to `base`.
    pub fn set_stale(&mut self, id: AssignmentId, base: &str, files: &[String]) -> Result<()> {
        let compared = self.assignment(id)?.compared;
        let compared = Compared {
            stale: files.to_vec(),
            ..compared.unwrap_or_else(|| Compared {
                integrated: base.to_owned(),
                ..Compared::default()
            })
        };
        let sql = "UPDATE assignments SET compared = ?2 WHERE id = ?1";
        self.db.execute(sql, params![id.0, compared.to_json()])?;
        Ok(())
    }

    /// Keeps what was found out about finished work, unless it changed or was sent back since.
    /// Returns whether it was kept.
    pub fn set_compared(
        &mut self,
        id: AssignmentId,
        commit: &str,
        compared: &Compared,
    ) -> Result<bool> {
        let before = self.assignment(id)?.compared;
        // The problem was about what has changed now.
        let solved =
            before.is_some_and(|before| before.misfit().is_some()) && compared.misfit().is_none();
        let sql = "UPDATE assignments SET compared = ?3,
                       problem = CASE WHEN ?4 THEN NULL ELSE problem END
                   WHERE id = ?1 AND work_commit = ?2 AND state IN ('in_review', 'approved')";
        let values = params![id.0, commit, compared.to_json(), solved];
        Ok(self.db.execute(sql, values)? > 0)
    }

    /// Deals with work that waits for a review and does not fit. Returns whether it goes back to
    /// its worker. If that happened too often, the user keeps it and sees why.
    pub fn misfit(&mut self, id: AssignmentId, commit: &str, compared: &Compared) -> Result<bool> {
        let transaction = self.db.transaction()?;
        let sql = "UPDATE assignments SET compared = ?3
                   WHERE id = ?1 AND work_commit = ?2 AND state = 'in_review'";
        let changed = transaction.execute(sql, params![id.0, commit, compared.to_json()])?;
        let Some(misfit) = compared.misfit().filter(|_| changed > 0) else {
            return Ok(false);
        };
        let sql = "SELECT misfits FROM assignments WHERE id = ?1";
        let misfits = transaction.query_row(sql, [id.0], |row| row.get(0))?;
        let mut next = after_misfit(Found::BeforeApproval, misfit, misfits);
        explain(&transaction, id, Found::BeforeApproval, &mut next)?;
        follow(&transaction, id, &next)?;
        if next.state == AssignmentState::Queued {
            reason::set(&transaction, id, reason::of_misfit(misfit))?;
        }
        approval::does_not_fit(&transaction, id, misfit, false)?;
        transaction.commit()?;
        Ok(next.state == AssignmentState::Queued)
    }

    /// Ends work that waits for a review, but whose changes were all merged in another way.
    /// Returns whether it still waited.
    pub fn already_merged(&mut self, id: AssignmentId, commit: &str) -> Result<bool> {
        let sql = "UPDATE assignments SET state = 'done', outcome = 'no_change', problem = NULL,
                       compared = NULL
                   WHERE id = ?1 AND work_commit = ?2 AND state = 'in_review'";
        let transaction = self.db.transaction()?;
        let has_ended = transaction.execute(sql, params![id.0, commit])? > 0;
        if has_ended {
            plan::reopen_undone(&transaction, id)?;
        }
        transaction.commit()?;
        Ok(has_ended)
    }
}

/// Moves an assignment on after a run that only checked whether its work still fits.
pub(super) fn end_check(
    transaction: &Transaction<'_>,
    id: AssignmentId,
    end: &RunEnd,
    state: AssignmentState,
    past: Past,
) -> Result<()> {
    if let Some(mut next) = after_check(end.clone(), state, past) {
        if let RunEnd::Outdated(found, _) = end {
            let found = match state {
                AssignmentState::Approved => Found::AfterApproval,
                _ => *found,
            };
            explain(transaction, id, found, &mut next)?;
        }
        follow(transaction, id, &next)?;
        if next.state == AssignmentState::Queued {
            reason::after(transaction, id, end)?;
        }
        if let RunEnd::Outdated(_, misfit) = end {
            let is_approved = state == AssignmentState::Approved;
            approval::does_not_fit(transaction, id, misfit, is_approved)?;
        }
        if next.state == AssignmentState::InReview {
            approval::waits(transaction, id)?;
        }
        if next.state == AssignmentState::Cancelled {
            plan::reopen(transaction, id)?;
        }
        return Ok(());
    }
    if state != AssignmentState::InReview {
        return Ok(());
    }
    let crashes = match end {
        RunEnd::Crashed => past.crashes + 1,
        RunEnd::Interrupted | RunEnd::LimitReached => past.crashes,
        _ => 0,
    };
    let sql = "UPDATE assignments SET crashes = ?2 WHERE id = ?1";
    transaction.execute(sql, params![id.0, crashes])?;
    if crashes >= MAX_CRASHES {
        // The user can still approve it, and then the merge tries it again.
        if let Some(mut compared) = read(transaction, id)? {
            compared.fit = Fit::Unchecked(format!("it was cut off {MAX_CRASHES} times"));
            let sql = "UPDATE assignments SET compared = ?2, crashes = 0 WHERE id = ?1";
            transaction.execute(sql, params![id.0, compared.to_json()])?;
        }
    }
    Ok(())
}

fn follow(transaction: &Transaction<'_>, id: AssignmentId, next: &Next) -> Result<()> {
    transaction.execute(
        "UPDATE assignments SET state = ?2, prompt = coalesce(?3, prompt), problem = ?4,
             outdated = outdated OR ?5, misfits = misfits + ?5, reminded = 0, crashes = 0
         WHERE id = ?1",
        params![
            id.0,
            next.state.as_str(),
            next.prompt,
            next.problem,
            next.state == AssignmentState::Queued
        ],
    )?;
    Ok(())
}

/// Whether work that did not fit goes back to its worker once more.
pub fn may_go_back(misfits: u32) -> bool {
    misfits + 1 < MAX_MISFITS
}

#[cfg(test)]
mod tests {
    use super::super::{By, MIGRATIONS, migrate};
    use super::*;
    use choreographer_core::usage::RunKind;
    use rusqlite::Connection;
    use std::path::Path;

    fn compared(fit: Fit) -> Compared {
        Compared {
            integrated: "tip".into(),
            tree: None,
            fit,
            checks: None,
            ..Compared::default()
        }
    }

    fn conflict() -> Compared {
        compared(Fit::Misfit(Misfit::Conflicts(vec!["file".into()])))
    }

    /// Work that waits for the user's review.
    fn waiting() -> (tempfile::TempDir, Store, AssignmentId) {
        let temp = tempfile::tempdir().unwrap();
        let mut store = Store::open(&temp.path().join("test.db")).unwrap();
        let project = store.project_at(Path::new("/a")).unwrap().id;
        let id = store
            .add_task(project, "Task", "", Default::default())
            .unwrap();
        hand_in(&mut store, id);
        (temp, store, id)
    }

    fn hand_in(store: &mut Store, id: AssignmentId) {
        let run = store.start_run(id, RunKind::Work).unwrap();
        store.set_work(id, "base", "work", &[], None).unwrap();
        let end = RunEnd::ForReview { by_agent: false };
        store.end_run(run, &end, None, None).unwrap();
    }

    fn state(store: &Store, id: AssignmentId) -> AssignmentState {
        store.assignment(id).unwrap().shown.state
    }

    #[test]
    fn finished_work_is_known_by_its_commit() {
        let (_temp, store, id) = waiting();
        let work = store.assignment(id).unwrap();
        let finished = store.finished_work(work.project).unwrap();
        assert_eq!(
            finished,
            [("work".to_owned(), vec![work.tasks[0].id])].into()
        );
    }

    #[test]
    fn work_that_does_not_fit_goes_back_until_the_user_has_to_decide() {
        let (_temp, mut store, id) = waiting();
        for _ in 1..MAX_MISFITS {
            assert!(store.misfit(id, "work", &conflict()).unwrap());
            let work = store.assignment(id).unwrap();
            assert!(work.outdated && work.prompt.contains("conflict markers now: file"));
            assert_eq!(*work.shown.fit, conflict().fit, "clients can say why");
            // A comparison that comes late must not hide the reason.
            assert!(
                !store
                    .set_compared(id, "work", &compared(Fit::Unknown))
                    .unwrap()
            );
            hand_in(&mut store, id);
            assert_eq!(*store.assignment(id).unwrap().shown.fit, Fit::Fits);
        }
        assert!(!store.misfit(id, "work", &conflict()).unwrap());
        assert_eq!(state(&store, id), AssignmentState::InReview);
        assert!(store.assignment(id).unwrap().shown.problem.is_some());

        // The worker hears about the conflict together with the user's comment.
        store.review(id, "work", Some("Shorter"), By::User).unwrap();
        let work = store.assignment(id).unwrap();
        assert!(work.outdated && work.prompt.contains("Shorter"));
        assert!(work.prompt.contains("conflict markers now: file"));
        // So it also tests what it changes.
        assert!(!work.prompt.contains("no tests"), "{}", work.prompt);
        hand_in(&mut store, id);
        assert!(
            store.misfit(id, "work", &conflict()).unwrap(),
            "it counts anew"
        );
    }

    #[test]
    fn a_problem_goes_away_when_the_work_fits_again() {
        let (_temp, mut store, id) = waiting();
        for _ in 1..MAX_MISFITS {
            store.misfit(id, "work", &conflict()).unwrap();
            hand_in(&mut store, id);
        }
        store.misfit(id, "work", &conflict()).unwrap();
        assert!(
            store
                .set_compared(id, "work", &compared(Fit::Fits))
                .unwrap()
        );
        let shown = store.assignment(id).unwrap().shown;
        assert_eq!((shown.problem, *shown.fit), (None, Fit::Fits));
    }

    #[test]
    fn nothing_changes_for_another_commit_or_after_a_decision() {
        let (_temp, mut store, id) = waiting();
        assert!(!store.misfit(id, "other", &conflict()).unwrap());
        assert!(!store.already_merged(id, "other").unwrap());
        store.review(id, "work", None, By::User).unwrap();
        assert!(!store.misfit(id, "work", &conflict()).unwrap());
        assert!(!store.already_merged(id, "work").unwrap());
        assert_eq!(state(&store, id), AssignmentState::Approved);
    }

    #[test]
    fn a_decision_during_a_check_counts() {
        for (decision, expected) in [
            (None, AssignmentState::Approved),
            (Some("Shorter"), AssignmentState::Queued),
        ] {
            let (_temp, mut store, id) = waiting();
            let run = store.start_run(id, RunKind::Check).unwrap();
            assert_eq!(state(&store, id), AssignmentState::InReview);
            store.review(id, "work", decision, By::User).unwrap();
            store.end_run(run, &RunEnd::StillFits, None, None).unwrap();
            assert_eq!(state(&store, id), expected);
        }
    }

    #[test]
    fn a_check_that_is_cut_off_again_and_again_is_given_up() {
        let (_temp, mut store, id) = waiting();
        store
            .set_compared(id, "work", &compared(Fit::Unknown))
            .unwrap();
        for _ in 0..MAX_CRASHES {
            assert_eq!(*store.assignment(id).unwrap().shown.fit, Fit::Unknown);
            let run = store.start_run(id, RunKind::Check).unwrap();
            store.end_run(run, &RunEnd::Crashed, None, None).unwrap();
        }
        let shown = store.assignment(id).unwrap().shown;
        assert!(matches!(*shown.fit, Fit::Unchecked(_)));
        assert_eq!(shown.state, AssignmentState::InReview);
    }

    #[test]
    fn runs_from_before_there_were_checks_keep_their_kind() {
        let mut db = Connection::open_in_memory().unwrap();
        db.pragma_update(None, "foreign_keys", true).unwrap();
        migrate(&mut db, &MIGRATIONS[..9]).unwrap();
        db.execute_batch(
            "INSERT INTO projects (id, path, created_at) VALUES (1, '/a', 0);
             INSERT INTO assignments (id, project_id, prompt, created_at) VALUES (1, 1, '', 0);
             INSERT INTO runs (id, assignment_id, kind, started_at) VALUES (1, 1, 'merge', 0);
             INSERT INTO revisions (project_id, number, author, run_id, reason, edits, graph,
                 created_at) VALUES (1, 1, 'user', 1, '', '', '', 0);",
        )
        .unwrap();
        migrate(&mut db, MIGRATIONS).unwrap();
        let sql = "SELECT kind FROM runs";
        let kind: String = db.query_row(sql, [], |row| row.get(0)).unwrap();
        assert_eq!(kind, "merge");
        db.execute("UPDATE runs SET kind = 'check'", []).unwrap();
        assert!(db.execute("UPDATE runs SET kind = 'x'", []).is_err());
    }
}
