//! Worktree slots: a fixed set of directories in which workers take turns.
//!
//! See `docs/decisions/0004-worktrees-and-build-output.md` for the reasons.

use crate::config::Workspace;
use crate::repository::git;
use crate::{Error, Result};
use choreographer_client::start;
use choreographer_core::assignment::AssignmentId;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};

pub const INTEGRATION: &str = "choreographer/integration";

/// Hooks and signing are made for people: they can ask questions or refuse unfinished work.
const UNATTENDED: [&str; 4] = [
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "commit.gpgSign=false",
];

/// What happened when approved work was merged in a slot.
pub enum Merge {
    /// The integration branch would be at this commit.
    Commit(String),
    /// These files have conflicts.
    Conflict(Vec<String>),
}

/// What both the integrated and other finished work result in.
#[derive(Debug, PartialEq, Eq)]
pub enum Combined {
    /// The files, as a tree of git.
    Tree(String),
    /// Both change the same places of these files.
    Conflict(Vec<String>),
}

pub fn work_branch(id: AssignmentId) -> String {
    format!("choreographer/work/{}", id.0)
}

pub struct Slot<'a> {
    /// The user's own checkout. Only files that git does not track are read from it.
    pub project: &'a Path,
    pub directory: PathBuf,
}

/// How large the directories under `clone` can get in a slot, and what was found out about it.
pub struct OutputLimit {
    max_bytes: u64,
    /// Set if a slot was above the limit and the user's own directories are too.
    own: OnceLock<OwnOutput>,
}

/// The directories in the user's checkout that new slots get a copy of.
struct OwnOutput {
    directories: Vec<String>,
    bytes: u64,
}

impl OutputLimit {
    pub fn new(max_bytes: u64) -> Self {
        Self {
            max_bytes,
            own: OnceLock::new(),
        }
    }

    /// Tells the user why the limit has little effect, if that was found out.
    pub fn problem(&self) -> Option<String> {
        const GB: f64 = 1e9;
        let own = self.own.get()?;
        Some(format!(
            "Your own build output in {} has {:.1} GB, more than the limit of {} GB. Worktrees start \
             with a copy of it, so the limit has little effect. Clean it up or raise \
             max_build_output_gb.",
            own.directories.join(", "),
            // Rounded up, so that it never looks equal to the limit.
            (own.bytes as f64 / GB * 10.0).ceil() / 10.0,
            self.max_bytes as f64 / GB,
        ))
    }
}

/// Whether a slot gets a new copy of the user's build output. If the copy is above the limit too,
/// this only helps once the slot is larger by more than the limit. Otherwise it would lose its
/// build before almost every task.
fn is_worth_replacing(slot: u64, copy: u64, max: u64) -> bool {
    slot > max && (copy <= max || slot.saturating_sub(copy) > max)
}

/// The newest integrated commit. Creates the integration branch from the current commit if it does
/// not exist.
pub fn integration(project: &Path) -> Result<String> {
    if let Some(commit) = tip(project, INTEGRATION)? {
        return Ok(commit);
    }
    let created = run(project, &["branch", "--no-track", INTEGRATION, "HEAD"]);
    // Another worker may have created it at the same moment.
    match tip(project, INTEGRATION)? {
        Some(commit) => Ok(commit),
        None => Err(created
            .err()
            .unwrap_or_else(|| Error(format!("could not create the branch {INTEGRATION}")))),
    }
}

/// The worktree in which a branch is checked out.
pub fn checkout_of(project: &Path, branch: &str) -> Result<Option<PathBuf>> {
    let list = run_alone(project, &["worktree", "list", "--porcelain"])?;
    let mut directory = None;
    for line in list.lines() {
        if let Some(path) = line.strip_prefix("worktree ") {
            directory = Some(PathBuf::from(path));
        } else if line == format!("branch refs/heads/{branch}") {
            return Ok(directory);
        }
    }
    Ok(None)
}

/// The newest commit of a branch, if it exists.
pub fn tip(project: &Path, branch: &str) -> Result<Option<String>> {
    let reference = format!("refs/heads/{branch}");
    git(project, &["rev-parse", "--verify", "--quiet", &reference])
}

pub fn is_ancestor(directory: &Path, older: &str, newer: &str) -> Result<bool> {
    let args = ["merge-base", "--is-ancestor", older, newer];
    Ok(git(directory, &args)?.is_some())
}

/// Moves the integration branch, unless it changed since it was at `from`.
pub fn move_integration(project: &Path, from: &str, to: &str) -> Result<()> {
    let reference = format!("refs/heads/{INTEGRATION}");
    if checkout_of(project, INTEGRATION)?.is_some() {
        // Its files would silently stay behind.
        return Err(Error(format!(
            "{INTEGRATION} is checked out in a worktree of yours. Switch to another branch there."
        )));
    }
    run(project, &["update-ref", &reference, to, from])?;
    Ok(())
}

