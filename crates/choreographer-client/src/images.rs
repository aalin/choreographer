//! Image files on their way from the user to the daemon. The client copies them at once, because
//! the files of screenshots can disappear soon. The daemon makes its own copy later.

use crate::Paths;
use choreographer_core::image::{MAX_BYTES, NewImage, clean_name, format};
use choreographer_core::project::ProjectId;
use rustix::process::{Pid, test_kill_process};
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

/// A message that was sent just before its client ended may still need its images.
const GRACE: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// There is no file, or it cannot be read.
    Unreadable,
    NoImage,
    TooLarge,
    /// It was an image that an agent opened, and is not kept any more.
    Gone,
}

impl Problem {
    /// What is wrong with the file of this name, and what to do.
    pub fn explain(self, name: &str) -> String {
        match self {
            Self::Unreadable => format!("{name} cannot be read. Save it again and add it then"),
            Self::NoImage => {
                format!("{name} is no PNG, JPEG, GIF or WebP. Save it as one of them first")
            }
            Self::Gone => format!("{name} is no longer available"),
            Self::TooLarge => format!(
                "{name} is larger than {} MB. Make it smaller first",
                MAX_BYTES / 1024 / 1024
            ),
        }
    }
}

/// Where the daemon keeps the images of a project.
pub fn directory(paths: &Paths, project: ProjectId) -> PathBuf {
    paths.images().join(project.0.to_string())
}

/// Where the daemon keeps the images that agents opened in a project.
pub fn seen_directory(paths: &Paths, project: ProjectId) -> PathBuf {
    paths.seen_images().join(project.0.to_string())
}

/// Reads an image that an agent opened in this project. `file` can come from anywhere, because only
/// the names that the daemon gives are accepted.
pub fn read_seen(paths: &Paths, project: ProjectId, file: &str) -> Result<Content, Problem> {
    let is_name = file.split_once('.').is_some_and(|(hash, ending)| {
        hash.len() == 64
            && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
            && ["png", "jpg", "gif", "webp"].contains(&ending)
    });
    let path = seen_directory(paths, project).join(file);
    if !is_name || !path.exists() {
        return Err(Problem::Gone);
    }
    read(&path)
}

/// The content of an image, and the ending for its format.
pub type Content = (Vec<u8>, &'static str);

/// Reads an image file and checks it.
pub fn read(path: &Path) -> Result<Content, Problem> {
    let unreadable = |_| Problem::Unreadable;
    // Opening a pipe would wait for somebody who writes to it.
    if !fs::metadata(path).map_err(unreadable)?.is_file() {
        return Err(Problem::Unreadable);
    }
    let file = fs::File::open(path).map_err(unreadable)?;
    let mut bytes = Vec::new();
    // One byte more shows that there is too much, also if the file grows meanwhile.
    let mut limited = file.take(MAX_BYTES + 1);
    limited.read_to_end(&mut bytes).map_err(unreadable)?;
    check(bytes)
}

pub fn check(bytes: Vec<u8>) -> Result<Content, Problem> {
    let ending = format(&bytes).ok_or(Problem::NoImage)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(Problem::TooLarge);
    }
    Ok((bytes, ending))
}

/// Writes a file that only the user can read. It appears under its name when it is complete.
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let directory = path.parent().expect("the file is in a directory");
    let mut builder = DirBuilder::new();
    builder.recursive(true).mode(0o700).create(directory)?;
    let new = path.with_extension("new");
    let mut options = OpenOptions::new();
    let options = options.create(true).truncate(true).write(true).mode(0o600);
    options.open(&new)?.write_all(bytes)?;
    fs::rename(new, path)
}

/// The copies of one client.
pub struct Drafts {
    directory: PathBuf,
    next: AtomicU64,
}

impl Drafts {
    pub fn new(paths: &Paths) -> Self {
        let directory = paths.drafts().join(std::process::id().to_string());
        Self {
            directory,
            next: AtomicU64::new(1),
        }
    }

