//! Shows a client what unfinished work has changed so far, in the form of a review.
//!
//! A thread does this for each client that looks, and it ends when the client looks away. Without
//! one, nothing is compared.

use crate::server::{Server, State};
use crate::snapshot::{Snapshot, Snapshots};
use crate::store::{Owner, StoredAssignment};
use crate::supervise::Changes;
use crate::worktree::work_branch;
use crate::{Error, Result};
use choreographer_core::assignment::{AssignmentId, AssignmentState};
use choreographer_core::protocol::{Event, ServerMessage};
use choreographer_core::so_far::SoFar;
use std::path::PathBuf;
use std::sync::{Arc, Weak};
use std::thread;
use std::time::{Duration, Instant};

/// The shortest time between two comparisons.
const PAUSE: Duration = Duration::from_secs(1);
/// A slow comparison is followed by a pause that is several times as long.
const SLOWER: u32 = 5;
/// A comparison that takes longer is given up.
pub(crate) const PATIENCE: Duration = Duration::from_secs(30);
/// One failure can come from a file that changes at this moment.
const FAILURES: usize = 2;

/// Every change is sent as a whole, so there is a limit for all files, in bytes.
const MOST: usize = 1_000_000;
/// How many files are named at most.
const MOST_FILES: usize = 1000;

/// The work that a client looks at. It looks away when this is dropped.
pub struct Look {
    assignment: AssignmentId,
    looks: Arc<()>,
}

impl Look {
    pub fn new(assignment: AssignmentId) -> Self {
        let looks = Arc::new(());
        Self { assignment, looks }
    }
}

/// Where the changes are now, and what they are based on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Source {
    pub(crate) base: String,
    pub(crate) merges: Option<String>,
    pub(crate) place: Place,
    /// A branch moves only at the end of a run.
    runs: usize,
    is_active: bool,
}