/// The files of a commit, as a tree of git. Commits with the same files have the same tree.
pub fn tree(project: &Path, commit: &str) -> Result<String> {
    run(project, &["rev-parse", &format!("{commit}^{{tree}}")])
}

/// Finds out what a merge of finished work would result in. It needs no worktree and changes no
/// branch, so it is quick and possible at any time.
pub fn combine(directory: &Path, integrated: &str, commit: &str) -> Result<Combined> {
    let applied = apply(directory, integrated, commit)?;
    Ok(match applied.conflicts.is_empty() {
        true => Combined::Tree(applied.tree),
        false => Combined::Conflict(applied.conflicts),
    })
}

/// What git makes of a commit and the integrated work by itself.
pub struct Applied {
    /// The files. Those with conflicts have conflict markers, if that is possible.
    pub tree: String,
    pub conflicts: Vec<String>,
}

/// Merges a commit into the integrated work like [`combine`], and keeps the files if there are
/// conflicts.
pub fn apply(directory: &Path, integrated: &str, commit: &str) -> Result<Applied> {
    let args = ["merge-tree", "--write-tree", "-z", "--name-only"];
    let mut git = Command::new("git");
    git.arg("-C").arg(directory).args(args);
    let output = start::output(git.args(["--no-messages", integrated, commit]))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let mut parts = text.split('\0').filter(|part| !part.is_empty());
    let (tree, conflicts) = match (output.status.code(), parts.next()) {
        (Some(0), Some(tree)) => (tree.to_owned(), Vec::new()),
        (Some(1), Some(tree)) => (tree.to_owned(), parts.map(str::to_owned).collect()),
        _ => (String::new(), Vec::new()),
    };
    if tree.is_empty() || output.status.code() == Some(1) && conflicts.is_empty() {
        let reason = String::from_utf8_lossy(&output.stderr);
        return Err(Error(format!("git merge-tree failed: {}", reason.trim())));
    }
    Ok(Applied { tree, conflicts })
}

/// Keeps a commit when no branch has it any more, also when git cleans up. The name of the
/// reference follows from the commit, so it is safe to repeat.
pub fn keep(project: &Path, commit: &str) -> Result<()> {
    let reference = format!("refs/choreographer/kept/{commit}");
    run(project, &["update-ref", &reference, commit])?;
    Ok(())
}

fn reviewed(id: AssignmentId) -> String {
    format!("refs/choreographer/reviewed/{}", id.0)
}

/// Keeps the version of unfinished work that the user last decided about, instead of the one
/// before. [`forget_reviewed`] ends that.
pub fn keep_reviewed(project: &Path, id: AssignmentId, commit: &str) -> Result<()> {
    run(project, &["update-ref", &reviewed(id), commit])?;
    Ok(())
}

/// Does nothing if there is none.
pub fn forget_reviewed(project: &Path, id: AssignmentId) -> Result<()> {
    run(project, &["update-ref", "-d", &reviewed(id)])?;
    Ok(())
}

/// The commit before this one, if there is exactly one.
pub fn only_parent(project: &Path, commit: &str) -> Result<Option<String>> {
    let line = run(project, &["rev-list", "--parents", "-1", commit])?;
    let mut parents = line.split(' ').skip(1);
    let parent = parents.next().map(str::to_owned);
    Ok(parent.filter(|_| parents.next().is_none()))
}

/// Everything that differs between two commits or trees, or only in these files. No setting of the
/// user can hide a part of it.
pub fn full_diff(project: &Path, from: &str, to: &str, files: &[String]) -> Result<String> {
    let args = ["--literal-pathspecs", "diff-tree", "-r", "-p"];
    let complete = [
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--no-renames",
        "--ignore-submodules=none",
    ];
    let mut args = [&args[..], &complete[..], &[from, to, "--"]].concat();
    args.extend(files.iter().map(String::as_str));
    run(project, &args)
}

/// The files between two commits or trees whose changes git cannot show as text.
pub fn binary_files(project: &Path, from: &str, to: &str) -> Result<Vec<String>> {
    let args = [
        "diff-tree",
        "-r",
        "--numstat",
        "-z",
        "--no-renames",
        from,
        to,
    ];
    let lines = run(project, &args)?;
    let lines = lines.split('\0');
    let files = lines.filter_map(|line| line.strip_prefix("-\t-\t"));
    Ok(files.map(str::to_owned).collect())
}

/// Makes a commit that is on no branch yet.
pub fn commit_tree(
    directory: &Path,
    tree: &str,
    parents: &[&str],
    message: &str,
) -> Result<String> {
    let mut args = vec!["commit-tree", tree, "-m", message];
    args.extend(parents.iter().flat_map(|parent| ["-p", *parent]));
    run(directory, &args)
}

/// Moves the branch of an assignment, which must not be checked out.
pub fn move_work_branch(project: &Path, id: AssignmentId, commit: &str) -> Result<()> {
    let reference = format!("refs/heads/{}", work_branch(id));
    run(project, &["update-ref", &reference, commit])?;
    Ok(())
}

