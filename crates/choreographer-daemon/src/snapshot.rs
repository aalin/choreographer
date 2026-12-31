//! Remembers all files of a worktree at a moment, and finds out what changed between two moments.
//!
//! Git does the work, with an index and a directory for objects of our own. So the index, the
//! branches and the locks of the worktree are never touched, and nothing stays in the repository.

use crate::agent::calls::{change, hunk};
use crate::{Error, Result, worktree};
use choreographer_client::start;
use choreographer_core::activity::{ChangeKind, DiffLine, FileChange};
use rustix::process::{Pid, Signal, kill_process_group};
use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::fs::{self, DirBuilder, File};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

/// Settings of the user that could change files elsewhere, ask or refuse something.
const SETTINGS: [&str; 5] = [
    "core.hooksPath=/dev/null",
    "core.fsmonitor=false",
    // A split index would have a part in the repository.
    "core.splitIndex=false",
    "core.safecrlf=false",
    "advice.addEmbeddedRepo=false",
];

/// So that no setting of the user can hide a part of a diff.
const COMPLETE: [&str; 3] = ["--no-textconv", "--no-renames", "--ignore-submodules=none"];

/// The content of larger files is not compared.
const LARGE: &str = "core.bigFileThreshold=1m";

/// The snapshots of one worktree. They are gone when this is dropped.
pub struct Snapshots {
    worktree: PathBuf,
    /// Has our index and our objects.
    files: PathBuf,
}

/// All files that git does not ignore, as a tree of git.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot(String);

/// A changed file of a review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    pub path: String,
    pub kind: ChangeKind,
    /// How many were added and removed. Nothing if it is binary or large.
    pub lines: Option<(usize, usize)>,
}

/// A changed file, as git names it in its list.
struct Listed {
    path: OsString,
    kind: ChangeKind,
    /// The old and the new content.
    objects: (String, String),
    /// Whether both sides are normal files, and not links or other repositories.
    is_file: bool,
}

impl Snapshots {
    /// `files` is a directory that only this uses. It is replaced if it exists.
    pub fn begin(worktree: &Path, files: PathBuf) -> Result<Self> {
        if files.exists() {
            fs::remove_dir_all(&files)?;
        }
        let snapshots = Self {
            worktree: worktree.to_owned(),
            files,
        };
        let objects = snapshots.files.join("objects/info");
        let mut builder = DirBuilder::new();
        builder.recursive(true).mode(0o700).create(&objects)?;

        let mut git = Command::new("git");
        git.arg("-C").arg(worktree).args([
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "objects",
            "--git-path",
            "index",
        ]);
        let output = start::output(&mut git)?;
        let mut paths = output.stdout.split(|byte| *byte == b'\n');
        let (Some(theirs), Some(index), true) =
            (paths.next(), paths.next(), output.status.success())
        else {
            return Err(failure("rev-parse", &output.stderr));
        };
        // What the repository has is read from there.
        fs::write(objects.join("alternates"), [theirs, b"\n"].concat())?;
        // The index knows which files did not change since, so git does not have to read them.
        let index = Path::new(OsStr::from_bytes(index));
        if index.exists() {
            let time = fs::metadata(index)?.modified()?;
            let ours = snapshots.index();
            fs::copy(index, &ours)?;
            // Git reads a file again if it changed at the time of the index or later.
            File::options().write(true).open(ours)?.set_modified(time)?;
        }
        Ok(snapshots)
    }

    fn index(&self) -> PathBuf {
        self.files.join("index")
    }

    /// Remembers the files as they are now. Returns nothing if `gives_up` said so meanwhile.
    pub fn take(&self, gives_up: &dyn Fn() -> bool) -> Result<Option<Snapshot>> {
        // A file that cannot be read, or that disappears at this moment, does not matter.
        let add = ["add", "--all", "--ignore-errors"].map(OsStr::new);
        if self.git(&add, &[0, 1], gives_up)?.is_none() {
            return Ok(None);
        }
        let tree = self.git(&[OsStr::new("write-tree")], &[0], gives_up)?;
        Ok(tree.map(|tree| Snapshot(String::from_utf8_lossy(&tree).trim().to_owned())))
    }

