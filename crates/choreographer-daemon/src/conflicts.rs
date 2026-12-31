//! What a worker is told when its finished work conflicts with merged work, and whether it goes on
//! in its old session for that.

use crate::reuse::CACHED_FOR;
use crate::server::State;
use crate::store::StoredAssignment;
use crate::{Result, approach};
use choreographer_core::assignment::Misfit;

/// Shown in the output of the work.
pub const FRESH: &str = "A new session resolves the conflicts, because the old one is not cached \
any more and would have to be read again at the full price";

/// Begins what only a new session is told, so it also shows whether that was done.
const FINISHED: &str = "This work is finished already. An earlier session did it, and you go on in \
its place. Only conflicts with other merged work are left.";

impl State {
    /// Prepares a run that starts because finished work does not fit. Returns whether it leaves an
    /// old session behind. What the worker has to know becomes part of its message, so that it is
    /// still there if the run is cut off.
    pub(crate) fn prepare_misfit(&mut self, work: &mut StoredAssignment) -> Result<bool> {
        if !work.outdated {
            return Ok(false);
        }
        let id = work.shown.id;
        let mut is_fresh = false;
        if conflicting_files(work).is_some()
            && let Some(session) = &work.session
            && let Some(ended_at) = self.store.session_ended_at(session)?
        {
            is_fresh = (self.clock)() * 1000 - ended_at >= CACHED_FOR;
        }
        if is_fresh {
            work.session = None;
        }
        let requests = self.store.requested_changes(id)?;
        let prompt = message(work, &requests);
        if is_fresh || prompt != work.prompt {
            self.store.set_message(id, &prompt, is_fresh)?;
            work.prompt = prompt;
        }
        Ok(is_fresh)
    }
}

fn conflicting_files(work: &StoredAssignment) -> Option<&[String]> {
    match work.compared.as_ref()?.misfit()? {
        Misfit::Conflicts(files) => Some(files),
        Misfit::Check { .. } => None,
    }
}

/// The message of the worker with everything that belongs to it. Safe to repeat.
fn message(work: &StoredAssignment, requests: &[String]) -> String {
    let mut parts = vec![work.prompt.clone()];
    if work.session.is_none() && !work.prompt.contains(FINISHED) {
        parts.splice(0..0, for_new_session(work, requests));
    }
    let note = work.compared.as_ref().and_then(|known| known.note.clone());
    parts.extend(note.filter(|note| !work.prompt.contains(note)));
    parts.join("\n\n")
}