/// Completes what a crash cut off after finished work got a new base: its branch follows.
/// Otherwise the worker would go on without what was merged, and undo it.
pub fn repair_work_branch(
    project: &Path,
    id: AssignmentId,
    base: &str,
    commit: &str,
) -> Result<()> {
    if !is_ancestor(project, base, &format!("refs/heads/{}", work_branch(id)))? {
        move_work_branch(project, id, commit)?;
    }
    Ok(())
}

/// Whether the files in a worktree differ from a commit, apart from those that git ignores.
pub fn has_changes(directory: &Path, base: &str) -> Result<bool> {
    let args = ["--no-optional-locks", "status", "--porcelain"];
    let is_same = tree(directory, "HEAD")? == tree(directory, base)?;
    Ok(!is_same || !run(directory, &args)?.is_empty())
}

pub fn delete_work_branch(project: &Path, id: AssignmentId) -> Result<()> {
    run_alone(project, &["branch", "--quiet", "-D", &work_branch(id)])?;
    Ok(())
}

pub fn changed_files(project: &Path, base: &str, commit: &str) -> Result<Vec<String>> {
    // A renamed file counts with both names.
    let args = ["diff", "--name-only", "--no-renames", "-z", base, commit];
    let files = run(project, &args)?;
    let files = files.split('\0').filter(|file| !file.is_empty());
    Ok(files.map(str::to_owned).collect())
}

pub fn diff(project: &Path, base: &str, commit: &str) -> Result<String> {
    run(
        project,
        &diff_args(base, commit, is_merge(project, commit)?),
    )
}

fn is_merge(project: &Path, commit: &str) -> Result<bool> {
    let parents = run(project, &["rev-list", "--parents", "-1", commit])?;
    Ok(parents.split(' ').count() > 2)
}

/// A file in the output of [`diff`], with its contents as git names them. The one before does not
/// always exist.
pub(crate) struct Blobs {
    pub path: String,
    pub old: String,
    pub new: String,
}

/// The normal files that [`diff`] shows, without links and submodules.
pub(crate) fn changed_blobs(project: &Path, base: &str, commit: &str) -> Result<Vec<Blobs>> {
    let mut args = diff_args(base, commit, is_merge(project, commit)?);
    args.extend(["--raw", "-z", "--no-abbrev"]);
    let text = run(project, &args)?;
    let mut parts = text.split('\0');
    let mut files = Vec::new();
    while let Some(part) = parts.next() {
        // Such as `:100644 100644 <old> <new> M`, and then the path, or both of a renamed file.
        let Some((_, about)) = part.split_once(':') else {
            continue;
        };
        let about: Vec<_> = about.split(' ').collect();
        let [old_mode, new_mode, old, new, status] = about[..] else {
            continue;
        };
        let mut path = parts.next();
        if status.starts_with(['R', 'C']) {
            path = parts.next();
        }
        let is_file = |mode: &str| mode.starts_with("100") || mode == "000000";
        if let Some(path) = path.filter(|_| is_file(old_mode) && is_file(new_mode)) {
            files.push(Blobs {
                path: path.to_owned(),
                old: old.to_owned(),
                new: new.to_owned(),
            });
        }
    }
    Ok(files)
}

/// How git shows the changes of work, whether it is finished or not.
pub(crate) fn diff_args<'a>(base: &'a str, commit: &'a str, is_merge: bool) -> Vec<&'a str> {
    let mut args = match is_merge {
        // Of a merge, only show what differs from git's own result. The rest is not new.
        true => vec!["show", "--remerge-diff", "--format=", commit],
        false => vec!["diff", base, commit],
    };
    // The user's settings could add colours or start another program.
    args.extend(["--no-color", "--no-ext-diff"]);
    args
}

