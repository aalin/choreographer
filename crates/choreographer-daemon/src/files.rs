//! Reads the files of the integration branch for clients. Everything comes from the objects of its
//! newest commit, and never from the working tree.

use crate::repository;
use crate::server::{Server, unknown};
use crate::store::StoredProject;
use crate::versions::batch;
use crate::worktree::{INTEGRATION, tip};
use crate::{Error, Result};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use choreographer_client::start;
use choreographer_core::files::{FileContent, FileKind, FileList, FileRead, ListedFile, NotShown};
use choreographer_core::image;
use choreographer_core::protocol::Reply;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use std::process::Command;

struct Limits {
    /// How many files a list has.
    files: usize,
    /// In bytes. Links have the limit of texts.
    text: u64,
    image: u64,
}

const LIMITS: Limits = Limits {
    files: 100_000,
    text: 1_000_000,
    image: image::MAX_BYTES,
};

/// Enough bytes to recognize the format of an image.
const START: u64 = 16;

impl Server {
    /// `known` is the commit of the list that the client already has.
    pub(crate) fn list_files(&self, path: &Path, known: Option<&str>) -> Result<Reply> {
        let list = list(&self.found(path)?.path, known, &LIMITS)?;
        Ok(Reply::Files(Box::new(list)))
    }

    pub(crate) fn read_file(&self, path: &Path, file: String) -> Result<Reply> {
        let read = read(&self.found(path)?.path, file, &LIMITS)?;
        Ok(Reply::File(Box::new(read)))
    }

    /// Like `State::locate`, but git runs without the state's lock.
    pub(crate) fn found(&self, path: &Path) -> Result<StoredProject> {
        let known = self.state().store.find_project(path)?;
        if let Some(project) = known {
            return Ok(project);
        }
        let root = repository::resolve(path).unwrap_or_else(|_| path.to_owned());
        let project = self.state().store.find_project(&root)?;
        project.ok_or_else(|| unknown(path))
    }
}

fn list(project: &Path, known: Option<&str>, limits: &Limits) -> Result<FileList> {
    let Some(commit) = tip(project, INTEGRATION)? else {
        return Ok(FileList::NoBranch);
    };
    if known == Some(&*commit) {
        return Ok(FileList::Unchanged);
    }
    let (files, left_out) = files_of(project, &commit, limits)?;
    Ok(FileList::Files {
        commit,
        files,
        left_out,
    })
}

/// All files of a commit.
pub(crate) fn all_of(project: &Path, commit: &str) -> Result<Vec<ListedFile>> {
    Ok(files_of(project, commit, &LIMITS)?.0)
}

/// The files of a commit, and how many are left out.
fn files_of(project: &Path, commit: &str, limits: &Limits) -> Result<(Vec<ListedFile>, usize)> {
    let output = ls_tree(project, &["-r", commit])?;
    let mut entries = entries(&output);
    let files = entries.by_ref().take(limits.files);
    let files = files
        .map(|entry| {
            entry.map(|entry| ListedFile {
                kind: entry.kind,
                path: entry.path,
            })
        })
        .collect::<Result<_>>()?;
    Ok((files, entries.count()))
}

fn read(project: &Path, path: String, limits: &Limits) -> Result<FileRead> {
    let commit = tip(project, INTEGRATION)?;
    let (content, size) = match &commit {
        Some(commit) => read_from(project, commit, &path, limits)?,
        None => (FileContent::Missing, None),
    };
    Ok(FileRead {
        path,
        commit,
        size,
        content,
    })
}

/// The content of a file in a commit, and its size.
pub(crate) fn read_of(
    project: &Path,
    commit: &str,
    path: &str,
) -> Result<(FileContent, Option<u64>)> {
    read_from(project, commit, path, &LIMITS)
}

fn read_from(
    project: &Path,
    commit: &str,
    path: &str,
    limits: &Limits,
) -> Result<(FileContent, Option<u64>)> {
    let entry = find(project, commit, path)?;
    let size = entry.as_ref().and_then(|entry| entry.size);
    let content = match entry {
        Some(entry) => content(project, entry, limits)?,
        None => FileContent::Missing,
    };
    Ok((content, size))
}