/// Nothing if there are no conflicts, or if no worker has done this work before.
fn for_new_session(work: &StoredAssignment, requests: &[String]) -> Option<String> {
    let files = conflicting_files(work)?;
    let commit = work.commit.as_deref()?;
    if work.merges.as_deref() == Some(commit) {
        return None;
    }
    let mut parts = vec![FINISHED.to_owned()];
    if let Some(summary) = &work.shown.summary {
        parts.push(format!(
            "The summary of the finished work:\n\n{summary}\n\nEnd of the summary."
        ));
    }
    for request in requests {
        parts.push(format!(
            "A review of an earlier version requested this, so keep what was done for it:\n\n\
             {request}"
        ));
    }
    parts.push(format!(
        "The files with conflicts:\n\n{}",
        approach::listed_files(files)
    ));
    parts.push(format!(
        "The finished work is the commit {commit}. These commands show what you need:\n\n\
         - `git diff {commit}^ {commit}`: the finished work. Add `-- FILE` for one file.\n\
         - `git log --oneline {commit}^..HEAD`: what was merged since.\n\
         - `git diff {commit}^ HEAD -- FILE`: how that changed a file.\n\
         - `git diff`: your files as they are now, with the finished work applied again."
    ));
    parts.push(
        "Do not do the task again. Only resolve the conflicts, and keep both changes. The user \
         reviews the summary that you hand in, so describe the whole work in it and not only the \
         conflicts."
            .into(),
    );
    Some(parts.join("\n\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Provider;
    use crate::runs::Job;
    use crate::server::tests::state;
    use crate::store::{Compared, Owner};
    use choreographer_core::assignment::{Fit, Found, Outcome, RunEnd};
    use choreographer_core::protocol::WorkerCall;
    use choreographer_core::usage::RunKind;

    /// The next run of work that did not fit, this long after its worker had handed it in.
    fn next_run(misfit: Misfit, passed: i64) -> (tempfile::TempDir, State, Job) {
        let temp = tempfile::tempdir().unwrap();
        let (paths, mut state) = state(temp.path());
        let store = &mut state.store;
        let project = store.project_at(temp.path()).unwrap().id;
        let id = (store.add_task(project, "Title", "Text", Default::default())).unwrap();
        let owner = Owner::Assignment(id);
        store
            .set_session(owner, Provider::Claude, Some("old"))
            .unwrap();
        let mut hand_in = |commit: &str, end: &RunEnd, compared: Option<&Compared>| {
            let run = store.start_run(id, RunKind::Work).unwrap();
            store.set_run_session(run, Some("old")).unwrap();
            store.set_work(id, "base", commit, &[], compared).unwrap();
            let call = WorkerCall::SubmitWork {
                outcome: Outcome::Changed,
                summary: "It sorts by name".into(),
                commit_text: None,
                tasks: Vec::new(),
            };
            store.end_run(run, end, Some(&call), None).unwrap();
            if commit == "one" {
                store.review(id, "one", Some("Use fewer words")).unwrap();
            }
        };
        hand_in("one", &RunEnd::ForReview { by_agent: false }, None);
        let compared = Compared {
            integrated: "tip".into(),
            tree: None,
            fit: Fit::Misfit(misfit.clone()),
            checks: None,
            note: None,
        };
        let end = RunEnd::Outdated(Found::BeforeApproval, misfit);
        hand_in("two", &end, Some(&compared));
        let ended_at = store.session_ended_at("old").unwrap().unwrap();
        // The clock has seconds.
        state.clock = Box::new(move || (ended_at + passed) / 1000);
        let work = state.store.assignment(id).unwrap();
        let project = state.store.project(project).unwrap();
        let job = state.job(&paths, project, work, Some(1)).unwrap();
        (temp, state, job)
    }

    fn conflict() -> Misfit {
        Misfit::Conflicts(vec!["src/a.rs".into()])
    }

    #[test]
    fn a_late_conflict_starts_a_new_session_that_knows_the_work() {
        let (_temp, state, job) = next_run(conflict(), CACHED_FOR + 1000);
        assert!(job.is_fresh);
        assert_eq!(job.assignment.session, None);
        let stored = state.store.assignment(job.assignment.shown.id).unwrap();
        assert_eq!(stored.session, None);
        // It is still there if the run is cut off.
        assert_eq!(stored.prompt, job.assignment.prompt);
        for part in [
            FINISHED,
            "It sorts by name",
            "Use fewer words",
            "- src/a.rs",
            "`git diff two^ two`",
            "conflict markers now: src/a.rs",
        ] {
            assert!(stored.prompt.contains(part), "{part}: {}", stored.prompt);
        }
        // The runs of the old session keep it, so they still count.
        assert!(state.store.session_ended_at("old").unwrap().is_some());
        assert_eq!(message(&stored, &[]), stored.prompt);
    }

    #[test]
    fn other_runs_go_on_in_the_old_session() {
        let check = Misfit::Check {
            command: "make test".into(),
            output: String::new(),
            alone: false,
        };
        for (misfit, passed) in [(conflict(), CACHED_FOR - 1000), (check, 10 * CACHED_FOR)] {
            let (_temp, _state, job) = next_run(misfit, passed);
            assert!(!job.is_fresh);
            assert_eq!(job.assignment.session.as_deref(), Some("old"));
            assert!(!job.assignment.prompt.contains(FINISHED));
        }
    }
}