impl Slot<'_> {
    /// Puts the slot on a new branch for the assignment, and returns the commit it starts from.
    pub fn start(
        &self,
        id: AssignmentId,
        workspace: &Workspace,
        limit: &OutputLimit,
    ) -> Result<String> {
        integration(self.project)?;
        self.start_at(id, INTEGRATION, workspace, limit)?;
        self.head()
    }

    /// Puts the slot on a new branch for the assignment that starts from `base`. If the branch
    /// exists, what it has is dropped.
    pub fn start_at(
        &self,
        id: AssignmentId,
        base: &str,
        workspace: &Workspace,
        limit: &OutputLimit,
    ) -> Result<()> {
        self.prepare(workspace, limit)?;
        let branch = work_branch(id);
        let args = ["checkout", "--quiet", "--no-track", "-B", &branch, base];
        run_alone(&self.directory, &args)?;
        self.copy_files(workspace)
    }

    /// Removes everything that was done for this assignment since `base`, also commits. It does
    /// nothing if the slot is not on the branch of the assignment, because the files could then
    /// belong to other work.
    pub fn undo(&self, id: AssignmentId, base: Option<&str>) -> Result<()> {
        if !self.directory.join(".git").exists() {
            return Ok(());
        }
        let branch = git(&self.directory, &["symbolic-ref", "--quiet", "HEAD"])?;
        if branch != Some(format!("refs/heads/{}", work_branch(id))) {
            return Ok(());
        }
        if let Some(base) = base {
            run(&self.directory, &["reset", "--quiet", "--hard", base])?;
        }
        self.discard()
    }

    /// Applies finished work again on top of the integration branch. Returns the commit it starts
    /// from now, and the files with conflicts. These stay in the files for the worker.
    pub fn replay(
        &self,
        id: AssignmentId,
        commit: &str,
        merges: Option<&str>,
        workspace: &Workspace,
        limit: &OutputLimit,
    ) -> Result<(String, Vec<String>)> {
        let base = self.start(id, workspace, limit)?;
        let mut args = UNATTENDED.to_vec();
        if merges == Some(commit) {
            args.extend(["merge", "--quiet", "--no-ff", "--no-commit", commit]);
        } else {
            args.extend(["cherry-pick", "--no-commit", "--allow-empty"]);
            if merges.is_some() {
                // What the merge changed in the integrated work.
                args.extend(["--mainline", "1"]);
            }
            args.push(commit);
        }
        let applied = run(&self.directory, &args);
        let conflicts = self.conflicts()?;
        if let Err(error) = applied
            && conflicts.is_empty()
        {
            return Err(error);
        }
        // Git refuses to commit or reset while it knows about conflicts. The files keep them.
        run(&self.directory, &["reset", "--quiet"])?;
        Ok((base, conflicts))
    }

    /// Takes these files from `tree`, which has at least the files of the last commit. Those that
    /// it does not have are removed.
    pub fn take(&self, tree: &str, files: &[String]) -> Result<()> {
        let source = format!("--source={tree}");
        for file in files {
            let run = |args: &[&str]| {
                let args = [&["--literal-pathspecs"], args, &["--", file]].concat();
                run(&self.directory, &args)
            };
            match run(&["ls-tree", "--name-only", tree])?.is_empty() {
                true => run(&["clean", "--quiet", "-ffdx"])?,
                false => run(&["restore", "--quiet", &source, "--worktree"])?,
            };
        }
        Ok(())
    }

    /// Merges a commit into the integrated work, without moving the integration branch.
    pub fn merge(&self, commit: &str, message: &str) -> Result<Merge> {
        let mut args = UNATTENDED.to_vec();
        args.extend(["merge", "--quiet", "--message", message, commit]);
        if let Err(error) = run(&self.directory, &args) {
            let conflicts = self.conflicts()?;
            self.discard()?;
            if conflicts.is_empty() {
                return Err(error);
            }
            return Ok(Merge::Conflict(conflicts));
        }
        Ok(Merge::Commit(self.head()?))
    }

    /// Removes everything that is not in a commit, except files that git ignores.
    pub fn discard(&self) -> Result<()> {
        run(&self.directory, &["reset", "--quiet", "--hard"])?;
        run(&self.directory, &["clean", "--quiet", "-ffd"])?;
        Ok(())
    }

    pub fn contains(&self, commit: &str) -> Result<bool> {
        is_ancestor(&self.directory, commit, "HEAD")
    }

    fn conflicts(&self) -> Result<Vec<String>> {
        let args = ["diff", "--name-only", "--diff-filter=U"];
        let files = run(&self.directory, &args)?;
        Ok(files.lines().map(str::to_owned).collect())
    }

    fn head(&self) -> Result<String> {
        run(&self.directory, &["rev-parse", "HEAD"])
    }

    /// Puts the slot back on the branch of an assignment that was started earlier.
    pub fn resume(
        &self,
        id: AssignmentId,
        workspace: &Workspace,
        limit: &OutputLimit,
    ) -> Result<()> {
        self.prepare(workspace, limit)?;
        run_alone(&self.directory, &["checkout", "--quiet", &work_branch(id)])?;
        self.copy_files(workspace)
    }

    /// Shows the integrated work without a branch, and returns its commit.
    pub fn show_integration(&self, workspace: &Workspace, limit: &OutputLimit) -> Result<String> {
        integration(self.project)?;
        self.prepare(workspace, limit)?;
        self.detach(INTEGRATION)?;
        self.copy_files(workspace)?;
        self.head()
    }

    /// Shows finished work, for an agent that only reads.
    pub fn show(&self, commit: &str, workspace: &Workspace, limit: &OutputLimit) -> Result<()> {
        self.prepare(workspace, limit)?;
        self.detach(commit)
    }

    /// Shows a commit without a branch. The slot must have no other changes.
    pub fn detach(&self, commit: &str) -> Result<()> {
        run(
            &self.directory,
            &["checkout", "--quiet", "--detach", commit],
        )?;
        Ok(())
    }

    /// Commits everything in the slot and lets go of its branch, so that another assignment
    /// can use the slot and another slot can use the branch.
    pub fn release(&self) -> Result<()> {
        if !self.directory.join(".git").exists() {
            return Ok(());
        }
        // Without a branch there is nothing to keep: the slot was already released.
        if git(&self.directory, &["symbolic-ref", "--quiet", "HEAD"])?.is_some() {
            self.commit("Work in progress")?;
            run(&self.directory, &["checkout", "--quiet", "--detach"])?;
        }
        Ok(())
    }

    /// Turns all work since `base` into one commit, and returns it if there was any. If the work
    /// `merges` another commit, the result is always a merge commit.
    pub fn finish(
        &self,
        base: &str,
        merges: Option<&str>,
        message: &str,
    ) -> Result<Option<String>> {
        run(&self.directory, &["reset", "--quiet", "--soft", base])?;
        self.commit(message)?;
        if let Some(merges) = merges {
            let parents = [base, merges];
            let commit = commit_tree(&self.directory, "HEAD^{tree}", &parents, message)?;
            run(&self.directory, &["reset", "--quiet", "--soft", &commit])?;
        }
        let commit = self.head()?;
        Ok((commit != base).then_some(commit))
    }

    fn commit(&self, message: &str) -> Result<()> {
        run(&self.directory, &["add", "--all"])?;
        if git(&self.directory, &["diff", "--cached", "--quiet"])?.is_some() {
            return Ok(());
        }
        let mut args = UNATTENDED.to_vec();
        args.extend(["commit", "--quiet", "--message", message]);
        run(&self.directory, &args)?;
        Ok(())
    }

    fn prepare(&self, workspace: &Workspace, limit: &OutputLimit) -> Result<()> {
        if !self.directory.join(".git").exists() {
            return self.create(workspace);
        }
        // Normally this was done before. It matters after a crash or a failed commit.
        self.release()?;
        self.discard()?;
        let cloned = || workspace.clone.iter().map(|name| self.directory.join(name));
        let used = cloned().map(|path| size(&path)).sum();
        // Large directories take a while to measure, so the user's own only if it matters.
        if used <= limit.max_bytes {
            return Ok(());
        }
        let directories = self.sources(workspace)?;
        let sizes = directories
            .iter()
            .map(|name| size(&self.project.join(name)));
        let bytes = sizes.sum();
        if bytes > limit.max_bytes {
            limit.own.get_or_init(|| OwnOutput { directories, bytes });
        }
        if is_worth_replacing(used, bytes, limit.max_bytes) {
            for path in cloned().filter(|path| path.exists()) {
                fs::remove_dir_all(path)?;
            }
            // Start again from a clone. It has to be made before the files are checked out.
            return self.create(workspace);
        }
        Ok(())
    }

    fn create(&self, workspace: &Workspace) -> Result<()> {
        if self.directory.join(".git").exists() {
            // It was released before, so all work is in commits.
            fs::remove_dir_all(&self.directory)?;
        } else if self.directory.exists() {
            // Git does not know this directory any more, and it may hold unsaved work.
            let mut aside = self.directory.clone().into_os_string();
            aside.push(format!(".damaged-{}", uuid::Uuid::new_v4()));
            fs::rename(&self.directory, aside)?;
        }
        run_alone(self.project, &["worktree", "prune"])?;
        let directory = text(&self.directory)?;
        run_alone(
            self.project,
            &[
                "worktree",
                "add",
                "--quiet",
                "--no-checkout",
                "--detach",
                directory,
                INTEGRATION,
            ],
        )?;
        for name in self.sources(workspace)? {
            let target = self.directory.join(&name);
            fs::create_dir_all(target.parent().expect("the path is inside the slot"))?;
            clone_directory(&self.project.join(&name), &target)?;
        }
        run(&self.directory, &["reset", "--quiet", "--hard"])?;
        Ok(())
    }

    /// The directories of the project that a new slot gets a copy of.
    fn sources(&self, workspace: &Workspace) -> Result<Vec<String>> {
        let mut names = Vec::new();
        for name in &workspace.clone {
            // Cloning a tracked directory would bring in the user's unfinished changes.
            if self.project.join(name).is_dir() && self.is_ignored(name)? {
                names.push(name.clone());
            }
        }
        Ok(names)
    }

    fn copy_files(&self, workspace: &Workspace) -> Result<()> {
        for name in &workspace.copy {
            let source = self.project.join(name);
            if !source.is_file() {
                continue;
            }
            // A worker could otherwise commit a secret.
            if !self.is_ignored(name)? {
                return Err(Error(format!(
                    "{name} is listed under `copy` in choreographer.toml, but git does not ignore it"
                )));
            }
            let target = self.directory.join(name);
            fs::create_dir_all(target.parent().expect("the path is inside the slot"))?;
            fs::copy(source, target)?;
        }
        Ok(())
    }

    fn is_ignored(&self, name: &str) -> Result<bool> {
        Ok(git(self.project, &["check-ignore", "--quiet", name])?.is_some())
    }
}