    /// What changed between two snapshots, with paths inside the worktree. Only the first `most`
    /// files have their lines. Binary files, links, large files and those with only another mode
    /// never have any.
    pub fn changes(
        &self,
        from: &Snapshot,
        to: &Snapshot,
        most: usize,
        gives_up: &dyn Fn() -> bool,
    ) -> Result<Option<Vec<FileChange>>> {
        if from == to {
            return Ok(Some(Vec::new()));
        }
        let args = ["-z", "--raw", "--numstat"].map(OsStr::new);
        let Some(list) = self.diff(from, to, &args, gives_up)? else {
            return Ok(None);
        };
        let (listed, counts) = parse_list(&list);
        let count = |file: &Listed| match file.is_file {
            true => counts.get(&file.path).copied().unwrap_or_default(),
            false => (0, 0),
        };
        let shown = listed.iter().take(most);
        let shown = shown.filter(|file| count(file) != (0, 0));
        let mut args: Vec<&OsStr> = ["-p", "-U3", "--full-index", "--"].map(OsStr::new).into();
        let options = args.len();
        args.extend(shown.map(|file| &*file.path));
        let mut patches = HashMap::new();
        if args.len() > options {
            let Some(patch) = self.diff(from, to, &args, gives_up)? else {
                return Ok(None);
            };
            patches = parse_patch(&String::from_utf8_lossy(&patch));
        }
        let changes = listed.iter().enumerate().map(|(index, file)| {
            let (added, removed) = count(file);
            let has_lines = index < most && (added, removed) != (0, 0);
            let lines = has_lines.then(|| patches.get(&file.objects).cloned());
            let lines = lines.flatten().unwrap_or_default();
            FileChange {
                added,
                removed,
                ..change(&file.path.to_string_lossy(), file.kind, lines)
            }
        });
        Ok(Some(changes.collect()))
    }

    /// The files of a commit or a branch.
    pub fn of(&self, commit: &str, gives_up: &dyn Fn() -> bool) -> Result<Option<Snapshot>> {
        let tree = format!("{commit}^{{tree}}");
        let args = ["rev-parse", "--verify", &tree].map(OsStr::new);
        let tree = self.git(&args, &[0], gives_up)?;
        Ok(tree.map(|tree| Snapshot(String::from_utf8_lossy(&tree).trim().to_owned())))
    }

    /// The diff that a review would show if these files were the finished work, which brings in
    /// the commit `merges` if there is one.
    pub fn review(
        &self,
        base: &str,
        merges: Option<&str>,
        files: &Snapshot,
        gives_up: &dyn Fn() -> bool,
    ) -> Result<Option<String>> {
        let diff = self.reviewed(base, merges, files, &[], gives_up)?;
        Ok(diff.map(|diff| String::from_utf8_lossy(&diff).trim_end().to_owned()))
    }

    /// All files that [`Self::review`] shows, but a renamed one counts as removed and added.
    pub fn changed(
        &self,
        base: &str,
        merges: Option<&str>,
        files: &Snapshot,
        gives_up: &dyn Fn() -> bool,
    ) -> Result<Option<Vec<Changed>>> {
        let more = [&COMPLETE[..], &["--raw", "--numstat", "-z"]].concat();
        let more: Vec<_> = more.into_iter().map(OsStr::new).collect();
        let list = self.reviewed(base, merges, files, &more, gives_up)?;
        Ok(list.map(|list| {
            let (listed, counts) = parse_list(list.trim_ascii_start());
            let changed = listed.into_iter().map(|file| Changed {
                lines: counts.get(&file.path).copied(),
                path: file.path.to_string_lossy().into_owned(),
                kind: file.kind,
            });
            changed.collect()
        }))
    }