    /// Copies an image. `name` is what the user sees.
    pub fn add(&self, (bytes, ending): &Content, name: &str) -> io::Result<Draft> {
        let number = self.next.fetch_add(1, Ordering::Relaxed);
        let path = self.directory.join(format!("{number}.{ending}"));
        write(&path, bytes)?;
        Ok(Draft::new(path, name))
    }
}

impl Drop for Drafts {
    fn drop(&mut self) {
        // It stays if there is still something in it, and the daemon removes it later.
        let _ = fs::remove_dir(&self.directory);
    }
}

/// An image that the user has added but not sent. Its file is removed with the last clone.
#[derive(Debug, Clone)]
pub struct Draft(Arc<Copy>);

#[derive(Debug)]
struct Copy {
    path: PathBuf,
    name: String,
    is_kept: AtomicBool,
}

impl PartialEq for Draft {
    fn eq(&self, other: &Self) -> bool {
        self.0.path == other.0.path
    }
}

impl Eq for Draft {}

impl Draft {
    pub fn new(path: PathBuf, name: &str) -> Self {
        Self(Arc::new(Copy {
            path,
            name: clean_name(name),
            is_kept: AtomicBool::new(false),
        }))
    }

    pub fn name(&self) -> &str {
        &self.0.name
    }

    /// Where the copy is. No other draft of this client ever has the same path.
    pub fn path(&self) -> &Path {
        &self.0.path
    }

    /// Leaves the file to the daemon, which may not have copied it yet when this client ends.
    pub fn keep(&self) {
        self.0.is_kept.store(true, Ordering::Relaxed);
    }

    pub fn to_send(&self) -> NewImage {
        NewImage {
            path: self.0.path.clone(),
            name: self.0.name.clone(),
        }
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        if !*self.is_kept.get_mut() {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Removes what clients left behind that do not run any more.
pub fn remove_old_drafts(paths: &Paths) -> io::Result<()> {
    let directories = match fs::read_dir(paths.drafts()) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        directories => directories?,
    };
    for directory in directories {
        let directory = directory?;
        let name = directory.file_name();
        let pid = name.to_str().and_then(|name| name.parse().ok());
        let runs = pid
            .and_then(Pid::from_raw)
            .is_some_and(|pid| test_kill_process(pid).is_ok());
        let age = directory.metadata()?.modified()?.elapsed();
        if !runs && age.is_ok_and(|age| age > GRACE) {
            fs::remove_dir_all(directory.path())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_outlives_its_original_and_goes_with_its_last_clone() {
        let temp = tempfile::tempdir().unwrap();
        let paths = Paths::in_directory(temp.path().join("home")).unwrap();
        let original = temp.path().join("shot.txt");
        fs::write(&original, b"GIF89a...").unwrap();
        let drafts = Drafts::new(&paths);
        let draft = drafts.add(&read(&original).unwrap(), "shot.txt").unwrap();
        fs::remove_file(&original).unwrap();
        let copy = draft.to_send().path;
        assert!(copy.ends_with("1.gif"), "{copy:?}");
        let clone = draft.clone();
        drop(draft);
        assert_eq!(fs::read(&copy).unwrap(), b"GIF89a...");
        drop(clone);
        drop(drafts);
        assert!(!copy.parent().unwrap().exists());
    }

    #[test]
    fn other_files_are_refused() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("a.png");
        assert_eq!(read(&file), Err(Problem::Unreadable));
        assert_eq!(read(temp.path()), Err(Problem::Unreadable));
        fs::write(&file, "a text").unwrap();
        assert_eq!(read(&file), Err(Problem::NoImage));
        let mut large = b"GIF89a".to_vec();
        large.resize(MAX_BYTES as usize + 1, 0);
        fs::write(&file, large).unwrap();
        assert_eq!(read(&file), Err(Problem::TooLarge));
    }
}
