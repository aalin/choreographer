//! Builds generated files again if finished work and merged work conflict in them, so that no agent
//! has to. `[generated]` in `choreographer.toml` says which files these are. If other files have
//! conflicts too, a worker only resolves those, and the build follows when it hands in.

use crate::config::Generated;
use crate::runs::Job;
use crate::server::Server;
use crate::store::Compared;
use crate::worktree;
use crate::{Error, Result};
use choreographer_client::start;
use choreographer_core::activity::What;
use choreographer_core::assignment::{Fit, Misfit};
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
    /// What the worker is told, because it has to find out why that failed.
    Failed(String),
    Stopped,
}

impl Server {
    /// Applies finished work again for its worker, and returns the commit it starts from now. Only
    /// files that no command builds keep their conflicts. The others are those of the merged work,
    /// or have the placeholder if the worker has to find out why they could not be built.
    pub(crate) fn apply_again(&self, job: &Job, commit: &str) -> Result<String> {
        let (work, config) = (&job.assignment, &job.context.config);
        let (slot, id) = (job.slot(), work.shown.id);
        let (workspace, limit) = (&config.workspace, &job.max_build_output);
        let merges = work.merges.as_deref();
        let (base, conflicts) = slot.replay(id, commit, merges, workspace, limit)?;
        let known = work.compared.as_ref();
        let stale = known.map_or(&[][..], |known| &known.stale);
        let (stale, _) = split(config.generated.as_ref(), stale, conflicts);
        if stale.is_empty() {
            return Ok(base);
        }
        let tree = match known.is_some_and(|known| known.build_failed) {
            true => self.with_placeholders(job, &base, &stale)?,
            false => base.clone(),
        };
        slot.take(&tree, &stale)?;
        self.state().store.set_stale(id, &base, &stale)?;
        Ok(base)
    }