    /// The part of the diff for these files and directories.
    pub fn diff_of(
        &self,
        base: &str,
        merges: Option<&str>,
        files: &Snapshot,
        paths: &[String],
        gives_up: &dyn Fn() -> bool,
    ) -> Result<Option<String>> {
        let more = COMPLETE.into_iter().chain(["--patch", "--"]);
        let more = more.chain(paths.iter().map(String::as_str));
        let more: Vec<_> = more.map(OsStr::new).collect();
        let diff = self.reviewed(base, merges, files, &more, gives_up)?;
        Ok(diff.map(|diff| String::from_utf8_lossy(&diff).trim_end().to_owned()))
    }

    fn reviewed(
        &self,
        base: &str,
        merges: Option<&str>,
        files: &Snapshot,
        more: &[&OsStr],
        gives_up: &dyn Fn() -> bool,
    ) -> Result<Option<Vec<u8>>> {
        let mut result = files.0.clone();
        if let Some(merges) = merges {
            // Git compares a merge only as a commit. This one is with our own objects.
            let author = [
                "-c",
                "user.name=Choreographer",
                "-c",
                "user.email=none@example.invalid",
            ];
            let commit = ["commit-tree", &files.0, "-p", base, "-p", merges, "-m", "x"];
            let args: Vec<_> = author.iter().chain(&commit).map(OsStr::new).collect();
            let Some(commit) = self.git(&args, &[0], gives_up)? else {
                return Ok(None);
            };
            result = String::from_utf8_lossy(&commit).trim().to_owned();
        }
        let args = worktree::diff_args(base, &result, merges.is_some());
        // The review itself also shows large files.
        let options = ["-c", LARGE, "--literal-pathspecs"].into_iter();
        let args = options.filter(|_| !more.is_empty()).chain(args);
        let args: Vec<_> = args.map(OsStr::new).chain(more.iter().copied()).collect();
        self.git(&args, &[0], gives_up)
    }

    /// How git names the files. Other files have another name.
    pub fn name<'a>(&self, files: &'a Snapshot) -> &'a str {
        &files.0
    }

    /// Whether the newest snapshot has this file. It has none that git ignores.
    pub fn has(&self, path: &str, gives_up: &dyn Fn() -> bool) -> Result<bool> {
        let args = ["--literal-pathspecs", "ls-files", "-z", "--", path].map(OsStr::new);
        let found = self.git(&args, &[0], gives_up)?;
        Ok(found.is_some_and(|found| !found.is_empty()))
    }

    fn diff(
        &self,
        from: &Snapshot,
        to: &Snapshot,
        args: &[&OsStr],
        gives_up: &dyn Fn() -> bool,
    ) -> Result<Option<Vec<u8>>> {
        let start = [
            "-c",
            LARGE,
            "--literal-pathspecs",
            "diff-tree",
            "-r",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            "--ignore-submodules=none",
            &from.0,
            &to.0,
        ];
        self.git(&[&start.map(OsStr::new)[..], args].concat(), &[0], gives_up)
    }

    /// Runs git with our index and objects, and ends it when `gives_up` says so.
    fn git(
        &self,
        args: &[&OsStr],
        expected: &[i32],
        gives_up: &dyn Fn() -> bool,
    ) -> Result<Option<Vec<u8>>> {
        // Files instead of pipes, so that nobody has to read while git runs.
        let (output, errors) = (self.files.join("output"), self.files.join("errors"));
        let mut lfs = OsString::from("lfs.storage=");
        lfs.push(self.files.join("lfs"));
        let mut git = Command::new("git");
        git.arg("-C").arg(&self.worktree);
        for setting in SETTINGS {
            git.args(["-c", setting]);
        }
        git.arg("-c")
            .arg(lfs)
            .args(args)
            .env("GIT_INDEX_FILE", self.index())
            .env("GIT_OBJECT_DIRECTORY", self.files.join("objects"))
            .env("GIT_OPTIONAL_LOCKS", "0")
            .process_group(0)
            .stdin(std::process::Stdio::null())
            .stdout(File::create(&output)?)
            .stderr(File::create(&errors)?);
        let mut child = start::spawn(&mut git)?;
        let mut pause = Duration::from_millis(1);
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if gives_up() {
                // Also a filter that git started.
                if let Some(group) = Pid::from_raw(child.id() as i32) {
                    let _ = kill_process_group(group, Signal::KILL);
                }
                child.wait()?;
                return Ok(None);
            }
            thread::sleep(pause);
            pause = (pause * 2).min(Duration::from_millis(20));
        };
        if !status.code().is_some_and(|code| expected.contains(&code)) {
            return Err(failure("snapshot", &fs::read(errors)?));
        }
        Ok(Some(fs::read(output)?))
    }
}

