//! Which files work has changed, and how.

use super::{Answer, Now, Work, is_moving, short, too_slow};
use crate::server::Server;
use crate::snapshot::Changed;
use crate::so_far::PATIENCE;
use crate::store::StoredProject;
use crate::{Error, Result, text};
use choreographer_core::activity::ChangeKind;
use choreographer_core::assignment::AssignmentId;
use std::fmt::Write;
use std::time::Instant;

/// How many characters of a path are shown in a sentence.
const PATH: usize = 300;

impl Server {
    /// The list of the changed files, or the diffs of some of them.
    pub(super) fn read_changes(
        &self,
        project: &StoredProject,
        id: AssignmentId,
        wanted: &[String],
    ) -> Result<Answer> {
        let work = self.state().work(project, id)?;
        let source = match &work.now {
            Now::At(source) => source.clone(),
            Now::Moving => return Err(is_moving(id)),
            Now::Nothing => {
                return Ok(Answer {
                    head: work.name(),
                    body: "It has changed no files.".into(),
                });
            }
        };
        let now = self.files_of(project, id, source)?;
        let started = Instant::now();
        let gives_up = || started.elapsed() > PATIENCE;
        let (base, merges) = (&*now.source.base, now.source.merges.as_deref());
        let changed = now.snapshots.changed(base, merges, &now.files, &gives_up)?;
        let changed = changed.ok_or_else(too_slow)?;

        let mut head = format!(
            "{}\nVersion: {}\n",
            work.name(),
            work.version(base, now.commit.as_deref())
        );
        if now.commit.is_none() {
            let name = now.snapshots.name(&now.files);
            writeln!(
                head,
                "State of the files: {name}. If this differs in another part, they have changed \
                 since, so begin again."
            )
            .expect("a text takes everything");
        }
        if merges.is_some() {
            head.push_str(
                "This work is a merge, so only what differs from git's own result is shown.\n",
            );
        }
        head.push_str(&self.checks_in_short(project, &work, Some(&now))?);
        if wanted.is_empty() {
            let body = list(&changed);
            return Ok(Answer { head, body });
        }

        let (mut paths, mut notes) = (Vec::new(), String::new());
        for path in wanted {
            let path = path.trim_start_matches("./").trim_end_matches('/');
            let inside = |file: &Changed| {
                let rest = file.path.strip_prefix(path);
                rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            };
            if !path.is_empty() && changed.iter().any(inside) {
                paths.push(path.to_owned());
            } else {
                let path = short(path, PATH);
                writeln!(notes, "Not changed by this work: {path}")
                    .expect("a text takes everything");
            }
        }
        if paths.is_empty() {
            return Err(Error(format!(
                "{notes}Call read_changes without files for the list of the changed files"
            )));
        }
        let snapshots = &now.snapshots;
        let diff = snapshots.diff_of(base, merges, &now.files, &paths, &gives_up)?;
        let diff = text::clean(&diff.ok_or_else(too_slow)?);
        Ok(Answer {
            head,
            body: format!("{notes}{diff}"),
        })
    }
}

fn list(changed: &[Changed]) -> String {
    if changed.is_empty() {
        return "It has changed no files.".into();
    }
    let lines = changed.iter().filter_map(|file| file.lines);
    let (added, removed) = lines.fold((0, 0), |all, file| (all.0 + file.0, all.1 + file.1));
    let mut result = format!(
        "Changed files: {}, with {added} lines added and {removed} removed. Pass some of them as \
         files to read their diffs.\n\n",
        changed.len()
    );
    for file in changed {
        let kind = match file.kind {
            ChangeKind::Added => "added",
            ChangeKind::Deleted => "deleted",
            _ => "changed",
        };
        let lines = match file.lines {
            Some((added, removed)) => format!("+{added} -{removed}"),
            None => "binary or large".into(),
        };
        // A name can have everything, also line breaks.
        let path = text::clean(&file.path).replace('\n', " ");
        writeln!(result, "{kind} {path} ({lines})").expect("a text takes everything");
    }
    result
}

impl Work {
    /// The first line of what is said about the checks, if there are no results.
    pub(super) fn no_checks(&self) -> &'static str {
        match self.has_checks {
            true => "The project's checks have not run for this work yet.",
            false => "The project has no checks in choreographer.toml.",
        }
    }
}