impl Source {
    /// Finished work that no run changes.
    pub(crate) fn finished(work: &StoredAssignment, base: &str, commit: &str) -> Self {
        Self {
            base: base.to_owned(),
            merges: work.merges.clone(),
            place: Place::Commit(commit.to_owned()),
            runs: work.shown.runs.len(),
            is_active: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Place {
    Files(PathBuf),
    /// A commit or a branch.
    Commit(String),
}

pub(crate) enum Found {
    /// There is nothing yet.
    Nothing,
    /// What was shown last is still the best that is known.
    Same,
    At(Source),
}

struct Looking {
    server: Server,
    connection: u64,
    assignment: AssignmentId,
    looks: Weak<()>,
    /// The user's checkout.
    project: PathBuf,
    /// Our index for the files of a worktree, or for the commits of the project.
    snapshots: Option<(PathBuf, Snapshots)>,
    shown: Option<Shown>,
}

/// What the client has got.
#[derive(PartialEq, Eq)]
enum Shown {
    Nothing,
    Changes(Source, Snapshot),
    Problem(String),
}

impl Server {
    /// Sends the changes of the work that this client looks at, until it looks away.
    pub(crate) fn show_changes(&self, connection: u64) {
        let state = self.state();
        let Some(look) = state.look(connection) else {
            return;
        };
        let (assignment, looks) = (look.assignment, Arc::downgrade(&look.looks));
        let work = state.store.assignment(assignment);
        let Ok(project) = work.and_then(|work| state.store.project(work.project)) else {
            return;
        };
        let mut looking = Looking {
            server: self.clone(),
            connection,
            assignment,
            looks,
            project: project.path,
            snapshots: None,
            shown: None,
        };
        drop(state);
        thread::spawn(move || looking.follow());
    }
}

impl Looking {
    fn follow(&mut self) {
        let mut failures = 0;
        while self.looks.strong_count() > 0 {
            let started = Instant::now();
            match self.update(started) {
                Ok(()) => failures = 0,
                Err(error) => {
                    failures += 1;
                    // Begins anew, because the files of git may be the reason.
                    self.snapshots = None;
                    if failures >= FAILURES {
                        self.show(Shown::Problem(error.0.clone()), Err(error.0));
                    }
                }
            }
            thread::sleep(PAUSE.max(started.elapsed() * SLOWER));
        }
    }

    fn update(&mut self, started: Instant) -> Result<()> {
        let found = self.server.state().changes_of(self.assignment)?;
        let source = match found {
            Found::Same if self.shown.is_some() => return Ok(()),
            Found::Same | Found::Nothing => {
                self.show(Shown::Nothing, Ok(SoFar::default()));
                return Ok(());
            }
            Found::At(source) => source,
        };
        // Only files change by themselves.
        if let (Place::Commit(_), Some(Shown::Changes(shown, _))) = (&source.place, &self.shown)
            && *shown == source
        {
            return Ok(());
        }
        let Some((files, diff)) = self.compare(&source, started)? else {
            return match started.elapsed() > PATIENCE {
                true => Err(Error("comparing the files takes too long".into())),
                false => Ok(()),
            };
        };
        let shown = Shown::Changes(source, files);
        match diff {
            Some(diff) => self.show(shown, Ok(shorten(&diff))),
            // The same files are somewhere else now.
            None => self.shown = Some(shown),
        }
        Ok(())
    }

    /// The files as they are now, and their changes if these are not shown yet. Nothing if it was
    /// given up, or if the files belong to something else meanwhile.
    fn compare(
        &mut self,
        source: &Source,
        started: Instant,
    ) -> Result<Option<(Snapshot, Option<String>)>> {
        let gives_up = || self.looks.strong_count() == 0 || started.elapsed() > PATIENCE;
        let directory = match &source.place {
            Place::Files(directory) => directory,
            Place::Commit(_) => &self.project,
        };
        if !matches!(&self.snapshots, Some((known, _)) if known == directory) {
            // The old ones remove their directory first.
            self.snapshots = None;
            let name = format!("look-{}", uuid::Uuid::new_v4());
            let files = self.server.paths.snapshots().join(name);
            self.snapshots = Some((directory.clone(), Snapshots::begin(directory, files)?));
        }
        let (_, snapshots) = self.snapshots.as_ref().expect("they were just made");
        let files = match &source.place {
            Place::Files(_) => snapshots.take(&gives_up)?,
            Place::Commit(commit) => snapshots.of(commit, &gives_up)?,
        };
        let Some(files) = files else {
            return Ok(None);
        };
        if let Place::Files(_) = source.place {
            // The run can have ended, and then other work can already use the worktree.
            let now = self.server.state().changes_of(self.assignment)?;
            if !matches!(now, Found::At(now) if now == *source) {
                return Ok(None);
            }
        }
        if let Some(Shown::Changes(shown, before)) = &self.shown
            && (&shown.base, &shown.merges, before) == (&source.base, &source.merges, &files)
        {
            return Ok(Some((files, None)));
        }
        let diff = snapshots.review(&source.base, source.merges.as_deref(), &files, &gives_up)?;
        Ok(diff.map(|diff| (files, Some(diff))))
    }

    /// Sends something, unless the client has it already or looks away.
    fn show(&mut self, shown: Shown, changes: std::result::Result<SoFar, String>) {
        if self.shown.as_ref() == Some(&shown) {
            return;
        }
        self.shown = Some(shown);
        let state = self.server.state();
        if self.looks.strong_count() == 0 {
            return;
        }
        let event = Event::SoFar {
            assignment: self.assignment,
            changes: changes.map(Box::new),
        };
        state.send(self.connection, ServerMessage::Event(Box::new(event)));
    }
}

impl State {
    /// Where the changes of this work are now.
    pub(crate) fn changes_of(&self, id: AssignmentId) -> Result<Found> {
        let work = self.store.assignment(id)?;
        let active = self.runs.get(&Owner::Assignment(id));
        let source = |work: &StoredAssignment, base: &str, place| {
            Found::At(Source {
                base: base.to_owned(),
                merges: work.merges.clone(),
                place,
                runs: work.shown.runs.len(),
                is_active: active.is_some(),
            })
        };
        let is_working = work.shown.state == AssignmentState::Running;
        if let Some(active) = active.filter(|_| is_working) {
            match (&active.changes, &work.base) {
                (Changes::Files(directory), Some(base)) => {
                    return Ok(source(&work, base, Place::Files(directory.clone())));
                }
                (Changes::Saved { base, commit }, _) => {
                    return Ok(source(&work, base, Place::Commit(commit.clone())));
                }
                _ => {}
            }
        }
        let Some(base) = &work.base else {
            return Ok(Found::Nothing);
        };
        let place = match (&work.commit, work.shown.state) {
            // The branch may already be somewhere else.
            (Some(commit), _) if work.outdated => commit.clone(),
            (Some(commit), AssignmentState::Reviewing) => commit.clone(),
            (
                _,
                AssignmentState::Queued | AssignmentState::NeedsInput | AssignmentState::Failed,
            ) => format!("refs/heads/{}", work_branch(id)),
            // While a run prepares or saves the files, nothing newer is known. After that, the
            // review or the integration branch has them.
            _ => return Ok(Found::Same),
        };
        Ok(source(&work, base, Place::Commit(place)))
    }
}

/// Counts the lines of a diff, and leaves out what is too long to be sent again after each change.
fn shorten(diff: &str) -> SoFar {
    let mut result = SoFar::default();
    // In the changes of a file, every line begins with a sign, so none can look like a header.
    let starts = diff.match_indices("\ndiff --git ").map(|(at, _)| at + 1);
    let starts: Vec<_> = [0].into_iter().chain(starts).collect();
    let ends = starts.iter().skip(1).copied().chain([diff.len()]);
    for (index, (start, end)) in starts.iter().zip(ends).enumerate() {
        let file = &diff[*start..end];
        let (header, lines) = match file.find("\n@@ ") {
            Some(at) => file.split_at(at + 1),
            None => (file, ""),
        };
        let count = |sign| lines.lines().filter(|line| line.starts_with(sign)).count();
        let (added, removed) = (count('+'), count('-'));
        result.added += added;
        result.removed += removed;
        if index >= MOST_FILES {
            result.more_files += 1;
        } else if result.diff.len() + file.len() <= MOST {
            result.diff.push_str(file);
        } else {
            let header = header.lines().next().unwrap_or_default();
            result.diff.push_str(&format!(
                "{header}\nToo long to show while the work goes on: {added} lines added, \
                 {removed} removed\n"
            ));
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_diff_names_all_files_and_counts_all_lines() {
        let file = |name: &str, count: usize| {
            let lines = "+--- a\n".repeat(count);
            format!(
                "diff --git a/{name} b/{name}\nindex 1..2\n--- a/{name}\n+++ b/{name}\n\
                 @@ -1 +1,{count} @@\n-diff --git a/x b/x\n{lines}"
            )
        };
        let (long, short) = (file("long", MOST / 7), file("short", 2));
        let result = shorten(&format!("{long}{short}"));
        assert_eq!((result.added, result.removed), (MOST / 7 + 2, 2));
        let (first, rest) = result.diff.split_at(result.diff.len() - short.len());
        assert_eq!(rest, short);
        let note = "diff --git a/long b/long\nToo long to show while the work goes on: ";
        assert!(first.starts_with(note), "{first}");

        let many: Vec<_> = (0..MOST_FILES + 3)
            .map(|n| file(&n.to_string(), 1))
            .collect();
        assert_eq!(shorten(&many.concat()).more_files, 3);
        assert_eq!(shorten(""), SoFar::default());
    }
}
