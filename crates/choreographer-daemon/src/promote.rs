//! Bringing the integrated work into the main branch. Only the user starts this.

use crate::config::ProjectConfig;
use crate::repository::{self, git};
use crate::worktree::{self, INTEGRATION};
use crate::{Error, Result};
use choreographer_client::start;
use std::path::Path;
use std::process::Command;

/// Moves the main branch forward to the integrated work, and returns what was done.
pub fn promote(path: &Path) -> Result<String> {
    let project = repository::resolve(path)?;
    let config = ProjectConfig::load(&project)?;
    let main = repository::main_branch(&project, config.main_branch.as_deref())?;
    let main = main.ok_or_else(|| {
        Error("the main branch is unknown. Set `main_branch` in choreographer.toml.".into())
    })?;
    let commit = |branch: &str| {
        let reference = format!("refs/heads/{branch}");
        git(&project, &["rev-parse", "--verify", "--quiet", &reference])?
            .ok_or_else(|| Error(format!("there is no branch {branch}")))
    };
    let (from, to) = (commit(&main)?, commit(INTEGRATION)?);
    if worktree::is_ancestor(&project, &to, &from)? {
        return Ok(format!("{main} already has all merged work."));
    }
    if !worktree::is_ancestor(&project, &from, &to)? {
        return Err(Error(format!(
            "{main} has commits that were not checked together with the merged work. Open the \
             project in the TUI, which brings them in, and try again."
        )));
    }
    if let Some(checkout) = worktree::checkout_of(&project, &main)? {
        let shown = checkout.display();
        let changes = git(
            &checkout,
            &["status", "--porcelain", "--untracked-files=no"],
        )?;
        if changes.is_none_or(|changes| !changes.is_empty()) {
            return Err(Error(format!(
                "{shown} has changes that are not committed. Commit or stash them first."
            )));
        }
        // Git itself refuses to overwrite files that it does not track.
        run(&checkout, &["merge", "--quiet", "--ff-only", &to])?;
    } else {
        let reference = format!("refs/heads/{main}");
        run(&project, &["update-ref", &reference, &to, &from])?;
    }
    let count = git(&project, &["rev-list", "--count", &format!("{from}..{to}")])?;
    let count = count.unwrap_or_default();
    let commits = if count == "1" { "commit" } else { "commits" };
    Ok(format!("{main} moved forward by {count} {commits}."))
}

fn run(directory: &Path, args: &[&str]) -> Result<()> {
    let output = start::output(Command::new("git").arg("-C").arg(directory).args(args))?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr);
        return Err(Error(reason.trim().to_owned()));
    }
    Ok(())
}
