//! What is new in a review since the user last decided about another version of the same work.

use crate::adapted::apply;
use crate::server::{Server, State};
use crate::store::StoredAssignment;
use crate::worktree;
use crate::{Error, Result};
use choreographer_core::assignment::{AssignmentId, AssignmentState, NewChanges, Since};
use choreographer_core::protocol::Reply;
use std::path::Path;
use tracing::warn;

impl Server {
    /// Compares without the state's lock. The review is complete without it, so a problem is no
    /// error for the user.
    pub(crate) fn since(&self, assignment: AssignmentId, commit: String) -> Result<Reply> {
        let (project, base, newest, last) = {
            let state = self.state();
            let work = state.store.assignment(assignment)?;
            let project = state.store.project(work.project)?;
            let last = state.store.last_reviewed(assignment)?;
            (project.path, work.base, work.commit, last)
        };
        // Work that has changed in the meantime gets another review.
        let base = base.filter(|_| newest.as_ref() == Some(&commit));
        let last = last.filter(|last| *last != commit);
        let changes = base.zip(last).and_then(|(base, last)| {
            compare(&project, &base, &last, &commit)
                .inspect_err(|error| {
                    warn!(%error, assignment = assignment.0, "could not compare with the last review");
                })
                .ok()
        });
        Ok(Reply::Since(Box::new(Since {
            assignment,
            commit,
            changes,
        })))
    }
}

impl State {
    /// Makes sure that the next version can be compared with this one, which no branch has when
    /// the worker goes on.
    pub(crate) fn keep_reviewed(&self, id: AssignmentId, commit: &str) -> Result<()> {
        let work = self.store.assignment(id)?;
        let path = self.store.project(work.project)?.path;
        if let Err(error) = worktree::keep_reviewed(&path, id, commit) {
            warn!(%error, assignment = id.0, "could not keep the reviewed version");
        }
        Ok(())
    }

    /// Ended work is not reviewed again.
    pub(crate) fn forget_reviewed(&self, work: &StoredAssignment) -> Result<()> {
        let id = work.shown.id;
        let has_ended = matches!(
            work.shown.state,
            AssignmentState::Done | AssignmentState::Cancelled
        );
        // Without a decision there is nothing to forget.
        if !has_ended || self.store.last_reviewed(id)?.is_none() {
            return Ok(());
        }
        let path = self.store.project(work.project)?.path;
        if let Err(error) = worktree::forget_reviewed(&path, id) {
            warn!(%error, assignment = id.0, "could not forget the reviewed version");
        }
        Ok(())
    }
}

/// What the worker did between two versions. `base` is that of the new one.
fn compare(project: &Path, base: &str, last: &str, commit: &str) -> Result<NewChanges> {
    if worktree::only_parent(project, commit)?.is_none() {
        return Err(Error("the work is a merge".into()));
    }
    let (_, applied) = apply(project, base, last)?;
    let changed = worktree::changed_files(project, &applied.tree, commit)?;
    let mut conflicts = applied.conflicts;
    conflicts.retain(|file| changed.contains(file));
    Ok(NewChanges {
        diff: worktree::full_diff(project, &applied.tree, commit, &[])?,
        conflicts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository::git;
    use crate::repository::tests::run_git;
    use choreographer_core::diff::{self, Kind};
    use std::fs;

    struct Project(tempfile::TempDir);

    impl Project {
        /// `code` has ten lines, so that changes at both ends do not touch each other.
        fn new() -> (Self, String) {
            let project = Self(tempfile::tempdir().unwrap());
            let path = project.0.path();
            run_git(path, &["init", "--quiet", "--initial-branch=main"]);
            run_git(path, &["config", "user.name", "Test"]);
            run_git(path, &["config", "user.email", "test@example.invalid"]);
            let start = project.commit(None, &[("code", &code(&[]))]);
            (project, start)
        }

        /// A commit on top of another one, with these files changed.
        fn commit(&self, base: Option<&str>, files: &[(&str, &str)]) -> String {
            let path = self.0.path();
            if let Some(base) = base {
                run_git(path, &["checkout", "--quiet", "--detach", base]);
            }
            for (name, text) in files {
                fs::write(path.join(name), text).unwrap();
            }
            run_git(path, &["add", "--all"]);
            run_git(path, &["commit", "--quiet", "--message", "change"]);
            git(path, &["rev-parse", "HEAD"]).unwrap().unwrap()
        }

        fn compare(&self, base: &str, last: &str, commit: &str) -> Result<NewChanges> {
            compare(self.0.path(), base, last, commit)
        }
    }

    /// Ten lines, some of them replaced.
    fn code(replaced: &[(usize, &str)]) -> String {
        let line = |number| {
            let found = replaced.iter().find(|(at, _)| *at == number);
            found.map_or(format!("line {number}\n"), |(_, text)| format!("{text}\n"))
        };
        (1..=10).map(line).collect()
    }

    /// The added and removed lines.
    fn changed(changes: &NewChanges) -> Vec<(Kind, String)> {
        let rows = diff::parse(&changes.diff).into_iter();
        let rows = rows.filter(|row| matches!(row.kind, Kind::Added | Kind::Removed));
        rows.map(|row| (row.kind, row.text)).collect()
    }

    #[test]
    fn only_what_the_worker_did_is_new_also_after_other_work_was_merged() {
        let (project, start) = Project::new();
        let last = project.commit(Some(&start), &[("code", &code(&[(1, "mine\nextra")]))]);
        let merged = [("code", &*code(&[(10, "theirs")])), ("other", "theirs\n")];
        let base = project.commit(Some(&start), &merged);
        // The worker takes a line back that it had added.
        let new = code(&[(1, "mine"), (10, "theirs")]);
        let commit = project.commit(Some(&base), &[("code", &new)]);
        let changes = project.compare(&base, &last, &commit).unwrap();
        assert_eq!(changed(&changes), [(Kind::Removed, "extra".into())]);
        assert!(changes.conflicts.is_empty());

        // The same work on another base.
        let same = code(&[(1, "mine\nextra"), (10, "theirs")]);
        let commit = project.commit(Some(&base), &[("code", &same)]);
        let changes = project.compare(&base, &last, &commit).unwrap();
        assert_eq!(changes.diff, "");
    }

    #[test]
    fn a_conflict_names_its_file_and_a_merge_is_not_compared() {
        let (project, start) = Project::new();
        let last = project.commit(Some(&start), &[("code", &code(&[(5, "mine")]))]);
        let base = project.commit(Some(&start), &[("code", &code(&[(5, "theirs")]))]);
        let both = code(&[(5, "both")]);
        let commit = project.commit(Some(&base), &[("code", &both), ("new", "")]);
        let changes = project.compare(&base, &last, &commit).unwrap();
        assert_eq!(changes.conflicts, ["code"]);
        let changed = changed(&changes);
        assert!(changed.contains(&(Kind::Removed, "=======".into())));
        assert!(changed.contains(&(Kind::Added, "both".into())));

        let args = ["merge", "--quiet", "--strategy=ours", &last];
        run_git(project.0.path(), &args);
        let merge = git(project.0.path(), &["rev-parse", "HEAD"]);
        let merge = merge.unwrap().unwrap();
        assert!(project.compare(&base, &last, &merge).is_err());
        assert!(project.compare(&merge, &merge, &commit).is_err());
        assert!(project.compare(&base, &"1".repeat(40), &commit).is_err());
    }
}