impl Drop for Snapshots {
    fn drop(&mut self) {
        // What stays is removed when the daemon starts again.
        let _ = fs::remove_dir_all(&self.files);
    }
}

fn failure(what: &str, errors: &[u8]) -> Error {
    let errors = String::from_utf8_lossy(errors);
    Error(format!("git {what} failed: {}", errors.trim()))
}

type Counts = HashMap<OsString, (usize, usize)>;

/// Reads the list of changed files, and how many lines were added and removed. Those without lines
/// have no numbers.
fn parse_list(list: &[u8]) -> (Vec<Listed>, Counts) {
    let (mut listed, mut counts) = (Vec::new(), HashMap::new());
    let mut parts = list.split(|byte| *byte == 0);
    while let Some(part) = parts.next() {
        if let Some(about) = part.strip_prefix(b":") {
            // Such as `100644 100755 <old> <new> M`, and the path comes next.
            let about = String::from_utf8_lossy(about);
            let fields: Vec<_> = about.split(' ').collect();
            let (&[old, new, from, to, status], Some(path)) = (&*fields, parts.next()) else {
                continue;
            };
            listed.push(Listed {
                path: OsStr::from_bytes(path).to_owned(),
                kind: match status {
                    "A" => ChangeKind::Added,
                    "D" => ChangeKind::Deleted,
                    _ => ChangeKind::Changed,
                },
                objects: (from.to_owned(), to.to_owned()),
                is_file: [old, new]
                    .iter()
                    .all(|mode| mode.starts_with("100") || *mode == "000000"),
            });
            continue;
        }
        let mut fields = part.splitn(3, |byte| *byte == b'\t');
        let mut number = || str::from_utf8(fields.next()?).ok()?.parse::<usize>().ok();
        if let (Some(added), Some(removed)) = (number(), number())
            && let Some(path) = fields.next()
        {
            counts.insert(OsStr::from_bytes(path).to_owned(), (added, removed));
        }
    }
    (listed, counts)
}

/// The lines of each file in a patch, by its old and new content.
fn parse_patch(patch: &str) -> HashMap<(String, String), Vec<DiffLine>> {
    let mut patches: HashMap<(String, String), Vec<DiffLine>> = HashMap::new();
    let mut file: Vec<DiffLine> = Vec::new();
    let mut objects = None;
    // Lines of a file always begin with a sign, so nothing in them looks like a header.
    let mut lines = patch.split('\n').peekable();
    while let Some(line) = lines.next() {
        if let Some(about) = line.strip_prefix("index ") {
            let about = about.split(' ').next().unwrap_or_default();
            objects = about.split_once("..");
        } else if let Some((old, new)) = line.strip_prefix("@@ -").and_then(starts) {
            let is_line = |line: &&str| line.starts_with([' ', '+', '-', '\\']);
            let content = std::iter::from_fn(|| lines.next_if(is_line));
            hunk(&mut file, old, new, content);
        }
        if lines.peek().is_none_or(|next| next.starts_with("diff "))
            && let Some((from, to)) = objects.take()
        {
            patches.insert((from.into(), to.into()), std::mem::take(&mut file));
        }
    }
    patches
}

