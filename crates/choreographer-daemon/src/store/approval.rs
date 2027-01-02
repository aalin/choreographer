//! What the user approved, while that work is adapted because other work was merged.

use super::fit;
use crate::Result;
use choreographer_core::assignment::{AssignmentId, Misfit};
use rusqlite::{OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};

/// The user's approval of work that did not fit any more when it was merged. It exists until the
/// user decides about the work again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approval {
    /// Exactly what the user approved. Later versions are always compared with this one, so small
    /// differences cannot add up.
    pub commit: String,
    /// Why the work had to be adapted, oldest first.
    pub misfits: Vec<Misfit>,
    /// Why the user has to decide about the next version, whatever differs.
    pub needs_user: Option<String>,
}

impl Approval {
    /// In doubt the user decides, so what cannot be read is not the same as no approval.
    pub(super) fn parse(text: Option<String>) -> Option<Self> {
        let text = text?;
        Some(serde_json::from_str(&text).unwrap_or_else(|_| Self {
            commit: String::new(),
            misfits: Vec::new(),
            needs_user: Some("the approved version is not known any more".into()),
        }))
    }

    /// What the user reads first when they have to look at the work again.
    pub(super) fn introduction(&self) -> String {
        let reason = self.misfits.first();
        let reason = reason.map_or(String::new(), |misfit| format!(" ({misfit})"));
        format!(
            "You approved this work before. It did not fit the merged work{reason}, so its worker \
             adapted it."
        )
    }
}

fn read(transaction: &Transaction<'_>, id: AssignmentId) -> Result<Option<Approval>> {
    let sql = "SELECT approval FROM assignments WHERE id = ?1";
    let text = transaction.query_row(sql, [id.0], |row| row.get(0))?;
    Ok(Approval::parse(text))
}

fn write(transaction: &Transaction<'_>, id: AssignmentId, approval: &Approval) -> Result<()> {
    let text = serde_json::to_string(approval).expect("an approval is valid JSON");
    let sql = "UPDATE assignments SET approval = ?2 WHERE id = ?1";
    transaction.execute(sql, params![id.0, text])?;
    Ok(())
}

/// Remembers why work does not fit. If the user approved exactly this work, this is where the
/// approval begins to count for an adapted version. `is_approved` is false while the work still
/// waits for a decision, or was not handed in yet.
pub(super) fn does_not_fit(
    transaction: &Transaction<'_>,
    id: AssignmentId,
    misfit: &Misfit,
    is_approved: bool,
) -> Result<()> {
    // Whoever compares both versions has to know all files, and not only those for the worker.
    let mut misfit = misfit.clone();
    if let Misfit::Conflicts(files) = &mut misfit
        && let Some(compared) = fit::read(transaction, id)?
    {
        let missing = compared.stale.into_iter().filter(|f| !files.contains(f));
        let missing: Vec<_> = missing.collect();
        files.extend(missing);
    }
    if let Some(mut approval) = read(transaction, id)? {
        approval.misfits.push(misfit);
        return write(transaction, id, &approval);
    }
    if !is_approved {
        return Ok(());
    }
    // Only the last decision counts, and only for the commit that it was about. Work that brings
    // in the main branch is a merge, which cannot be compared like other work.
    let sql = "SELECT a.work_commit FROM assignments a
               JOIN reviews r ON r.id = (SELECT max(id) FROM reviews WHERE assignment_id = a.id)
               WHERE a.id = ?1 AND a.merges IS NULL AND r.reviewer = 'user' AND r.approved
                   AND r.work_commit = a.work_commit";
    let commit = transaction.query_row(sql, [id.0], |row| row.get(0));
    let Some(commit) = commit.optional()? else {
        return Ok(());
    };
    let approval = Approval {
        commit,
        misfits: vec![misfit],
        needs_user: None,
    };
    write(transaction, id, &approval)
}

/// Makes sure that the user decides about the next version. The first reason stays.
pub(super) fn needs_user(
    transaction: &Transaction<'_>,
    id: AssignmentId,
    reason: &str,
) -> Result<()> {
    if let Some(mut approval) = read(transaction, id)? {
        approval.needs_user.get_or_insert_with(|| reason.into());
        write(transaction, id, &approval)?;
    }
    Ok(())
}