/// Copies a directory without using extra space, on file systems that can do that.
/// Modification times must be kept, because build tools compare them.
fn clone_directory(source: &Path, target: &Path) -> Result<()> {
    let mut copy = Command::new("/bin/cp");
    if cfg!(target_os = "macos") {
        copy.args(["-Rcp"]);
    } else {
        copy.args(["-a", "--reflink=auto"]);
    }
    let output = start::output(copy.arg(source).arg(target))?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr);
        return Err(Error(format!(
            "could not clone {}: {}",
            source.display(),
            reason.trim()
        )));
    }
    Ok(())
}

/// The space that a directory uses, without following links.
fn size(path: &Path) -> u64 {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return 0;
    };
    let mut total = metadata.blocks() * 512;
    if metadata.is_dir()
        && let Ok(entries) = fs::read_dir(path)
    {
        total += entries
            .flatten()
            .map(|entry| size(&entry.path()))
            .sum::<u64>();
    }
    total
}

/// Like [`run`], for commands that add a worktree or look at all of them, such as `checkout` with
/// a branch. They wait for each other, because git fails if it finds a worktree that another git
/// has only half added.
fn run_alone(directory: &Path, args: &[&str]) -> Result<String> {
    static ALONE: Mutex<()> = Mutex::new(());
    let _alone = ALONE.lock().expect("git was run without a panic");
    run(directory, args)
}