/// Reads a normal file that is open, without showing images. The size is the one it has now.
pub(crate) fn read_open(file: &File) -> Result<(FileContent, u64)> {
    let size = file.metadata()?.len();
    let mut bytes = Vec::new();
    if size <= LIMITS.text {
        // It can grow meanwhile.
        file.take(LIMITS.text + 1).read_to_end(&mut bytes)?;
    }
    let size = size.max(bytes.len() as u64);
    let content = match size > LIMITS.text {
        true => FileContent::NotShown {
            reason: NotShown::TooLarge,
        },
        false => show(bytes, None, &LIMITS),
    };
    Ok((content, size))
}

/// Finds the entry with exactly this path. Folders are none.
fn find(project: &Path, commit: &str, path: &str) -> Result<Option<Entry>> {
    // Git fails for some of these, and no tree has them.
    let is_normal = |part: &str| !matches!(part, "" | "." | "..") && !part.contains('\0');
    if !path.split('/').all(is_normal) {
        return Ok(None);
    }
    // The list has this character for bytes that are no UTF-8, so git may not know the path.
    let output = match path.contains(char::REPLACEMENT_CHARACTER) {
        true => ls_tree(project, &["-r", "-l", commit])?,
        false => ls_tree(project, &["-l", commit, "--", path])?,
    };
    // Git also answers with a submodule for a path inside of it.
    entries(&output)
        .find(|entry| entry.as_ref().map_or(true, |entry| entry.path == path))
        .transpose()
}

fn content(project: &Path, entry: Entry, limits: &Limits) -> Result<FileContent> {
    if entry.kind == FileKind::Submodule {
        return Ok(FileContent::Submodule {
            commit: entry.object,
        });
    }
    let missing = || Error(format!("git could not read the content of {}", entry.path));
    let size = entry.size.ok_or_else(missing)?;
    let too_large = FileContent::NotShown {
        reason: NotShown::TooLarge,
    };
    let is_link = entry.kind == FileKind::Link;
    let most = match is_link {
        true => limits.text,
        false => limits.text.max(limits.image),
    };
    if size > most {
        return Ok(too_large);
    }
    let mut found = None;
    batch(
        project,
        "--batch",
        vec![entry.object.clone()],
        |_, size, output| {
            let size = size as u64;
            let mut bytes = Vec::new();
            output.take(size.min(START)).read_to_end(&mut bytes)?;
            let format = image::format(&bytes).filter(|_| !is_link && size <= limits.image);
            let mut rest = output.take(size - bytes.len() as u64);
            if format.is_none() && size > limits.text {
                io::copy(&mut rest, &mut io::sink())?;
                found = Some(too_large.clone());
            } else {
                rest.read_to_end(&mut bytes)?;
                if bytes.len() as u64 != size {
                    return Err(Error("git ended in the middle of a file".into()));
                }
                found = Some(match is_link {
                    true => FileContent::Link {
                        target: String::from_utf8_lossy(&bytes).into_owned(),
                    },
                    false => show(bytes, format, limits),
                });
            }
            // A line break follows.
            output.read_exact(&mut [0])?;
            Ok(())
        },
    )?;
    found.ok_or_else(missing)
}

fn show(bytes: Vec<u8>, format: Option<&str>, limits: &Limits) -> FileContent {
    // An image always has bytes that no text has.
    let is_text = bytes.len() as u64 <= limits.text && !bytes.contains(&0);
    let bytes = match is_text.then(|| String::from_utf8(bytes.clone())) {
        Some(Ok(text)) => return FileContent::Text { text },
        _ => bytes,
    };
    match format {
        Some(format) => FileContent::Image {
            format: format.to_owned(),
            data: BASE64_STANDARD.encode(bytes),
        },
        None => FileContent::NotShown {
            reason: NotShown::Binary,
        },
    }
}

/// A file, link or submodule in the output of [`ls_tree`].
struct Entry {
    path: String,
    kind: FileKind,
    /// How git names the content.
    object: String,
    /// Only with `-l`, and not of a submodule.
    size: Option<u64>,
}

fn entries(output: &[u8]) -> impl Iterator<Item = Result<Entry>> {
    let lines = output.split(|byte| *byte == 0);
    let lines = lines.filter(|line| !line.is_empty());
    lines.filter_map(|line| parse(line).transpose())
}

/// Reads "<mode> <type> <object> <size>\t<path>", where the size is optional. A folder is nothing.
fn parse(line: &[u8]) -> Result<Option<Entry>> {
    let line = String::from_utf8_lossy(line);
    let unknown = || Error(format!("git ls-tree has answered {line:?}"));
    let (about, path) = line.split_once('\t').ok_or_else(unknown)?;
    let mut about = about.split_whitespace();
    let (Some(mode), Some(kind), Some(object)) = (about.next(), about.next(), about.next()) else {
        return Err(unknown());
    };
    let kind = match (kind, mode) {
        ("tree", _) => return Ok(None),
        ("commit", _) => FileKind::Submodule,
        (_, "120000") => FileKind::Link,
        _ => FileKind::File,
    };
    Ok(Some(Entry {
        path: path.to_owned(),
        kind,
        object: object.to_owned(),
        size: about.next().and_then(|size| size.parse().ok()),
    }))
}

