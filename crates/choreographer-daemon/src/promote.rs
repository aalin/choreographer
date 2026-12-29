//! Bringing the integrated work into the main branch. Only the user starts this.

use crate::config::ProjectConfig;
use crate::repository::{self, git};
use crate::worktree::{self, INTEGRATION};
use crate::{Error, Result};
use choreographer_client::start;
use choreographer_core::graph::TaskId;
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
             project in the TUI, which brings them in by itself unless the project is paused. Try \
             again when \"Bring in new commits from {main}\" is merged."
        )));
    }
    let missing = missing(&project, Some(&from), &to)?;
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
    /// The tasks that they name, the newest first.
    pub tasks: Vec<TaskId>,
}

/// What `integrated` has and the main branch has not, or the current commit of the project if
/// there is no main branch. Nothing if both have the same.
pub fn missing(project: &Path, main: Option<&str>, integrated: &str) -> Result<Option<Missing>> {
    let range = format!("{}..{integrated}", main.unwrap_or("HEAD"));
    // Both the finished work and its merge name the task.
    let format = "--format=%(trailers:key=Choreographer-Task,valueonly,separator=%x20)";
    let lines = git(
        project,
        // Without an end of its own, an empty last line would be lost.
        &[
            "rev-list",
            "--no-commit-header",
            &format!("{format}."),
            &range,
        ],
    )?;
    let lines = lines.ok_or_else(|| Error(format!("git could not list the commits {range}")))?;
    let mut tasks = Vec::new();
    for word in lines.split(|c: char| c.is_whitespace() || c == '.') {
        if let Ok(task) = word.parse().map(TaskId)
            && !tasks.contains(&task)
        {
            tasks.push(task);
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
