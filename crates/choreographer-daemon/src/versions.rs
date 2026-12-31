//! Complete files for a review: as they were before the work, and as they are after it.

use crate::server::Server;
use crate::worktree::{Blobs, changed_blobs};
use crate::{Error, Result};
use choreographer_client::start;
use choreographer_core::assignment::{AssignmentId, FileVersions, Versions};
use choreographer_core::protocol::Reply;
use std::collections::{BTreeMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use tracing::warn;

/// In bytes, for one version of a file and for everything together.
struct Limits {
    file: usize,
    all: usize,
}

const LIMITS: Limits = Limits {
    file: 1_000_000,
    all: 10_000_000,
};

impl Server {
    /// Reads files without the state's lock. The review is complete without them, so a problem is
    /// no error for the user.
    pub(crate) fn versions(
        &self,
        assignment: AssignmentId,
        commit: String,
        files: &[String],
    ) -> Result<Reply> {
        let (project, base, newest) = {
            let state = self.state();
            let work = state.store.assignment(assignment)?;
            let project = state.store.project(work.project)?;
            (project.path, work.base, work.commit)
        };
        // Work that has changed in the meantime gets another review.
        let base = base.filter(|_| newest.as_ref() == Some(&commit));
        let read = base.map(|base| read(&project, &base, &commit, files, &LIMITS));
        let (files, left_out) = read
            .unwrap_or_else(|| Ok(Default::default()))
            .unwrap_or_else(|error| {
                warn!(%error, assignment = assignment.0, "could not read the files of a review");
                Default::default()
            });
        Ok(Reply::Versions(Box::new(Versions {
            assignment,
            commit,
            files,
            left_out,
        })))
    }
}

/// Returns the files, and the names of those that are too large or no text.
fn read(
    project: &Path,
    base: &str,
    commit: &str,
    files: &[String],
    limits: &Limits,
) -> Result<(Vec<FileVersions>, Vec<String>)> {
    let wanted: HashSet<_> = files.iter().collect();
    let mut changed = changed_blobs(project, base, commit)?;
    changed.retain(|file| wanted.contains(&file.path));
    let names = |files: &[Blobs]| -> Vec<String> {
        let names = files.iter().flat_map(|file| [&file.old, &file.new]);
        names.cloned().collect()
    };
    let mut sizes = BTreeMap::new();
    batch(
        project,
        "--batch-check",
        names(&changed),
        |name, size, _| {
            sizes.insert(name.to_owned(), size);
            Ok(())
        },
    )?;
    let mut left_out = Vec::new();
    let mut total = 0;
    changed.retain(|file| {
        let sizes = [&file.old, &file.new].map(|name| sizes.get(name).copied().unwrap_or(0));
        let sum = sizes[0] + sizes[1];
        let fits = sizes.iter().all(|size| *size <= limits.file) && total + sum <= limits.all;
        if fits {
            total += sum;
        } else {
            left_out.push(file.path.clone());
        }
        fits
    });
    // Nothing for a content that is no text.
    let mut contents = BTreeMap::new();
    batch(project, "--batch", names(&changed), |name, size, output| {
        // A line break follows.
        let mut content = vec![0; size + 1];
        output.read_exact(&mut content)?;
        content.pop();
        let text = String::from_utf8(content).ok();
        contents.insert(name.to_owned(), text.filter(|text| !text.contains('\0')));
        Ok(())
    })?;
    let mut found = Vec::new();
    for file in changed {
        let [old, new] = [&file.old, &file.new].map(|name| contents.get(name).cloned());
        if old == Some(None) || new == Some(None) {
            left_out.push(file.path);
            continue;
        }
        found.push(FileVersions {
            path: file.path,
            old: old.flatten(),
            new: new.flatten(),
        });
    }
    Ok((found, left_out))
}

/// Asks git about contents, and calls `handle` with the name and size of each that exists.
pub(crate) fn batch(
    project: &Path,
    kind: &str,
    names: Vec<String>,
    mut handle: impl FnMut(&str, usize, &mut dyn Read) -> Result<()>,
) -> Result<()> {
    if names.is_empty() {
        return Ok(());
    }
    let mut git = Command::new("git");
    git.arg("-C").arg(project).args(["cat-file", kind]);
    git.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = start::spawn(&mut git)?;
    let mut input = child.stdin.take().expect("stdin is piped");
    let output = child.stdout.take().expect("stdout is piped");
    // Git answers before it has read everything, so both have to happen at the same time.
    thread::spawn(move || input.write_all((names.join("\n") + "\n").as_bytes()));
    let mut output = BufReader::new(output);
    let mut read = || -> Result<()> {
        let mut line = String::new();
        while output.read_line(&mut line)? > 0 {
            // Otherwise it says that this content is missing.
            if let [name, "blob", size] = line.split_whitespace().collect::<Vec<_>>()[..] {
                let size = size
                    .parse()
                    .map_err(|_| Error(format!("git cat-file has answered {line:?}")))?;
                handle(name, size, &mut output)?;
            }
            line.clear();
        }
        Ok(())
    };
    let result = read();
    // It ends by itself when nobody reads its output.
    drop(output);
    child.wait()?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository::git;
    use crate::repository::tests::run_git;
    use std::fs;

    fn commit(project: &Path) -> String {
        run_git(project, &["add", "--all"]);
        run_git(project, &["commit", "--quiet", "--message", "change"]);
        git(project, &["rev-parse", "HEAD"]).unwrap().unwrap()
    }

    #[test]
    fn both_versions_of_a_file_are_read_if_it_is_a_text_of_normal_size() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path();
        run_git(project, &["init", "--quiet", "--initial-branch=main"]);
        run_git(project, &["config", "user.name", "Test"]);
        run_git(project, &["config", "user.email", "test@example.invalid"]);
        let write = |name: &str, text: &str| fs::write(project.join(name), text).unwrap();
        let long = "fn same() {}\n".repeat(5);
        write("a.rs", "fn a() {}\n");
        write("gone.rs", "fn gone() {}\n");
        write("before.rs", &long);
        write("large.rs", "");
        write("data.rs", "");
        write("other.md", "");
        let base = commit(project);
        write("a.rs", "fn b() {}\n\n");
        write("new.rs", "fn new() {}");
        fs::remove_file(project.join("gone.rs")).unwrap();
        fs::rename(project.join("before.rs"), project.join("after.rs")).unwrap();
        write("after.rs", &format!("{long}fn more() {{}}\n"));
        write("large.rs", &"x".repeat(200));
        write("data.rs", "a\0b");
        write("other.md", "text");
        let changed = commit(project);
        let limits = Limits {
            file: 100,
            all: 1000,
        };
        let names = [
            "a.rs", "after.rs", "data.rs", "gone.rs", "large.rs", "new.rs",
        ];
        let names = names.map(str::to_owned);
        let (files, left_out) = read(project, &base, &changed, &names, &limits).unwrap();
        let files: Vec<_> = files
            .iter()
            .map(|file| (&*file.path, file.old.as_deref(), file.new.as_deref()))
            .collect();
        let more = format!("{long}fn more() {{}}\n");
        let expected = [
            ("a.rs", Some("fn a() {}\n"), Some("fn b() {}\n\n")),
            ("after.rs", Some(&*long), Some(&*more)),
            ("gone.rs", Some("fn gone() {}\n"), None),
            ("new.rs", None, Some("fn new() {}")),
        ];
        assert_eq!(files, expected);
        assert_eq!(left_out, ["large.rs", "data.rs"]);

        // Together, only the first ones fit.
        let limits = Limits { file: 100, all: 40 };
        let (files, left_out) = read(project, &base, &changed, &names, &limits).unwrap();
        assert_eq!((files.len(), left_out.len()), (2, 4));

        // Of a merge, git shows the difference to its own result, and does not keep that.
        run_git(project, &["checkout", "--quiet", "-b", "side", &base]);
        write("a.rs", "fn c() {}\n");
        commit(project);
        let args = ["merge", "--quiet", "--strategy=ours", "main"];
        run_git(project, &args);
        write("a.rs", "fn d() {}\n");
        run_git(project, &["add", "--all"]);
        let args = ["commit", "--quiet", "--amend", "--no-edit"];
        run_git(project, &args);
        let merge = git(project, &["rev-parse", "HEAD"]).unwrap().unwrap();
        let (files, _) = read(project, &base, &merge, &names[..1], &LIMITS).unwrap();
        assert_eq!(files.len(), 1);
        let file = &files[0];
        assert_eq!(
            (&file.old, file.new.as_deref()),
            (&None, Some("fn d() {}\n"))
        );
    }
}