/// Runs git and turns a failure into an error with git's explanation.
pub(crate) fn run(directory: &Path, args: &[&str]) -> Result<String> {
    let output = start::output(Command::new("git").arg("-C").arg(directory).args(args))?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr);
        return Err(Error(format!(
            "git {} failed: {}",
            args.join(" "),
            reason.trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_owned())
}

fn text(path: &Path) -> Result<&str> {
    path.to_str()
        .ok_or_else(|| Error(format!("{} is not valid UTF-8", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository::tests::run_git;

    const ONE: AssignmentId = AssignmentId(1);
    const TWO: AssignmentId = AssignmentId(2);

    struct Setup {
        _temp: tempfile::TempDir,
        project: PathBuf,
        slot: PathBuf,
        workspace: Workspace,
    }

    impl Setup {
        fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let project = temp.path().join("project");
            fs::create_dir_all(project.join("deps")).unwrap();
            run_git(&project, &["init", "--quiet"]);
            run_git(&project, &["config", "user.name", "Test"]);
            run_git(&project, &["config", "user.email", "test@example.invalid"]);
            fs::write(project.join(".gitignore"), "deps\n.env\n").unwrap();
            fs::write(project.join("code"), "original").unwrap();
            fs::write(project.join("deps/library"), "v1").unwrap();
            fs::write(project.join(".env"), "SECRET").unwrap();
            run_git(&project, &["add", "."]);
            run_git(&project, &["commit", "--quiet", "--message", "start"]);
            let workspace = Workspace {
                copy: vec![".env".into()],
                clone: vec!["deps".into()],
                ..Workspace::default()
            };
            let slot = temp.path().join("slots/1");
            Self {
                _temp: temp,
                project,
                slot,
                workspace,
            }
        }

        fn slot(&self) -> Slot<'_> {
            Slot {
                project: &self.project,
                directory: self.slot.clone(),
            }
        }

        fn start(&self, id: AssignmentId) -> String {
            self.slot()
                .start(id, &self.workspace, &OutputLimit::new(u64::MAX))
                .unwrap()
        }

        fn read(&self, name: &str) -> String {
            fs::read_to_string(self.slot.join(name)).unwrap_or_else(|_| "missing".into())
        }

        fn write(&self, name: &str, content: &str) {
            fs::write(self.slot.join(name), content).unwrap();
        }
    }

    #[test]
    fn a_new_slot_has_the_code_dependencies_and_ignored_files() {
        let setup = Setup::new();
        fs::write(setup.project.join("code"), "unfinished change by the user").unwrap();
        setup.start(ONE);
        assert_eq!(setup.read("code"), "original");
        assert_eq!(setup.read("deps/library"), "v1");
        assert_eq!(setup.read(".env"), "SECRET");
    }

    #[test]
    fn a_kept_commit_survives_when_git_cleans_up() {
        let setup = Setup::new();
        let project = &setup.project;
        let tree = tree(project, "HEAD").unwrap();
        let commit = |message| commit_tree(project, &tree, &["HEAD"], message).unwrap();
        let (kept, lost) = (commit("kept"), commit("lost"));
        keep(project, &kept).unwrap();
        keep(project, &kept).unwrap();
        run_git(project, &["gc", "--quiet", "--prune=now"]);
        let head = run(project, &["rev-parse", "HEAD"]).unwrap();
        assert_eq!(only_parent(project, &kept).unwrap(), Some(head.clone()));
        assert_eq!(only_parent(project, &head).unwrap(), None);
        assert!(only_parent(project, &lost).is_err());

        // Of the reviewed versions of the same work, only the last one is needed.
        let id = AssignmentId(1);
        let (first, last) = (commit("first"), commit("last"));
        keep_reviewed(project, id, &first).unwrap();
        keep_reviewed(project, id, &last).unwrap();
        run_git(project, &["gc", "--quiet", "--prune=now"]);
        assert!(only_parent(project, &first).is_err());
        assert!(only_parent(project, &last).is_ok());
        forget_reviewed(project, id).unwrap();
        forget_reviewed(project, id).unwrap();
        run_git(project, &["gc", "--quiet", "--prune=now"]);
        assert!(only_parent(project, &last).is_err());
    }

    #[test]
    fn slots_can_be_created_at_the_same_time() {
        let setup = Setup::new();
        let slots = setup.slot.parent().unwrap();
        for round in 0..3 {
            std::thread::scope(|scope| {
                for number in 0..8 {
                    let slot = Slot {
                        project: &setup.project,
                        directory: slots.join(format!("{round}-{number}")),
                    };
                    let id = AssignmentId(round * 8 + number);
                    let workspace = &setup.workspace;
                    scope.spawn(move || {
                        slot.start(id, workspace, &OutputLimit::new(u64::MAX))
                            .unwrap()
                    });
                }
            });
        }
    }

    #[test]
    fn cloned_files_are_older_than_the_checked_out_code() {
        let setup = Setup::new();
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(setup.project.join("deps/library"), "built later").unwrap();
        setup.start(ONE);
        let modified = |name| {
            fs::metadata(setup.slot.join(name))
                .unwrap()
                .modified()
                .unwrap()
        };
        assert!(modified("deps/library") < modified("code"));
    }

    #[test]
    fn assignments_take_turns_in_a_slot_without_losing_work() {
        let setup = Setup::new();
        setup.start(ONE);
        setup.write("code", "first");
        setup.write("new", "first");
        setup.slot().release().unwrap();

        setup.start(TWO);
        assert_eq!(
            (setup.read("code"), setup.read("new")),
            ("original".into(), "missing".into())
        );
        setup.write("deps/library", "v2");
        setup.slot().release().unwrap();

        setup
            .slot()
            .resume(ONE, &setup.workspace, &OutputLimit::new(u64::MAX))
            .unwrap();
        assert_eq!(
            (setup.read("code"), setup.read("new")),
            ("first".into(), "first".into())
        );
        assert_eq!(
            setup.read("deps/library"),
            "v2",
            "ignored files stay in the slot"
        );
    }

    #[test]
    fn finished_work_is_one_commit_without_ignored_files() {
        let setup = Setup::new();
        let base = setup.start(ONE);
        setup.write("code", "half");
        setup.slot().release().unwrap();
        setup
            .slot()
            .resume(ONE, &setup.workspace, &OutputLimit::new(u64::MAX))
            .unwrap();
        setup.write("code", "done");
        assert!(
            setup
                .slot()
                .finish(&base, None, "Add the feature")
                .unwrap()
                .is_some()
        );

        let log = run(&setup.project, &["log", "--format=%s", &work_branch(ONE)]).unwrap();
        assert_eq!(log, "Add the feature\nstart");
        let range = format!("{base}..{}", work_branch(ONE));
        let files = run(&setup.project, &["diff", "--name-only", &range]).unwrap();
        assert_eq!(files, "code");
    }

    impl Setup {
        /// Finishes work that writes these files, and returns its base and its commit.
        fn finished(&self, id: AssignmentId, files: &[(&str, &str)]) -> (String, String) {
            let base = self.start(id);
            for (name, content) in files {
                self.write(name, content);
            }
            let commit = self.slot().finish(&base, None, "Work").unwrap().unwrap();
            self.slot().release().unwrap();
            (base, commit)
        }
    }

    #[test]
    fn work_is_combined_without_touching_a_branch_or_a_worktree() {
        let setup = Setup::new();
        let project = &setup.project;
        let (base, one) = setup.finished(ONE, &[("one", "1")]);
        let (_, two) = setup.finished(TWO, &[("two", "2")]);
        move_integration(project, &base, &one).unwrap();
        let head = run(&setup.slot, &["rev-parse", "HEAD"]).unwrap();

        assert_eq!(integration(project).unwrap(), one);
        let Combined::Tree(both) = combine(project, &one, &two).unwrap() else {
            panic!("there is no conflict");
        };
        let commit = commit_tree(project, &both, &[&one], "Both").unwrap();
        assert_eq!(tree(project, &commit).unwrap(), both);
        let files = changed_files(project, &one, &commit).unwrap();
        assert_eq!(files, ["two"], "other work is not part of the changes");
        assert_eq!(
            run(project, &["show", &format!("{commit}:one")]).unwrap(),
            "1"
        );

        assert_eq!(integration(project).unwrap(), one);
        assert_eq!(run(&setup.slot, &["rev-parse", "HEAD"]).unwrap(), head);
        assert_eq!(run(project, &["status", "--porcelain"]).unwrap(), "");
    }

    #[test]
    fn conflicts_name_their_files() {
        let setup = Setup::new();
        let files = |text| [("code", text), ("with space", text), ("same", "same")];
        let (_, one) = setup.finished(ONE, &files("1"));
        let (_, two) = setup.finished(TWO, &files("2"));
        assert_eq!(
            combine(&setup.project, &one, &two).unwrap(),
            Combined::Conflict(vec!["code".into(), "with space".into()])
        );
        let error = combine(&setup.project, &one, "missing").unwrap_err();
        assert!(error.to_string().contains("merge-tree"), "{error}");
    }

    #[test]
    fn work_that_was_merged_in_another_way_adds_nothing() {
        let setup = Setup::new();
        let (_, one) = setup.finished(ONE, &[("code", "same"), ("more", "x")]);
        let (_, two) = setup.finished(TWO, &[("code", "same")]);
        let same = tree(&setup.project, &one).unwrap();
        for commit in [&one, &two] {
            let combined = combine(&setup.project, &one, commit).unwrap();
            assert_eq!(combined, Combined::Tree(same.clone()));
        }
    }

    #[test]
    fn a_branch_that_stayed_behind_its_new_base_is_moved() {
        let setup = Setup::new();
        let project = &setup.project;
        let (base, one) = setup.finished(ONE, &[("one", "1")]);
        let (_, two) = setup.finished(TWO, &[("two", "2")]);
        let head = || run(project, &["rev-parse", &work_branch(TWO)]).unwrap();
        repair_work_branch(project, TWO, &base, "unused").unwrap();
        assert_eq!(head(), two, "nothing was cut off");

        let Combined::Tree(both) = combine(project, &one, &two).unwrap() else {
            panic!("there is no conflict");
        };
        let commit = commit_tree(project, &both, &[&one], "Both").unwrap();
        repair_work_branch(project, TWO, &one, &commit).unwrap();
        assert_eq!(head(), commit);
    }

    #[test]
    fn finishing_without_changes_makes_no_commit() {
        let setup = Setup::new();
        let base = setup.start(ONE);
        assert!(
            setup
                .slot()
                .finish(&base, None, "Nothing")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn the_users_hooks_and_checkout_are_left_alone() {
        let setup = Setup::new();
        let hook = setup.project.join(".git/hooks/pre-commit");
        fs::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
        fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let branch = run(&setup.project, &["branch", "--show-current"]).unwrap();
        let base = setup.start(ONE);
        setup.write("code", "done");
        assert!(setup.slot().finish(&base, None, "Work").unwrap().is_some());
        assert_eq!(
            run(&setup.project, &["branch", "--show-current"]).unwrap(),
            branch
        );
        assert_eq!(run(&setup.project, &["status", "--porcelain"]).unwrap(), "");
    }

    #[test]
    fn a_slot_that_grew_too_large_starts_from_a_fresh_clone() {
        let setup = Setup::new();
        setup.start(ONE);
        setup.write("deps/junk", &"x".repeat(1_000_000));
        setup.slot().release().unwrap();
        let limit = OutputLimit::new(500_000);
        setup.slot().start(TWO, &setup.workspace, &limit).unwrap();
        assert_eq!(limit.problem(), None);
        assert_eq!(
            (setup.read("deps/library"), setup.read("deps/junk")),
            ("v1".into(), "missing".into())
        );
        assert_eq!(setup.read("code"), "original");
    }

    #[test]
    fn build_output_is_only_replaced_if_that_saves_space() {
        // The slot, a new copy and the limit.
        assert!(!is_worth_replacing(10, 0, 10));
        assert!(is_worth_replacing(11, 10, 10));
        assert!(!is_worth_replacing(11, 11, 10));
        assert!(!is_worth_replacing(21, 11, 10));
        assert!(is_worth_replacing(22, 11, 10));
        assert!(!is_worth_replacing(11, 30, 10));
    }

    #[test]
    fn a_slot_keeps_its_output_if_a_new_copy_is_too_large_as_well() {
        let setup = Setup::new();
        fs::write(setup.project.join("deps/library"), "x".repeat(1_000_000)).unwrap();
        setup.start(ONE);
        setup.write("deps/built", "warm");
        setup.slot().release().unwrap();
        let limit = OutputLimit::new(500_000);
        setup.slot().start(TWO, &setup.workspace, &limit).unwrap();
        assert_eq!(setup.read("deps/built"), "warm");
        let problem = limit.problem().unwrap();
        assert!(problem.contains("in deps has 0.1 GB"), "{problem}");
    }

    #[test]
    fn a_damaged_slot_is_created_again() {
        let setup = Setup::new();
        setup.start(ONE);
        setup.slot().release().unwrap();
        fs::remove_file(setup.slot.join(".git")).unwrap();
        setup.start(TWO);
        assert_eq!(setup.read("code"), "original");
    }

    #[test]
    fn a_file_that_git_would_commit_is_not_copied() {
        let mut setup = Setup::new();
        fs::write(setup.project.join("notes"), "private").unwrap();
        setup.workspace.copy = vec!["notes".into()];
        let error = setup
            .slot()
            .start(ONE, &setup.workspace, &OutputLimit::new(u64::MAX))
            .unwrap_err();
        assert!(error.to_string().contains("does not ignore"), "{error}");
    }
}
