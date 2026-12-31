//! Files and directories of the integration branch, or of work.

use super::{Answer, Now, commit_of, is_moving, short};
use crate::files::{all_of, read_of};
use crate::server::Server;
use crate::so_far::Place;
use crate::store::StoredProject;
use crate::worktree::{INTEGRATION, tip};
use crate::{Error, Result, text};
use choreographer_core::assignment::AssignmentId;
use choreographer_core::files::{FileContent, FileKind, NotShown};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::worktree::Worktree;

/// How many paths one call can have.
const PATHS: usize = 20;
/// How many characters of a path or of the target of a link are shown.
const PATH: usize = 300;

/// The lines of files that are wanted, counted from 1.
#[derive(Clone, Copy)]
pub(super) struct Lines {
    from: usize,
    to: Option<usize>,
}

impl Lines {
    pub(super) fn new(from: Option<usize>, to: Option<usize>) -> Result<Self> {
        let from = from.unwrap_or(1);
        if from == 0 || to.is_some_and(|to| to < from) {
            return Err(Error(
                "lines are counted from 1, and to_line must not be before from_line".into(),
            ));
        }
        Ok(Self { from, to })
    }

    fn is_all(self) -> bool {
        self.from == 1 && self.to.is_none()
    }
}

/// Where the files are read.
enum Files {
    Commit {
        project: PathBuf,
        commit: String,
        names: BTreeMap<String, FileKind>,
    },
    Worktree(Worktree),
}

impl Files {
    fn at(project: &Path, commit: &str) -> Result<Self> {
        let files = all_of(project, commit)?.into_iter();
        Ok(Self::Commit {
            project: project.to_owned(),
            commit: commit.to_owned(),
            names: files.map(|file| (file.path, file.kind)).collect(),
        })
    }

    fn read(&self, path: &str) -> Result<(FileContent, Option<u64>)> {
        match self {
            Self::Commit {
                project, commit, ..
            } => match read_of(project, commit, path)? {
                (FileContent::Missing, _) => Err(Error(
                    "because there is no such file or directory in this commit".into(),
                )),
                found => Ok(found),
            },
            Self::Worktree(files) => files.read(path),
        }
    }

    /// What is directly in a directory, with the number of files in each directory. Nothing if no
    /// file is in it.
    fn list(&self, directory: &str) -> Vec<(String, usize)> {
        let start = match directory {
            "" => String::new(),
            directory => format!("{directory}/"),
        };
        let mut found = BTreeMap::new();
        let mut add = |path: &str| {
            let Some(rest) = path.strip_prefix(&start) else {
                return;
            };
            // Another repository in the project ends with a slash itself.
            let name = match rest.split_once('/') {
                Some((name, _)) => format!("{name}/"),
                None => rest.to_owned(),
            };
            *found.entry(name).or_default() += 1;
        };
        match self {
            Self::Commit { names, .. } => names.keys().for_each(|path| add(path)),
            Self::Worktree(files) => files.names().for_each(add),
        }
        found.into_iter().collect()
    }

    fn is_link(&self, path: &str) -> bool {
        match self {
            Self::Commit { names, .. } => names.get(path) == Some(&FileKind::Link),
            Self::Worktree(files) => files.is_link(path),
        }
    }
}

impl Server {
    pub(super) fn read_files(
        &self,
        project: &StoredProject,
        assignment: Option<AssignmentId>,
        paths: &[String],
        lines: Lines,
    ) -> Result<Answer> {
        if paths.len() > PATHS {
            return Err(Error(format!("read at most {PATHS} paths at once")));
        }
        let root = [".".to_owned()];
        let paths = if paths.is_empty() { &root } else { paths };
        let Some(id) = assignment else {
            let commit = tip(&project.path, INTEGRATION)?.ok_or_else(|| {
                Error(format!(
                    "there is no integration branch {INTEGRATION} yet, because no work has started"
                ))
            })?;
            let files = Files::at(&project.path, &commit)?;
            return Ok(Answer {
                head: format!("Files of the integration branch {INTEGRATION}, commit {commit}"),
                body: show_all(&files, paths, lines)?,
            });
        };

        let work = self.state().work(project, id)?;
        let is_over = work.stored.shown.state.is_finished();
        let source = match &work.now {
            Now::At(source) if !is_over => source,
            Now::Moving => return Err(is_moving(id)),
            _ => {
                let why = match is_over {
                    true => "is over, so it has no worktree any more",
                    false => "has not started, so it has no worktree yet",
                };
                return Err(Error(format!(
                    "assignment {} {why}. Call read_files without an assignment to read the \
                     integration branch, which has all merged work",
                    id.0
                )));
            }
        };
        let (files, commit) = match &source.place {
            Place::Files(directory) => (Files::Worktree(Worktree::open(directory)?), None),
            Place::Commit(name) => {
                let commit = commit_of(&project.path, name)?;
                (Files::at(&project.path, &commit)?, Some(commit))
            }
        };
        let body = show_all(&files, paths, lines);
        // Before a problem is told, because other work can be the reason for it.
        self.still_at(project, id, source)?;
        let place = match commit {
            None => "Files of its worktree",
            Some(_) => "Files of its saved work, because no worker uses a worktree for it now",
        };
        let version = work.version(&source.base, commit.as_deref());
        Ok(Answer {
            head: format!("{}\n{place}\nVersion: {version}", work.name()),
            body: body?,
        })
    }
}

