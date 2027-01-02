//! Bringing the integrated work into the main branch. Only the user starts this.

use crate::config::ProjectConfig;
use crate::repository::{self, git};
use crate::worktree::{self, INTEGRATION};
use crate::{Error, Result};
use choreographer_client::start;
use choreographer_core::graph::TaskId;
use std::collections::HashMap;
use std::fmt;
use std::path::Path;
use std::process::Command;

/// How far the main branch has moved.
#[derive(Debug)]
pub struct Promoted {
    main: String,
    /// None if it already had everything.
    pub commits: usize,
}

impl fmt::Display for Promoted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { main, commits } = self;
        match commits {
            0 => write!(f, "{main} already has all merged work."),
            1 => write!(f, "{main} moved forward by 1 commit."),
            _ => write!(f, "{main} moved forward by {commits} commits."),
        }
    }
}

/// Does it without the daemon, with everything that is merged.
pub fn promote_all(path: &Path) -> Result<Promoted> {
    let project = repository::resolve(path)?;
    let config = ProjectConfig::load(&project)?;
    promote(&project, config.main_branch.as_deref(), None)
}

/// Moves the main branch forward to the integrated work, or only up to the commit that the user
/// has `seen`, if more was merged since. `main` is the branch from the settings.
pub fn promote(path: &Path, main: Option<&str>, seen: Option<&str>) -> Result<Promoted> {
    let project = repository::resolve(path)?;
    let main = repository::main_branch(&project, main)?;
    let main = main.ok_or_else(|| {
        Error(
            "The main branch is unknown. Set `main_branch` in choreographer.toml, and try again."
                .into(),
        )
    })?;
    let from = worktree::tip(&project, &main)?.ok_or_else(|| {
        Error(format!(
            "There is no branch {main}. Set `main_branch` in choreographer.toml to the branch \
             that you release from, and try again."
        ))
    })?;
    let integrated = worktree::tip(&project, INTEGRATION)?.ok_or_else(|| {
        Error(format!(
            "There is no branch {INTEGRATION}, because no work was merged yet."
        ))
    })?;
    let to = match seen {
        Some(seen) if !worktree::is_ancestor(&project, seen, &integrated)? => {
            return Err(Error(format!(
                "{INTEGRATION} was changed and does not have what you saw any more. Look at the \
                 list again, and try again."
            )));
        }
        Some(seen) => seen.to_owned(),
        None => integrated,
    };
    if worktree::is_ancestor(&project, &to, &from)? {
        return Ok(Promoted { main, commits: 0 });
    }
    if !worktree::is_ancestor(&project, &from, &to)? {
        return Err(Error(format!(
            "{main} has commits that were not checked together with the merged work. Open the \
             project in the TUI or the web app, which brings them in by itself unless the project \
             is paused. In the web app, a stopped project also needs \"Start\". Try again when \
             \"Bring in new commits from {main}\" is merged."
        )));
    }
    let missing = missing(&project, Some(&from), &to, &HashMap::new())?;
    if let Some(checkout) = worktree::checkout_of(&project, &main)? {
        let shown = checkout.display();
        let changes = git(
            &checkout,
            &["status", "--porcelain", "--untracked-files=no"],
        )?;
        if changes.is_none_or(|changes| !changes.is_empty()) {
            return Err(Error(format!(
                "{shown} has changes that are not committed. Commit or stash them, and try again."
            )));
        }
        // Git itself refuses to overwrite files that it does not track.
        run(&checkout, &["merge", "--quiet", "--ff-only", &to])?;
    } else {
        let reference = format!("refs/heads/{main}");
        run(&project, &["update-ref", &reference, &to, &from])?;
    }
    let commits = missing.map_or(0, |missing| missing.commits);
    Ok(Promoted { main, commits })
}

/// Merged commits that the main branch does not have.
#[derive(Debug)]
pub struct Missing {
    pub commits: usize,
    /// The tasks that they belong to, the newest first.
    pub tasks: Vec<TaskId>,
}

