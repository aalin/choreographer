//! Builds generated files again if finished work and merged work conflict only in them, so that no
//! agent has to. `[generated]` in `choreographer.toml` says which files these are.

use crate::config::Generated;
use crate::runs::Job;
use crate::server::Server;
use crate::worktree::{self, Applied};
use crate::{Error, Result};
use choreographer_client::start;
use choreographer_core::activity::What;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// Stands in each file with a conflict until the command has written it. So a file that was not
/// built again is noticed, also if git would have left the version of one side there.
const PLACEHOLDER: &str = "Choreographer: this generated file was not built again.\n";

/// What became of conflicts in generated files.
pub(crate) enum Rebuilt {
    /// Both changes together, with new generated files, as a tree of git.
    Tree(String),
    /// What the worker is told, because it has to resolve the conflicts.
    Failed(String),
    Stopped,
}

impl Server {
    /// Combines finished with integrated work, and builds the generated files again. Returns nothing
    /// if other files have conflicts too. It only uses the worktree of the job and moves no branch,
    /// so it can be stopped at any time. Afterwards the worktree has no changes, but shows neither
    /// of the two.
    pub(crate) fn build_generated(
        &self,
        job: &Job,
        integrated: &str,
        commit: &str,
    ) -> Result<Option<Rebuilt>> {
        let Some(generated) = &job.context.config.generated else {
            return Ok(None);
        };
        let applied = worktree::apply(&job.slot, integrated, commit)?;
        if !generated.has_all(&applied.conflicts) {
            return Ok(None);
        }
        let index = self.run_directory(job.context.run)?.join("generated.index");
        let start = with_placeholders(&job.slot, &index, &applied);
        let _ = fs::remove_file(&index);
        let built = match start {
            Ok(start) => {
                let parents = [integrated];
                let start = worktree::commit_tree(&job.slot, &start, &parents, "Combined work")?;
                job.slot().detach(&start)?;
                if let Err(error) = self.setup(job) {
                    job.slot().discard()?;
                    return match self.stopped(&job.context) {
                        Some(_) => Ok(Some(Rebuilt::Stopped)),
                        None => Err(error),
                    };
                }
                self.build(job, generated, &start)
            }
            Err(error) => Err(error),
        };
        job.slot().discard()?;
        if self.stopped(&job.context).is_some() {
            return Ok(Some(Rebuilt::Stopped));
        }
        let command = &generated.command;
        let (text, rebuilt) = match built {
            Ok(Some(tree)) => (
                format!("The generated files were built again with `{command}`"),
                Rebuilt::Tree(tree),
            ),
            Ok(None) => return Ok(Some(Rebuilt::Stopped)),
            Err(error) => (
                "The generated files could not be built again, so the worker resolves the conflicts"
                    .to_owned(),
                Rebuilt::Failed(format!(
                    "Only generated files have conflicts, so Choreographer tried to build them \
                     again with `{command}`. That did not work: {error}\n\nFind out why. Do not \
                     resolve the conflicts in generated files by hand, but build these files again."
                )),
            ),
        };
        self.note(&job.context, What::Note { text });
        Ok(Some(rebuilt))
    }

    /// Runs the command on the commit `start`, and returns the files with what it generated. An
    /// error says why its result cannot be used. Returns nothing if the run was stopped.
    fn build(&self, job: &Job, generated: &Generated, start: &str) -> Result<Option<String>> {
        let slot = &job.slot;
        // The setup commands can have changed files, which is not the fault of this one.
        let before = snapshot(slot)?;
        let Some(built) = self.run_command(job, &generated.command, "generated.log")? else {
            return Ok(None);
        };
        if !built.passed {
            return Err(Error(format!("the command failed.\n\n{}", built.output)));
        }
        let after = snapshot(slot)?;
        let mut others = worktree::changed_files(slot, &before, &after)?;
        others.retain(|file| !generated.has(file));
        if !others.is_empty() {
            let others = crate::approach::listed_files(&others);
            return Err(Error(format!(
                "the command also changed files that are not listed as generated:\n\n{others}"
            )));
        }
        let left = unbuilt(slot, &after, generated)?;
        if !left.is_empty() {
            let left = crate::approach::listed_files(&left);
            return Err(Error(format!(
                "the command did not write these files:\n\n{left}"
            )));
        }
        // Take only the generated files from the result.
        worktree::run(slot, &["read-tree", "--reset", "-u", start])?;
        let changed = worktree::changed_files(slot, start, &after)?;
        let mut paths = generated.normal_paths();
        paths.retain(|path| changed.iter().any(|file| Path::new(file).starts_with(path)));
        let source = format!("--source={after}");
        let mut args = vec!["--literal-pathspecs", "restore", "--quiet", &source];
        args.extend(["--staged", "--worktree", "--"]);
        args.extend(paths.iter().map(String::as_str));
        worktree::run(slot, &args)?;
        worktree::run(slot, &["write-tree"]).map(Some)
    }
}