    /// Combines finished with integrated work, and builds the generated files again: those with
    /// conflicts, and those that are `stale` for another reason. Returns nothing if other files have
    /// conflicts too. It only uses the worktree of the job and moves no branch, so it can be stopped
    /// at any time. Afterwards the worktree has no changes, but shows neither of the two.
    pub(crate) fn build_generated(
        &self,
        job: &Job,
        integrated: &str,
        commit: &str,
        stale: &[String],
    ) -> Result<Option<Rebuilt>> {
        let generated = job.context.config.generated.as_ref();
        let applied = worktree::apply(&job.slot, integrated, commit)?;
        let (files, others) = split(generated, stale, applied.conflicts);
        if !others.is_empty() {
            return Ok(None);
        }
        // The settings can have changed since the files were found to be outdated.
        let Some(generated) = generated.filter(|made| made.has_all(&files)) else {
            return Ok(Some(Rebuilt::Failed(
                "They are outdated, but [generated] in choreographer.toml does not name all of them \
                 any more. Find out how they are built, and build them yourself."
                    .into(),
            )));
        };
        let built = match self.with_placeholders(job, &applied.tree, &files) {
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
                "The generated files could not be built again, so the worker has to find out why"
                    .to_owned(),
                Rebuilt::Failed(format!(
                    "Choreographer tried to build the generated files again with `{command}`. That \
                     did not work: {error}\n\nFind out why. You may run this command and your own \
                     tests now. Never write generated files by hand. If you have built all of them \
                     when you hand in, they stay as they are. Otherwise Choreographer runs the \
                     command again."
                )),
            ),
        };
        self.note(&job.context, What::Note { text });
        Ok(Some(rebuilt))
    }

    /// The files of a commit or tree, with a placeholder in these. Returns a tree of git.
    fn with_placeholders(&self, job: &Job, tree: &str, files: &[String]) -> Result<String> {
        let index = self.run_directory(job.context.run)?.join("generated.index");
        let result = with_placeholders(&job.slot, &index, tree, files);
        let _ = fs::remove_file(&index);
        result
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
        let left = unbuilt(slot, &after, &generated.normal_paths())?;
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

/// Separates the files with conflicts. First all that have to be built again, with those that are
/// known to be `stale`, and then those that a worker has to resolve.
fn split(
    generated: Option<&Generated>,
    stale: &[String],
    conflicts: Vec<String>,
) -> (Vec<String>, Vec<String>) {
    let is_built =
        |file: &String| stale.contains(file) || generated.is_some_and(|made| made.has(file));
    let (built, others) = conflicts.into_iter().partition(is_built);
    let mut files: Vec<String> = built;
    files.extend_from_slice(stale);
    files.sort();
    files.dedup();
    (files, others)
}

/// Whether a worker has to resolve any of these conflicts.
pub(crate) fn needs_worker(
    generated: Option<&Generated>,
    stale: &[String],
    conflicts: &[String],
) -> bool {
    !split(generated, stale, conflicts.to_vec()).1.is_empty()
}

/// Records conflicts that go to the worker. With `failed`, they are only in generated files, and this
/// is why these could not be built again.
pub(crate) fn record_conflicts(
    compared: &mut Compared,
    generated: Option<&Generated>,
    conflicts: Vec<String>,
    failed: Option<String>,
) -> Misfit {
    let (stale, others) = split(generated, &compared.stale, conflicts);
    compared.build_failed = failed.is_some();
    let files = match failed {
        Some(_) => stale.clone(),
        None => others,
    };
    compared.note = failed.or_else(|| {
        (!stale.is_empty()).then(|| {
            format!(
                "These generated files are outdated, and have no conflict markers:\n\n{}\n\nLeave \
                 them as they are. Choreographer builds them again when you hand in.",
                crate::approach::listed_files(&stale)
            )
        })
    });
    compared.stale = stale;
    let misfit = Misfit::Conflicts(files);
    compared.fit = Fit::Misfit(misfit.clone());
    misfit
}

/// Records that a check failed after these generated files were built again. The worker gets its own
/// version of the work, in which they are outdated.
pub(crate) fn record_outdated(compared: &mut Compared, files: &[String], command: &str) {
    compared.stale.extend_from_slice(files);
    compared.stale.sort();
    compared.stale.dedup();
    compared.note = Some(format!(
        "These generated files are outdated in your worktree:\n\n{}\n\nChoreographer builds them \
         again when you hand in. If a test of yours needs them, build them with `{command}`.",
        crate::approach::listed_files(&compared.stale)
    ));
}

/// Whether a worker has built these files, because none of them has the placeholder any more.
pub(crate) fn are_built(directory: &Path, commit: &str, files: &[String]) -> Result<bool> {
    Ok(unbuilt(directory, commit, files)?.is_empty())
}

/// The files of a worktree with all changes, as a tree of git.
fn snapshot(directory: &Path) -> Result<String> {
    worktree::run(directory, &["add", "--all"])?;
    worktree::run(directory, &["write-tree"])
}

/// The files of `tree`, with a placeholder in those of `files`. Only git writes them, so
/// a link among the files leads nowhere. It uses an index of its own, because the worktree would
/// otherwise look changed, and builds would start from the beginning.
fn with_placeholders(
    directory: &Path,
    index: &Path,
    tree: &str,
    files: &[String],
) -> Result<String> {
    let blob = git(
        directory,
        index,
        &["hash-object", "-w", "--stdin"],
        PLACEHOLDER,
    )?;
    git(directory, index, &["read-tree", tree], "")?;
    for file in files {
        let args = ["--literal-pathspecs", "ls-tree", tree, "--", file];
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

/// The files at these paths that still have the placeholder, or got it from another one.
fn unbuilt(directory: &Path, tree: &str, paths: &[String]) -> Result<Vec<String>> {
    let mut search = Command::new("git");
    search.arg("-C").arg(directory);
    search.args(["--literal-pathspecs", "grep", "--files-with-matches"]);
    search.args(["--null", "--fixed-strings", "-e", PLACEHOLDER.trim_end()]);
    search.args([tree, "--"]).args(paths).env("LC_ALL", "C");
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
