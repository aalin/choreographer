//! Reads the files of a worktree while a worker may change them, and nothing else.
//!
//! Only what git names is read, so ignored files and `.git` never are. Each directory of a path is
//! opened from the one before, and no link is followed at any place. So a worker cannot exchange
//! something for a link between the check and the reading.

use crate::files::read_open;
use crate::{Error, Result};
use choreographer_client::start;
use choreographer_core::files::FileContent;
use rustix::fs::{AtFlags, FileType, Mode, OFlags, open, openat, readlinkat, statat};
use rustix::io::Errno;
use std::collections::BTreeSet;
use std::fs::File;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

pub(super) struct Worktree {
    directory: PathBuf,
    root: OwnedFd,
    /// Every file that git does not ignore.
    names: BTreeSet<String>,
}

impl Worktree {
    pub(super) fn open(directory: &Path) -> Result<Self> {
        let root = open(directory, inner(OFlags::DIRECTORY), Mode::empty());
        let root = root.map_err(|error| Error(format!("could not open the worktree: {error}")))?;
        let mut names = listed(directory, &["--cached", "--others", "--exclude-standard"])?;
        for name in listed(directory, &["--deleted"])? {
            names.remove(&name);
        }
        Ok(Self {
            directory: directory.to_owned(),
            root,
            names,
        })
    }

    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        self.names.iter().map(String::as_str)
    }

    pub(super) fn is_link(&self, path: &str) -> bool {
        self.kind(path) == Some(FileType::Symlink)
    }

    /// Reads a file, or says why not. The path must have no `..`.
    pub(super) fn read(&self, path: &str) -> Result<(FileContent, Option<u64>)> {
        if !self.names.contains(path) {
            return Err(self.why_not(path));
        }
        let (directory, name) = self.parent(path)?;
        match self.kind(path) {
            Some(FileType::RegularFile) => {}
            Some(FileType::Symlink) => {
                let target = readlinkat(&directory, name, Vec::new()).map_err(failed)?;
                let target = target.to_string_lossy().into_owned();
                return Ok((FileContent::Link { target }, None));
            }
            Some(FileType::Directory) => return Err(is_other()),
            Some(_) => return Err(is_special()),
            None => return Err(is_missing()),
        }
        // A pipe would wait for somebody who writes, if the file has become one.
        let flags = inner(OFlags::NONBLOCK | OFlags::NOCTTY);
        let file = openat(&directory, name, flags, Mode::empty()).map_err(failed)?;
        let file = File::from(file);
        if !file.metadata()?.is_file() {
            return Err(is_special());
        }
        let (content, size) = read_open(&file)?;
        Ok((content, Some(size)))
    }

    /// Opens the directory of a file.
    fn parent<'a>(&self, path: &'a str) -> Result<(OwnedFd, &'a str)> {
        let mut parts: Vec<_> = path.split('/').collect();
        let name = parts.pop().unwrap_or_default();
        let mut directory = self.root.try_clone()?;
        for part in parts {
            let next = openat(&directory, part, inner(OFlags::DIRECTORY), Mode::empty());
            directory = next.map_err(|error| {
                let found = statat(&directory, part, AtFlags::SYMLINK_NOFOLLOW);
                match found.map(|found| FileType::from_raw_mode(found.st_mode)) {
                    Ok(FileType::Symlink) => Error(format!(
                        "because `{part}` in this path is a link, and links are not followed"
                    )),
                    _ => failed(error),
                }
            })?;
        }
        Ok((directory, name))
    }

    /// What is at this path, without following a link.
    fn kind(&self, path: &str) -> Option<FileType> {
        let (directory, name) = self.parent(path).ok()?;
        let found = statat(&directory, name, AtFlags::SYMLINK_NOFOLLOW).ok()?;
        Some(FileType::from_raw_mode(found.st_mode))
    }

    /// Why git does not name this path.
    fn why_not(&self, path: &str) -> Error {
        // Git cannot say anything about what is behind a link.
        if let Err(error) = self.parent(path) {
            return error;
        }
        let ignored = git(&self.directory, &["check-ignore", "--quiet", "--", path]);
        if ignored.is_ok_and(|output| output.status.success()) {
            return Error("because git ignores it".into());
        }
        let is_inside = |name: &&str| name.ends_with('/') && path.starts_with(*name);
        if self.names().any(|name| is_inside(&name)) {
            return is_other();
        }
        match self.kind(path) {
            None => is_missing(),
            Some(FileType::Directory) => {
                Error("because this directory has no files that git does not ignore".into())
            }
            Some(FileType::RegularFile | FileType::Symlink) => {
                Error("because git does not name it. Use its exact name".into())
            }
            Some(_) => is_special(),
        }
    }
}

/// How everything in the worktree is opened.
fn inner(more: OFlags) -> OFlags {
    OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | more
}

fn is_missing() -> Error {
    Error("because there is no such file or directory".into())
}

fn is_special() -> Error {
    Error("because it is no normal file".into())
}

fn is_other() -> Error {
    Error("because it belongs to another repository".into())
}

fn failed(error: Errno) -> Error {
    match error {
        Errno::NOENT | Errno::NOTDIR => is_missing(),
        // It has become a link since it was looked at.
        Errno::LOOP => Error("because it is a link, and links are not followed".into()),
        error => Error(format!("because of this problem: {error}")),
    }
}

fn listed(directory: &Path, args: &[&str]) -> Result<BTreeSet<String>> {
    let output = git(directory, &[&["ls-files", "-z"], args].concat())?;
    if !output.status.success() {
        let problem = String::from_utf8_lossy(&output.stderr);
        return Err(Error(format!("git ls-files failed: {}", problem.trim())));
    }
    let names = output.stdout.split(|byte| *byte == 0);
    let names = names.filter(|name| !name.is_empty());
    Ok(names
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect())
}

/// Runs git so that it writes nothing, and starts no program that the settings name.
fn git(directory: &Path, args: &[&str]) -> Result<Output> {
    let mut git = Command::new("git");
    git.arg("-C").arg(directory);
    git.args([
        "-c",
        "core.fsmonitor=false",
        "-c",
        "core.hooksPath=/dev/null",
    ]);
    git.args(args).env("GIT_OPTIONAL_LOCKS", "0");
    start::output(&mut git).map_err(|error| Error(format!("could not run git: {error}")))
}