/// Where a part of a patch starts, from a text such as `1,5 +1,6 @@`.
fn starts(text: &str) -> Option<(Option<u32>, Option<u32>)> {
    let (old, rest) = text.split_once(" +")?;
    let new = rest.split(' ').next()?;
    let number = |range: &str| range.split(',').next()?.parse().ok();
    Some((number(old), number(new)))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::repository::git;
    use crate::repository::tests::{repository, run_git};
    use std::os::unix::fs::{PermissionsExt, symlink};

    /// A repository, and a place for snapshots.
    pub(crate) fn project(temp: &Path) -> (PathBuf, PathBuf) {
        let project = temp.join("project");
        fs::create_dir(&project).unwrap();
        repository(&project);
        (project, temp.join("snapshots/1"))
    }

    fn take(snapshots: &Snapshots) -> Snapshot {
        snapshots.take(&|| false).unwrap().unwrap()
    }

    fn compare(snapshots: &Snapshots, from: &Snapshot, to: &Snapshot) -> Vec<FileChange> {
        let changes = snapshots.changes(from, to, 20, &|| false);
        changes.unwrap().unwrap()
    }

    #[test]
    fn finds_every_kind_of_change() {
        let temp = tempfile::tempdir().unwrap();
        let (project, files) = project(temp.path());
        let write = |name: &str, text: &[u8]| fs::write(project.join(name), text).unwrap();
        write(".gitignore", b"ignored\n");
        let long: Vec<_> = (1..=20).map(|line| format!("line {line}\n")).collect();
        write("changed", long.concat().as_bytes());
        for name in ["deleted", "mode", "renamed"] {
            write(name, name.as_bytes());
        }
        // Not in a commit, so the first snapshot has to have it.
        write("binary", b"a\0b");
        let snapshots = Snapshots::begin(&project, files.clone()).unwrap();
        let before = take(&snapshots);

        let text = long
            .concat()
            .replace("line 2\n", "-- two\n\u{1b}[31mmore\n");
        write("changed", text.replace("line 19\n", "").as_bytes());
        write("binary", b"a\0c");
        write("ignored", b"secret");
        write("large", "x\n".repeat(600_000).as_bytes());
        write("new \"\u{e9}", b"no line break");
        fs::remove_file(project.join("deleted")).unwrap();
        // A directory takes the place of a file.
        fs::create_dir(project.join("deleted")).unwrap();
        write("deleted/inside", b"in\n");
        fs::rename(project.join("renamed"), project.join("other")).unwrap();
        fs::set_permissions(project.join("mode"), PermissionsExt::from_mode(0o755)).unwrap();
        symlink("/etc/passwd", project.join("link")).unwrap();
        let after = take(&snapshots);
        let changes = compare(&snapshots, &before, &after);

        let short = changes.iter().map(|change| {
            let numbers = (change.added, change.removed, change.lines.len());
            (&*change.path, change.kind, numbers)
        });
        use ChangeKind::{Added, Changed, Deleted};
        assert_eq!(
            short.collect::<Vec<_>>(),
            [
                ("binary", Changed, (0, 0, 0)),
                ("changed", Changed, (2, 2, 13)),
                ("deleted", Deleted, (0, 1, 1)),
                ("deleted/inside", Added, (1, 0, 1)),
                ("large", Added, (0, 0, 0)),
                ("link", Added, (0, 0, 0)),
                ("mode", Changed, (0, 0, 0)),
                ("new \"\u{e9}", Added, (1, 0, 1)),
                ("other", Added, (1, 0, 1)),
                ("renamed", Deleted, (0, 1, 1)),
            ]
        );
        let same = |line: u32, now: u32| DiffLine::Same(Some(now), format!("line {line}"));
        assert_eq!(
            changes[1].lines[..8],
            [
                same(1, 1),
                DiffLine::Removed(Some(2), "line 2".into()),
                DiffLine::Added(Some(2), "-- two".into()),
                DiffLine::Added(Some(3), "more".into()),
                same(3, 4),
                same(4, 5),
                same(5, 6),
                DiffLine::Gap,
            ]
        );
        assert_eq!(compare(&snapshots, &after, &after), []);
        assert!(snapshots.has("large", &|| false).unwrap());
        assert!(!snapshots.has("ignored", &|| false).unwrap());
        assert!(snapshots.take(&|| true).unwrap().is_none());
        drop(snapshots);
        assert!(!files.exists());
    }

    #[test]
    fn the_repository_of_the_worker_stays_the_same() {
        let temp = tempfile::tempdir().unwrap();
        let (project, files) = project(temp.path());
        fs::write(project.join("a"), "one\n").unwrap();
        run_git(&project, &["add", "a"]);
        fs::write(project.join("a"), "two\n").unwrap();
        fs::write(project.join("b"), "new\n").unwrap();
        let state = || {
            let index = fs::read(project.join(".git/index")).unwrap();
            let status = git(&project, &["--no-optional-locks", "status", "--porcelain"]);
            let objects = git(&project, &["count-objects"]);
            (index, status.unwrap(), objects.unwrap())
        };
        let before = state();
        assert_eq!(before.1.as_deref(), Some("AM a\n?? b"));
        // Somebody else uses the index at this moment.
        fs::write(project.join(".git/index.lock"), "").unwrap();
        let snapshots = Snapshots::begin(&project, files).unwrap();
        let first = take(&snapshots);
        fs::write(project.join("c"), "more\n").unwrap();
        let second = take(&snapshots);
        assert_eq!(compare(&snapshots, &first, &second).len(), 1);
        fs::remove_file(project.join("c")).unwrap();
        fs::remove_file(project.join(".git/index.lock")).unwrap();
        assert!(state() == before);

        // Only the files count, and not what is in a commit.
        let first = take(&snapshots);
        run_git(&project, &["add", "--all"]);
        run_git(&project, &["commit", "--quiet", "--message", "work"]);
        assert_eq!(take(&snapshots), first);
    }

    #[test]
    fn a_repository_inside_the_worktree_is_no_problem() {
        let temp = tempfile::tempdir().unwrap();
        let (project, files) = project(temp.path());
        let snapshots = Snapshots::begin(&project, files).unwrap();
        let first = take(&snapshots);
        fs::create_dir(project.join("inner")).unwrap();
        run_git(&project.join("inner"), &["init", "--quiet"]);
        fs::write(project.join("inner/a"), "a\n").unwrap();
        fs::write(project.join("z"), "z\n").unwrap();
        let changes = compare(&snapshots, &first, &take(&snapshots));
        assert!(changes.iter().any(|change| change.path == "z"));
    }

    #[test]
    fn unfinished_work_looks_like_its_review() {
        let temp = tempfile::tempdir().unwrap();
        let (project, files) = project(temp.path());
        let run = |args: &[&str]| run_git(&project, args);
        let commit = |name: &str, text: &str| {
            fs::write(project.join(name), text).unwrap();
            run(&["add", "--all"]);
            run(&["commit", "--quiet", "--message", name]);
            git(&project, &["rev-parse", "HEAD"]).unwrap().unwrap()
        };
        let start = commit("a", "one\n");
        let base = commit("a", "two\n");
        run(&["checkout", "--quiet", "-b", "other", &start]);
        let merges = commit("a", "three\n");
        run(&["checkout", "--quiet", "--detach", &base]);
        fs::rename(project.join("a"), project.join("b")).unwrap();
        fs::write(project.join("a"), "two\nthree\n").unwrap();
        let snapshots = Snapshots::begin(&project, files).unwrap();
        let now = take(&snapshots);
        for merges in [None, Some(&*merges)] {
            let parents: Vec<_> = [&*base].into_iter().chain(merges).collect();
            run(&["add", "--all"]);
            let tree = git(&project, &["write-tree"]).unwrap().unwrap();
            let commit = worktree::commit_tree(&project, &tree, &parents, "work").unwrap();
            let review = worktree::diff(&project, &base, &commit).unwrap();
            let so_far = snapshots.review(&base, merges, &now, &|| false);
            assert!(!review.is_empty());
            assert_eq!(so_far.unwrap().unwrap(), review);
        }
    }
}