/// What a worker is told if a check failed after its generated files were built again. It gets its
/// own version of the work, so git finds the conflicts once more.
pub(crate) fn conflicts_again(files: &[String], command: &str) -> String {
    format!(
        "Git finds conflicts in these generated files, so they can have conflict markers now:\n\n\
         {}\n\nDo not resolve them by hand. Build them again with `{command}` before you hand in.",
        crate::approach::listed_files(files)
    )
}

/// The files of a worktree with all changes, as a tree of git.
fn snapshot(directory: &Path) -> Result<String> {
    worktree::run(directory, &["add", "--all"])?;
    worktree::run(directory, &["write-tree"])
}

/// What git combined, with a placeholder in all files that have conflicts. Only git writes them, so
/// a link among the files leads nowhere. It uses an index of its own, because the worktree would
/// otherwise look changed, and builds would start from the beginning.
fn with_placeholders(directory: &Path, index: &Path, applied: &Applied) -> Result<String> {
    let blob = git(
        directory,
        index,
        &["hash-object", "-w", "--stdin"],
        PLACEHOLDER,
    )?;
    git(directory, index, &["read-tree", &applied.tree], "")?;
    for file in &applied.conflicts {
        let args = ["--literal-pathspecs", "ls-tree", &applied.tree, "--", file];
        let entry = worktree::run(directory, &args)?;
        let mode = match entry.starts_with("100755 ") {
            true => "100755",
            false => "100644",
        };
        let entry = format!("{mode},{blob},{file}");
        let args = ["update-index", "--add", "--cacheinfo", &entry];
        git(directory, index, &args, "")?;
    }
    git(directory, index, &["write-tree"], "")
}

/// The generated files that still have the placeholder, or got it from another one.
fn unbuilt(directory: &Path, tree: &str, generated: &Generated) -> Result<Vec<String>> {
    let mut search = Command::new("git");
    search.arg("-C").arg(directory);
    search.args(["--literal-pathspecs", "grep", "--files-with-matches"]);
    search.args(["--null", "--fixed-strings", "-e", PLACEHOLDER.trim_end()]);
    search
        .args([tree, "--"])
        .args(generated.normal_paths())
        .env("LC_ALL", "C");
    let output = start::output(&mut search)?;
    match output.status.code() {
        Some(1) => Ok(Vec::new()),
        Some(0) => {
            let text = String::from_utf8_lossy(&output.stdout);
            let files = text.split('\0').filter(|file| !file.is_empty());
            // Git puts the name of the tree in front.
            let files = files.map(|file| file.split_once(':').map_or(file, |(_, file)| file));
            Ok(files.map(str::to_owned).collect())
        }
        _ => Err(failed(&output)),
    }
}

/// Runs git with another index, and returns what it says.
fn git(directory: &Path, index: &Path, args: &[&str], input: &str) -> Result<String> {
    let mut command = Command::new("git");
    command.arg("-C").arg(directory).args(args);
    command
        .env("GIT_INDEX_FILE", index)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = start::spawn(&mut command)?;
    let mut stdin = child.stdin.take().expect("stdin is piped");
    // Git can end without reading it, and then says why.
    let _ = stdin.write_all(input.as_bytes());
    drop(stdin);
    let output = child.wait_with_output()?;
    if !output.status.success() {
        return Err(failed(&output));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(text.trim_end().to_owned())
}

fn failed(output: &std::process::Output) -> Error {
    let reason = String::from_utf8_lossy(&output.stderr);
    Error(format!("git failed: {}", reason.trim()))
}

#[cfg(test)]
mod tests;