/// What `integrated` has and the main branch has not, or the current commit of the project if
/// there is no main branch. Nothing if both have the same. `finished` has the commits with finished
/// work, because the settings can leave out the line that names the task.
pub fn missing(
    project: &Path,
    main: Option<&str>,
    integrated: &str,
    finished: &HashMap<String, Vec<TaskId>>,
) -> Result<Option<Missing>> {
    let range = format!("{}..{integrated}", main.unwrap_or("HEAD"));
    // Each line has the commit, its parents, and after a dot the tasks that its message names.
    let format =
        "--format=%H %P.%(trailers:key=Choreographer-Task,valueonly,unfold,separator=%x20)";
    let lines = git(project, &["rev-list", "--no-commit-header", format, &range])?;
    let lines = lines.ok_or_else(|| Error(format!("git could not list the commits {range}")))?;
    let mut tasks = Vec::new();
    for line in lines.lines() {
        let (ids, named) = line.split_once('.').unwrap_or((line, ""));
        let mut ids = ids.split_whitespace();
        let commit = ids.next();
        // A merge brings in the work of its other parents. Without them, new commits of the main
        // branch would not be found, because they are on both branches. The first parent is what
        // was integrated before, which can be on the main branch already.
        let known = commit.into_iter().chain(ids.skip(1));
        let known = known.filter_map(|id| finished.get(id)).flatten().copied();
        let named = named
            .split_whitespace()
            .filter_map(|word| word.parse().ok());
        for task in named.map(TaskId).chain(known) {
            if !tasks.contains(&task) {
                tasks.push(task);
            }
        }
    }
    let commits = lines.lines().count();
    Ok((commits > 0).then_some(Missing { commits, tasks }))
}

fn run(directory: &Path, args: &[&str]) -> Result<()> {
    let output = start::output(Command::new("git").arg("-C").arg(directory).args(args))?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr);
        return Err(Error(format!(
            "Nothing was changed, because git refused it. Solve this in {}, and try again: {}",
            directory.display(),
            reason.trim()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository::tests::run_git;

    #[test]
    fn tasks_are_found_with_and_without_the_line_in_their_commits() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path();
        run_git(project, &["init", "--quiet"]);
        run_git(project, &["config", "user.name", "Test"]);
        run_git(project, &["config", "user.email", "test@example.invalid"]);
        run_git(
            project,
            &["commit", "--quiet", "--allow-empty", "--message", "start"],
        );
        let commit = |parents: &[&str], message: &str| {
            worktree::commit_tree(project, "HEAD^{tree}", parents, message).unwrap()
        };
        let line = |title: &str, task: i64| format!("{title}\n\nChoreographer-Task: {task}");
        // This work is on main already, and so are the user's own commits, which task 5 brings in.
        let promoted = commit(&["HEAD"], "Promoted");
        let main = commit(&[&promoted], "By the user");

        let old = commit(&[&promoted], &line("Old", 2));
        let old_merge = commit(&[&promoted, &old], &line("Merge \"Old\"", 2));
        let both = commit(&[&old_merge], &line("Both", 3));
        let new = commit(&[&old_merge], "New");
        let new_merge = commit(&[&both, &new], "Merge \"New\"");
        let sync = commit(&[&new_merge, &main], "Merge \"Bring in new commits\"");
        let waiting = commit(&[&sync], "Waits for a review");

        let finished = [
            (&promoted, 1),
            (&both, 3),
            (&new, 4),
            (&main, 5),
            (&waiting, 6),
        ];
        let finished = finished.map(|(commit, task)| (commit.clone(), vec![TaskId(task)]));
        let found = missing(project, Some(&main), &sync, &finished.into()).unwrap();
        let Missing { commits, mut tasks } = found.unwrap();
        // The commits are of the same second, so git can list them in another order.
        tasks.sort_unstable_by_key(|task| task.0);
        assert_eq!((commits, tasks), (6, [2, 3, 4, 5].map(TaskId).into()));
        let nothing = missing(project, Some(&sync), &sync, &HashMap::new());
        assert!(nothing.unwrap().is_none());
    }
}