/// Shows each path, or why it is not read. Fails if nothing can be read.
fn show_all(files: &Files, paths: &[String], lines: Lines) -> Result<String> {
    let mut parts = Vec::new();
    let mut has_any = false;
    for path in paths {
        let shown = inside(path).and_then(|path| show(files, &path, lines));
        has_any |= shown.is_ok();
        parts.push(match shown {
            Ok(shown) => shown,
            Err(error) => format!("--- {}: not read, {error}", short(path, PATH)),
        });
    }
    let text = parts.join("\n\n");
    match has_any {
        true => Ok(text),
        false => Err(Error(text)),
    }
}

/// The path in the way in which git names it, if it stays in the project.
fn inside(path: &str) -> Result<String> {
    let refuse = |why: &str| Err(Error(why.into()));
    if path.starts_with('/') {
        return refuse("because only paths from the root of the project are possible");
    }
    let parts: Vec<_> = path
        .split('/')
        .filter(|part| !matches!(*part, "" | "."))
        .collect();
    if parts.contains(&"..") {
        return refuse("because a path must not have `..`");
    }
    if parts.iter().any(|part| part.eq_ignore_ascii_case(".git")) {
        return refuse("because .git belongs to git and not to the files of the project");
    }
    if path.contains('\0') {
        return refuse("because no path has this character");
    }
    Ok(parts.join("/"))
}

fn show(files: &Files, path: &str, lines: Lines) -> Result<String> {
    let name = short(path, PATH);
    let found = files.list(path);
    if path.is_empty() || !found.is_empty() {
        let name = if path.is_empty() { "." } else { &name };
        return list(files, path, name, &found);
    }
    let (content, size) = files.read(path)?;
    let bytes = size.unwrap_or_default();
    Ok(match content {
        FileContent::Text { text } => excerpt(&name, &text, lines)?,
        FileContent::Image { .. }
        | FileContent::NotShown {
            reason: NotShown::Binary,
        } => format!("--- {name}: a binary file with {bytes} bytes"),
        FileContent::NotShown {
            reason: NotShown::TooLarge,
        } => format!("--- {name}: too large to be read, with {bytes} bytes"),
        FileContent::Link { target } => format!(
            "--- {name}: a link to {}. Links are not followed. If the target is in the project, \
             read it by its own path",
            short(&target, PATH)
        ),
        FileContent::Submodule { commit } => {
            format!("--- {name}: another repository, at commit {commit}")
        }
        FileContent::Missing => return Err(Error("because there is no such file".into())),
    })
}

fn list(files: &Files, path: &str, name: &str, found: &[(String, usize)]) -> Result<String> {
    let mut lines = vec![format!(
        "--- {name}: a directory with {} entries",
        found.len()
    )];
    for (entry, count) in found {
        let shown = text::clean(entry).replace('\n', " ");
        let whole = match path {
            "" => entry.clone(),
            path => format!("{path}/{entry}"),
        };
        lines.push(match entry.ends_with('/') {
            true => format!("{shown} ({count} files)"),
            false if files.is_link(&whole) => format!("{shown} (link)"),
            false => shown,
        });
    }
    Ok(lines.join("\n"))
}

/// The wanted lines of a file.
fn excerpt(name: &str, text: &str, wanted: Lines) -> Result<String> {
    let text = text::clean(text);
    let lines: Vec<_> = text.lines().collect();
    let all = lines.len();
    if wanted.is_all() {
        return Ok(format!("--- {name}: {all} lines\n{}", lines.join("\n")));
    }
    if wanted.from > all {
        return Err(Error(format!("because it has only {all} lines")));
    }
    let to = wanted.to.map_or(all, |to| to.min(all));
    let from = wanted.from;
    Ok(format!(
        "--- {name}: lines {from} to {to} of {all}\n{}",
        lines[from - 1..to].join("\n")
    ))
}