/// Unlike `repository::git`, this keeps every byte.
fn ls_tree(project: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let mut git = Command::new("git");
    git.arg("-C").arg(project);
    // On macOS, git would change the accents in a path that it gets.
    git.args(["-c", "core.precomposeunicode=false", "--literal-pathspecs"]);
    git.args(["ls-tree", "-z", "--full-tree"]).args(args);
    let output =
        start::output(&mut git).map_err(|error| Error(format!("could not run git: {error}")))?;
    if !output.status.success() {
        let problem = String::from_utf8_lossy(&output.stderr);
        return Err(Error(format!("git ls-tree failed: {}", problem.trim_end())));
    }
    Ok(output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository::git;
    use crate::repository::tests::{repository, run_git};
    use std::ffi::OsStr;
    use std::fs;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::symlink;

    const SMALL: Limits = Limits {
        files: 100,
        text: 20,
        image: 40,
    };

    /// Commits everything and moves the branch there.
    fn integrate(project: &Path) -> String {
        run_git(project, &["add", "--all"]);
        commit_index(project)
    }

    fn commit_index(project: &Path) -> String {
        run_git(project, &["commit", "--quiet", "--message", "change"]);
        run_git(project, &["branch", "--force", INTEGRATION]);
        tip(project, INTEGRATION).unwrap().unwrap()
    }

    /// Adds a file with a name that the file system may refuse or change.
    fn add_to_index(project: &Path, mode: &str, object: &str, path: &[u8]) {
        let mut about = format!("{mode},{object},").into_bytes();
        about.extend(path);
        let mut git = Command::new("git");
        git.arg("-C").arg(project);
        git.args(["-c", "core.precomposeunicode=false", "update-index"]);
        git.args(["--add", "--cacheinfo"]);
        let output = start::output(git.arg(OsStr::from_bytes(&about))).unwrap();
        assert!(output.status.success(), "{output:?}");
    }

    fn content_of(project: &Path, path: &str) -> FileContent {
        read(project, path.into(), &SMALL).unwrap().content
    }

    fn text(text: &str) -> FileContent {
        FileContent::Text { text: text.into() }
    }

    #[test]
    fn files_are_listed_and_read_as_they_are_in_the_newest_commit() {
        let temp = tempfile::tempdir().unwrap();
        let project = &temp.path().join("project");
        fs::create_dir(project).unwrap();
        fs::write(temp.path().join("secret"), "secret").unwrap();
        repository(project);
        let write = |name: &str, bytes: &[u8]| fs::write(project.join(name), bytes).unwrap();
        let image = |size| {
            let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
            bytes.resize(size, 0);
            bytes
        };
        fs::create_dir(project.join("src")).unwrap();
        write("src/a.rs", b"fn a() {}\r\n\n ");
        write("empty", b"");
        write("full.txt", &[b'x'; 20]);
        write("long.txt", &[b'x'; 21]);
        write("huge.txt", &[b'x'; 41]);
        write("full.png", &image(40));
        write("huge.png", &image(41));
        write("zero", b"a\0b");
        write("latin", b"caf\xe9");
        symlink("../secret", project.join("link")).unwrap();
        run_git(project, &["add", "--all"]);
        let module = git(project, &["rev-parse", "HEAD"]).unwrap().unwrap();
        add_to_index(project, "160000", &module, b"module");
        let commit = commit_index(project);
        write("uncommitted", b"new");
        write("src/a.rs", b"changed");

        let FileList::Files {
            commit: listed,
            files,
            left_out,
        } = list(project, None, &SMALL).unwrap()
        else {
            panic!("no list");
        };
        assert_eq!((&listed, left_out), (&commit, 0));
        let found: Vec<_> = files.iter().map(|file| (&*file.path, file.kind)).collect();
        let expected = [
            ("empty", FileKind::File),
            ("full.png", FileKind::File),
            ("full.txt", FileKind::File),
            ("huge.png", FileKind::File),
            ("huge.txt", FileKind::File),
            ("latin", FileKind::File),
            ("link", FileKind::Link),
            ("long.txt", FileKind::File),
            ("module", FileKind::Submodule),
            ("src/a.rs", FileKind::File),
            ("zero", FileKind::File),
        ];
        assert_eq!(found, expected);
        let few = Limits { files: 3, ..SMALL };
        let FileList::Files {
            files, left_out, ..
        } = list(project, None, &few).unwrap()
        else {
            panic!("no list");
        };
        assert_eq!((files.len(), left_out), (3, 8));

        let not_shown = |reason| FileContent::NotShown { reason };
        let picture = FileContent::Image {
            format: "png".into(),
            data: BASE64_STANDARD.encode(image(40)),
        };
        let link = FileContent::Link {
            target: "../secret".into(),
        };
        let module = FileContent::Submodule { commit: module };
        for (path, size, content) in [
            ("src/a.rs", Some(13), text("fn a() {}\r\n\n ")),
            ("empty", Some(0), text("")),
            ("full.txt", Some(20), text(&"x".repeat(20))),
            ("long.txt", Some(21), not_shown(NotShown::TooLarge)),
            ("huge.txt", Some(41), not_shown(NotShown::TooLarge)),
            ("full.png", Some(40), picture),
            ("huge.png", Some(41), not_shown(NotShown::TooLarge)),
            ("zero", Some(3), not_shown(NotShown::Binary)),
            ("latin", Some(4), not_shown(NotShown::Binary)),
            ("link", Some(9), link),
            ("module", None, module),
            ("uncommitted", None, FileContent::Missing),
        ] {
            let expected = FileRead {
                path: path.into(),
                commit: Some(commit.clone()),
                size,
                content,
            };
            assert_eq!(read(project, path.into(), &SMALL).unwrap(), expected);
        }
    }

    #[test]
    fn a_path_only_finds_the_file_with_exactly_this_name() {
        let temp = tempfile::tempdir().unwrap();
        let project = &temp.path().canonicalize().unwrap();
        repository(project);
        fs::create_dir(project.join("src")).unwrap();
        fs::write(project.join("src/a.rs"), "a").unwrap();
        run_git(project, &["add", "--all"]);
        let object = git(project, &["rev-parse", ":src/a.rs"]).unwrap().unwrap();
        let head = git(project, &["rev-parse", "HEAD"]).unwrap().unwrap();
        add_to_index(project, "160000", &head, b"module");
        let names = [
            "with space ",
            "\"quotes\" 'too'",
            "line\nbreak",
            "tab\there",
            "*",
            ":(glob)**",
            "--name-only",
            "HEAD",
            "back\\slash",
            "e\u{301}",
            "\u{e9}",
        ];
        for name in names {
            add_to_index(project, "100644", &object, name.as_bytes());
        }
        add_to_index(project, "100644", &object, b"latin \xe9");
        commit_index(project);

        for name in names.into_iter().chain(["latin \u{fffd}", "src/a.rs"]) {
            assert_eq!(content_of(project, name), text("a"), "{name:?}");
        }
        let absolute = project.join("src/a.rs");
        for path in [
            "",
            ".",
            "/",
            "src",
            "src/",
            "src/*",
            "src//a.rs",
            "./src/a.rs",
            "src/../src/a.rs",
            "src/a.rs/",
            "src/a.rs/more",
            "SRC/A.RS",
            "../x",
            "/etc/passwd",
            absolute.to_str().unwrap(),
            "HEAD:src/a.rs",
            ":/",
            "-r",
            "a\0b",
            "module/file",
            ".git/config",
        ] {
            assert_eq!(content_of(project, path), FileContent::Missing, "{path:?}");
        }
    }

    #[test]
    fn a_missing_branch_and_a_known_commit_need_no_list() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path();
        repository(project);
        fs::write(project.join("a"), "a").unwrap();
        assert_eq!(list(project, None, &SMALL).unwrap(), FileList::NoBranch);
        let nothing = read(project, "a".into(), &SMALL).unwrap();
        assert_eq!(nothing.commit, None);
        assert_eq!(nothing.content, FileContent::Missing);

        let first = integrate(project);
        let again = list(project, Some(&first), &SMALL).unwrap();
        assert_eq!(again, FileList::Unchanged);
        fs::write(project.join("b"), "b").unwrap();
        let second = integrate(project);
        let changed = list(project, Some(&first), &SMALL).unwrap();
        assert!(matches!(changed, FileList::Files { commit, files, .. }
            if commit == second && files.len() == 2));
    }
}