/// The work waits for the user from now on, so no agent may decide in their place.
pub(super) fn waits(transaction: &Transaction<'_>, id: AssignmentId) -> Result<()> {
    needs_user(
        transaction,
        id,
        "an earlier adapted version already waited for your decision",
    )
}

#[cfg(test)]
mod tests {
    use super::super::{By, Store};
    use super::*;
    use choreographer_core::assignment::{Adapted, AssignmentState, Found, MAX_MISFITS, RunEnd};
    use choreographer_core::protocol::{Verdict, WorkerCall};
    use choreographer_core::question::{Answer, Part};
    use choreographer_core::usage::RunKind;
    use std::path::Path;

    impl Store {
        fn approval(&self, id: AssignmentId) -> Option<Approval> {
            self.assignment(id).unwrap().approval
        }
    }

    fn conflict() -> Misfit {
        Misfit::Conflicts(vec!["file".into()])
    }

    fn run(store: &mut Store, id: AssignmentId, kind: RunKind, end: &RunEnd) {
        let run = store.start_run(id, kind).unwrap();
        store.end_run(run, end, None, None).unwrap();
    }

    fn hand_in(store: &mut Store, id: AssignmentId, commit: &str, end: &RunEnd) {
        let run = store.start_run(id, RunKind::Work).unwrap();
        store.set_work(id, "base", commit, &[], None).unwrap();
        store.end_run(run, end, None, None).unwrap();
    }

    fn merge_fails(store: &mut Store, id: AssignmentId) {
        let end = RunEnd::Outdated(Found::AfterApproval, conflict());
        run(store, id, RunKind::Merge, &end);
    }

    fn state(store: &Store, id: AssignmentId) -> AssignmentState {
        store.assignment(id).unwrap().shown.state
    }

    /// Work that waits for a review.
    fn waiting() -> (tempfile::TempDir, Store, AssignmentId) {
        let temp = tempfile::tempdir().unwrap();
        let mut store = Store::open(&temp.path().join("test.db")).unwrap();
        let project = store.project_at(Path::new("/a")).unwrap().id;
        let id = store
            .add_task(project, "Task", "", Default::default())
            .unwrap();
        hand_in(
            &mut store,
            id,
            "one",
            &RunEnd::ForReview { by_agent: false },
        );
        (temp, store, id)
    }

    /// Work that the user approved as the commit `one`, and that did not fit.
    fn outdated() -> (tempfile::TempDir, Store, AssignmentId) {
        let (temp, mut store, id) = waiting();
        store.review(id, "one", None, By::User).unwrap();
        merge_fails(&mut store, id);
        (temp, store, id)
    }

    #[test]
    fn the_users_own_approval_is_kept_over_several_versions_until_the_limit() {
        let (_temp, mut store, id) = outdated();
        let approval = store.approval(id).unwrap();
        assert_eq!((&*approval.commit, approval.needs_user), ("one", None));
        for version in ["two", "three"] {
            let for_agent = RunEnd::Adapted(Adapted::ForAgent);
            hand_in(&mut store, id, version, &for_agent);
            assert_eq!(state(&store, id), AssignmentState::Reviewing);
            let verdict = Verdict {
                approved: true,
                comment: "Same".into(),
            };
            store.agent_review(id, version, &verdict).unwrap();
            run(&mut store, id, RunKind::Review, &RunEnd::Accepted);
            assert_eq!(state(&store, id), AssignmentState::Approved);
            merge_fails(&mut store, id);
            assert_eq!(store.approval(id).unwrap().commit, "one");
        }
        // The agent has decided about later versions.
        assert_eq!(store.last_reviewed(id).unwrap().unwrap(), "one");
        assert_eq!(
            store.approval(id).unwrap().misfits.len(),
            MAX_MISFITS as usize
        );
        assert_eq!(state(&store, id), AssignmentState::InReview);
        assert!(store.approval(id).unwrap().needs_user.is_some());
        let problem = store.assignment(id).unwrap().shown.problem.unwrap();
        assert!(problem.starts_with("You approved this work before."));
        assert!(problem.contains("3 times"), "{problem}");

        // A new decision starts again.
        store.review(id, "three", None, By::User).unwrap();
        assert_eq!(store.approval(id), None);
        merge_fails(&mut store, id);
        assert_eq!(store.approval(id).unwrap().commit, "three");
        assert_eq!(state(&store, id), AssignmentState::Queued);
    }

