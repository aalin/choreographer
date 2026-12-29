//! Finding the git repository that a project lives in.

use crate::{Error, Result};
use choreographer_client::start;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Returns the canonical root of the repository that contains `path`.
pub fn resolve(path: &Path) -> Result<PathBuf> {
    let shown = path.display();
    if !path.is_dir() {
        return Err(Error(format!("{shown} is not a directory")));
    }
    // Every command of a client comes here, so the usual case starts git only once.
    let found = git(path, &["rev-parse", "--show-toplevel", "HEAD"])?;
    if let Some((root, _commit)) = found.as_deref().and_then(|text| text.rsplit_once('\n')) {
        return Ok(Path::new(root).canonicalize()?);
    }
    let root = git(path, &["rev-parse", "--show-toplevel"])?.ok_or_else(|| {
        Error(format!(
            "{shown} is not in a git repository. Run `git init` and make a first commit."
        ))
    })?;
    if git(path, &["rev-parse", "--verify", "--quiet", "HEAD"])?.is_none() {
        return Err(Error(format!(
            "{root} has no commits yet. Workers need a commit to start from."
        )));
    }
    Ok(Path::new(&root).canonicalize()?)
}

/// The branch that the user releases from: the configured one, the remote's default, or a local
/// branch with a usual name.
pub fn main_branch(project: &Path, configured: Option<&str>) -> Result<Option<String>> {
    if let Some(branch) = configured {
        return Ok(Some(branch.to_owned()));
    }
    let head = [
        "symbolic-ref",
        "--quiet",
        "--short",
        "refs/remotes/origin/HEAD",
    ];
    let remote = git(project, &head)?;
    let remote = remote
        .as_deref()
        .and_then(|name| name.strip_prefix("origin/"));
    for branch in remote.into_iter().chain(["main", "master"]) {
        let reference = format!("refs/heads/{branch}");
        if git(project, &["rev-parse", "--verify", "--quiet", &reference])?.is_some() {
            return Ok(Some(branch.to_owned()));
        }
    }
    Ok(None)
}

/// Runs git and returns its output, or `None` if it reports a failure.
pub(crate) fn git(directory: &Path, args: &[&str]) -> Result<Option<String>> {
    let output = start::output(Command::new("git").arg("-C").arg(directory).args(args))
        .map_err(|error| Error(format!("could not run git: {error}")))?;
    let text = String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_owned();
    Ok(output.status.success().then_some(text))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn run_git(directory: &Path, args: &[&str]) {
        let identity = [
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
        ];
        let mut git = Command::new("git");
        git.arg("-C").arg(directory).args(identity).args(args);
        let status = start::spawn(&mut git).unwrap().wait();
        assert!(status.unwrap().success(), "git {args:?} failed");
    }

    /// Creates a repository with one empty commit.
    pub(crate) fn repository(directory: &Path) {
        run_git(directory, &["init", "--quiet"]);
        run_git(
            directory,
            &["commit", "--quiet", "--allow-empty", "--message", "start"],
        );
    }

    #[test]
    fn a_subdirectory_and_a_link_resolve_to_the_same_root() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        let nested = project.join("a/b");
        std::fs::create_dir_all(&nested).unwrap();
        repository(&project);
        let link = temp.path().join("link");
        std::os::unix::fs::symlink(&project, &link).unwrap();

        let root = project.canonicalize().unwrap();
        assert_eq!(resolve(&nested).unwrap(), root);
        assert_eq!(resolve(&link).unwrap(), root);
    }

    #[test]
    fn unusable_directories_give_clear_errors() {
        let temp = tempfile::tempdir().unwrap();
        let message = |path: &Path| resolve(path).unwrap_err().to_string();

        assert!(message(&temp.path().join("missing")).contains("is not a directory"));
        assert!(message(temp.path()).contains("not in a git repository"));
        run_git(temp.path(), &["init", "--quiet"]);
        assert!(message(temp.path()).contains("has no commits yet"));
    }
}
