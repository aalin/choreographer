//! The program of this daemon, which it also starts for agents. An installation puts another
//! version at the path that the daemon was started from, and that one could not talk to this
//! daemon. So it keeps a copy. See "Processes" in `docs/quirks.md`.

use choreographer_client::Paths;
use std::fs::{self, DirBuilder, Permissions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use tracing::warn;

/// The copy, once this daemon has made it.
static KEPT: OnceLock<PathBuf> = OnceLock::new();

/// Keeps the program of this process. Call it while holding the lock of the daemon and before any
/// agent starts, because it replaces the copy of an earlier daemon.
pub(crate) fn keep(paths: &Paths) {
    match std::env::current_exe().and_then(|us| copy(&us, &paths.program())) {
        Ok(()) => {
            let _ = KEPT.set(paths.program());
        }
        Err(error) => warn!(
            %error,
            "could not keep a copy of this program, so agents fail if another version is installed"
        ),
    }
}

/// What to start for agents: the copy, or without one the path that we were started from.
pub(crate) fn program() -> io::Result<PathBuf> {
    KEPT.get().cloned().map_or_else(std::env::current_exe, Ok)
}

/// Not a hard link, because that would change with a file that is overwritten in place.
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    // A daemon that was started from the copy keeps it. macOS would check a new one again.
    if is_same_file(from, to) {
        return Ok(());
    }
    if let Some(directory) = to.parent() {
        let mut builder = DirBuilder::new();
        builder.recursive(true).mode(0o700).create(directory)?;
    }
    // Replaced in one step, because `from` can be the earlier copy itself.
    let new = to.with_extension("new");
    let copied = remove(&new)
        .and_then(|()| fs::copy(from, &new))
        .and_then(|_| fs::set_permissions(&new, Permissions::from_mode(0o500)))
        .and_then(|()| fs::rename(&new, to));
    if copied.is_err() {
        // A part of it would only fill the disk.
        let _ = remove(&new);
    }
    copied
}

fn is_same_file(one: &Path, other: &Path) -> bool {
    let id = |path| fs::metadata(path).map(|file| (file.dev(), file.ino()));
    matches!((id(one), id(other)), (Ok(one), Ok(other)) if one == other)
}

fn remove(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_copy_stays_when_the_program_is_replaced() {
        let temp = tempfile::tempdir().unwrap();
        let installed = temp.path().join("installed");
        let kept = temp.path().join("program/choreographer");
        fs::write(&installed, "old").unwrap();
        copy(&installed, &kept).unwrap();
        fs::write(&installed, "new").unwrap();
        assert_eq!(fs::read_to_string(&kept).unwrap(), "old");
        let mode = fs::metadata(&kept).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o500);

        // The next daemon can be started from the copy, or from the new program.
        let before = fs::metadata(&kept).unwrap().ino();
        copy(&kept, &kept).unwrap();
        assert_eq!(fs::read_to_string(&kept).unwrap(), "old");
        assert_eq!(fs::metadata(&kept).unwrap().ino(), before);
        copy(&installed, &kept).unwrap();
        assert_eq!(fs::read_to_string(&kept).unwrap(), "new");
        assert_eq!(
            fs::read_dir(temp.path().join("program")).unwrap().count(),
            1
        );
    }

    #[test]
    fn without_a_copy_the_path_is_our_own() {
        let temp = tempfile::tempdir().unwrap();
        let paths = Paths::in_directory(temp.path().join("home")).unwrap();
        paths.create().unwrap();
        // A file is where the directory should be.
        fs::write(paths.program().parent().unwrap(), "").unwrap();
        keep(&paths);
        assert_eq!(program().unwrap(), std::env::current_exe().unwrap());
    }
}