    #[test]
    fn only_the_users_approval_of_this_commit_counts() {
        // An agent approved it.
        let (_temp, mut store, id) = waiting();
        store.review(id, "one", Some("Shorter"), By::User).unwrap();
        hand_in(&mut store, id, "two", &RunEnd::ForReview { by_agent: true });
        let verdict = Verdict {
            approved: true,
            comment: String::new(),
        };
        store.agent_review(id, "two", &verdict).unwrap();
        run(&mut store, id, RunKind::Review, &RunEnd::Accepted);
        merge_fails(&mut store, id);
        assert_eq!(store.approval(id), None);

        // The user approved another commit.
        let (_temp, mut store, id) = waiting();
        store.review(id, "one", None, By::User).unwrap();
        store.set_work(id, "base", "other", &[], None).unwrap();
        merge_fails(&mut store, id);
        assert_eq!(store.approval(id), None);

        // A connected agent approved it.
        let (_temp, mut store, id) = waiting();
        let by = By::Connected {
            name: "Codex",
            reason: "Good",
        };
        store.review(id, "one", None, by).unwrap();
        merge_fails(&mut store, id);
        assert_eq!(store.approval(id), None);
        assert_eq!(store.last_reviewed(id).unwrap(), None);

        // Nobody approved it.
        let (_temp, mut store, id) = waiting();
        let compared = super::super::Compared {
            integrated: "tip".into(),
            tree: None,
            fit: choreographer_core::assignment::Fit::Misfit(conflict()),
            checks: None,
            ..super::super::Compared::default()
        };
        assert!(store.misfit(id, "one", &compared).unwrap());
        assert_eq!(store.approval(id), None);
    }

    #[test]
    fn other_decisions_leave_the_next_version_to_the_user() {
        let (_temp, mut store, id) = outdated();
        run(&mut store, id, RunKind::Work, &RunEnd::Failed("x".into()));
        store.retry(id).unwrap();
        assert!(store.approval(id).unwrap().needs_user.is_some());

        let (_temp, mut store, id) = outdated();
        let question = WorkerCall::AskQuestion {
            parts: vec![Part::new("Which one?", &[])],
        };
        let asked = store.start_run(id, RunKind::Work).unwrap();
        store
            .end_run(asked, &RunEnd::Asked, Some(&question), None)
            .unwrap();
        assert_eq!(store.approval(id).unwrap().needs_user, None);
        let question = store.assignment(id).unwrap().shown.question.unwrap();
        store
            .answer(id, question.id, &[Answer::own("The other one")], By::User)
            .unwrap();
        assert!(store.approval(id).unwrap().needs_user.is_some());

        let (_temp, mut store, id) = outdated();
        let end = RunEnd::Adapted(Adapted::ForAgent);
        hand_in(&mut store, id, "two", &end);
        run(&mut store, id, RunKind::Review, &RunEnd::Crashed);
        assert_eq!(state(&store, id), AssignmentState::InReview);
        assert!(store.approval(id).unwrap().needs_user.is_some());
        store.review(id, "two", Some("Shorter"), By::User).unwrap();
        assert_eq!(store.approval(id), None);
    }

    #[test]
    fn a_worker_that_crashed_goes_on_with_the_same_approval() {
        let (_temp, mut store, id) = outdated();
        let before = store.approval(id);
        run(&mut store, id, RunKind::Work, &RunEnd::Crashed);
        run(&mut store, id, RunKind::Work, &RunEnd::Interrupted);
        assert_eq!(store.approval(id), before);
    }

    #[test]
    fn an_approval_that_cannot_be_read_leaves_the_decision_to_the_user() {
        assert_eq!(Approval::parse(None), None);
        let approval = Approval::parse(Some("{\"new\":1}".into())).unwrap();
        assert!(approval.needs_user.is_some());
    }
}
