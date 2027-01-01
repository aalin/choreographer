//! Finds out which files the calls of a worker changed. This happens in a thread of its own, so
//! that neither the worker nor the reading of its output waits for it.
//!
//! The files are compared after a call has ended. They do not say who changed them, so a change is
//! shown at the call that fits best, and marked if something else can have made it.

use crate::agent::AgentEvent;
use crate::agent::calls::{FILES, add_changes};
use crate::snapshot::{Snapshot, Snapshots};
use crate::{Error, Result, text};
use choreographer_core::activity::{Call, CallState, Entry, EntryId, FileChange, What};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tracing::warn;

/// A comparison that takes longer is the last one of its run.
const PATIENCE: Duration = Duration::from_secs(30);
/// The same after the agent has ended, because the run waits for it.
const LAST: Duration = Duration::from_secs(5);
/// How long an agent waits for the first snapshot before it starts.
const START: Duration = Duration::from_secs(2);
/// After a comparison that took longer, the next one waits several times as long.
const SLOW: Duration = Duration::from_secs(1);
const PAUSE: u32 = 5;
/// Edits that were asked for together end shortly after each other. Comparing them together keeps
/// each at its own call.
const EDITS: Duration = Duration::from_secs(1);
/// After so many failures in a row, nothing is compared any more.
const FAILURES: usize = 3;

/// Tools that change no files: those of the agents, and ours.
const READING: [&str; 18] = [
    "Read",
    "Grep",
    "Glob",
    "LS",
    "NotebookRead",
    "WebFetch",
    "WebSearch",
    "TodoWrite",
    "ToolSearch",
    // Of Codex.
    "Search",
    "Plan",
    "report_progress",
    "report_finding",
    "submit_work",
    "ask_question",
    "submit_approach",
    "submit_review",
    "AskUserQuestion",
];
/// Tools that say which files they change.
const EDITING: [&str; 4] = ["Edit", "MultiEdit", "Write", "NotebookEdit"];
/// Tools that start a subagent. What it does has calls of its own.
const STARTING: [&str; 2] = ["Agent", "Task"];

/// The times of `Watch`. The tests set them so that none is reached.
struct Limits {
    patience: Duration,
    last: Duration,
    start: Duration,
    slow: Duration,
    edits: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            patience: PATIENCE,
            last: LAST,
            start: START,
            slow: SLOW,
            edits: EDITS,
        }
    }
}

/// What the thread that reads the output and the one that compares the files both know.
#[derive(Default)]
pub struct Watch {
    shared: Mutex<Shared>,
    changed: Condvar,
    limits: Limits,
}

#[derive(Default)]
struct Shared {
    /// Calls that can change files and have not ended.
    running: HashMap<EntryId, Entry>,
    /// Calls that ended since the last comparison began.
    ended: Vec<Entry>,
    /// Calls whose commands go on.
    background: HashSet<EntryId>,
    /// The first snapshot is there, or there will be none.
    has_started: bool,
    /// Nothing is compared any more.
    has_stopped: bool,
    /// When the agent ended.
    over: Option<Instant>,
    notes: Vec<String>,
}

/// Tells the thread that the agent has ended.
pub struct Ending<'a>(&'a Watch);

impl Drop for Ending<'_> {
    fn drop(&mut self) {
        let mut shared = self.0.lock();
        shared.over = Some(Instant::now());
        // Whatever was cut off can have changed something, too.
        let running = std::mem::take(&mut shared.running);
        let mut running: Vec<_> = running.into_values().collect();
        running.sort_by_key(|entry| entry.id);
        shared.ended.extend(running);
        self.0.changed.notify_all();
    }
}

fn call(entry: &Entry) -> Option<&Call> {
    match &entry.what {
        What::Call(call) => Some(call),
        _ => None,
    }
}

fn is_one_of(entry: &Entry, names: &[&str]) -> bool {
    call(entry).is_some_and(|call| names.contains(&&*call.name))
}

/// What came out of a comparison.
enum Compared {
    /// These calls look different now.
    Changed(Vec<Entry>),
    /// An edit that has not ended yet has already written its file. It belongs to that edit.
    TooEarly,
    TooSlow,
}

impl Watch {
    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Tells what the agent did, after it was shown.
    pub fn saw(&self, event: &AgentEvent) {
        let mut shared = self.lock();
        if shared.has_stopped {
            return;
        }
        match event {
            AgentEvent::Background(id) => {
                shared.background.insert(*id);
            }
            AgentEvent::Did(entry) if call(entry).is_some() && !is_one_of(entry, &READING) => {
                if entry.state() == Some(CallState::Running) {
                    shared.running.insert(entry.id, entry.clone());
                } else {
                    shared.running.remove(&entry.id);
                    shared.ended.push(entry.clone());
                }
                self.changed.notify_all();
            }
            _ => {}
        }
    }

    pub fn ends_here(&self) -> Ending<'_> {
        Ending(self)
    }

    /// Waits for the first snapshot, but not long.
    pub fn wait_for_start(&self) {
        let shared = self.lock();
        let waits = |shared: &mut Shared| !shared.has_started;
        drop(
            self.changed
                .wait_timeout_while(shared, self.limits.start, waits),
        );
    }

    /// What the user has to know, once.
    pub fn notes(&self) -> Vec<String> {
        std::mem::take(&mut self.lock().notes)
    }

    /// Compares the files each time after calls have ended, until the agent ends. `files` is a
    /// directory for the snapshots, and `keep` gets each call that changed something.
    pub fn follow(&self, worktree: &Path, files: PathBuf, keep: &dyn Fn(&Entry)) {
        let followed = self.try_follow(worktree, files, keep);
        let mut shared = self.lock();
        if let Err(error) = followed {
            warn!(%error, worktree = %worktree.display(), "stopped comparing files");
            shared.notes.push(format!(
                "From here on, the output does not show what commands change: {error}"
            ));
        }
        shared.has_started = true;
        shared.has_stopped = true;
        shared.ended.clear();
        self.changed.notify_all();
    }

    fn try_follow(&self, worktree: &Path, files: PathBuf, keep: &dyn Fn(&Entry)) -> Result<()> {
        let too_slow = || Error("comparing the files takes too long".into());
        let started = Instant::now();
        let snapshots = Snapshots::begin(worktree, files)?;
        let first = snapshots.take(&|| self.gives_up(started))?;
        let mut comparer = Comparer {
            watch: self,
            snapshots,
            roots: [Some(worktree.to_owned()), worktree.canonicalize().ok()]
                .into_iter()
                .flatten()
                .collect(),
            before: first.ok_or_else(too_slow)?,
            has_missed: false,
        };
        {
            let mut shared = self.lock();
            shared.has_started = true;
            // Nobody knows how the files were before these.
            comparer.has_missed = !shared.ended.is_empty();
            shared.ended.clear();
            self.changed.notify_all();
        }
        let mut next = Instant::now();
        let (mut failures, mut is_slow) = (0, false);
        let mut may_wait = true;
        while let Some(calls) = self.next(next) {
            let started = Instant::now();
            match comparer.compare(&calls, may_wait, started) {
                Ok(Compared::Changed(changed)) => {
                    failures = 0;
                    may_wait = true;
                    changed.iter().for_each(keep);
                }
                Ok(Compared::TooEarly) => {
                    // Once is enough, because an edit takes no time.
                    may_wait = false;
                    self.lock().ended.splice(0..0, calls);
                    continue;
                }
                Ok(Compared::TooSlow) => return Err(too_slow()),
                Err(error) => {
                    warn!(%error, "could not compare the files of a worker");
                    comparer.has_missed = true;
                    failures += 1;
                    if failures >= FAILURES {
                        return Err(Error(text::target(&error.0)));
                    }
                }
            }
            let took = started.elapsed();
            next = Instant::now();
            if took > self.limits.slow {
                next += took * PAUSE;
                if !std::mem::replace(&mut is_slow, true) {
                    self.lock().notes.push(format!(
                        "Comparing the files took {:.1} seconds, so it is done less often. What \
                         several commands changed can be shown at one of them.",
                        took.as_secs_f64()
                    ));
                }
            }
        }
        Ok(())
    }

    fn gives_up(&self, started: Instant) -> bool {
        let over = self.lock().over;
        started.elapsed() > self.limits.patience
            || over.is_some_and(|over| over.elapsed() > self.limits.last)
    }

    /// Waits for calls to end, and until `earliest`. Nothing if the agent has ended and all calls
    /// were compared.
    fn next(&self, earliest: Instant) -> Option<Vec<Entry>> {
        let mut shared = self.lock();
        let mut first = None;
        loop {
            let now = Instant::now();
            let mut until = earliest;
            if !shared.ended.is_empty() {
                let first = *first.get_or_insert(now);
                let mut running = shared.running.values();
                if running.any(|entry| is_one_of(entry, &EDITING)) {
                    until = until.max(first + self.limits.edits);
                }
            }
            if shared.over.is_some() || !shared.ended.is_empty() && now >= until {
                let calls = std::mem::take(&mut shared.ended);
                return (!calls.is_empty()).then_some(calls);
            }
            shared = if shared.ended.is_empty() {
                let waited = self.changed.wait(shared);
                waited.unwrap_or_else(PoisonError::into_inner)
            } else {
                let waited = self.changed.wait_timeout(shared, until - now);
                waited.unwrap_or_else(PoisonError::into_inner).0
            };
        }
    }

    /// Calls that can have changed files while these did.
    fn others(&self, calls: &[Entry]) -> Vec<Entry> {
        let shared = self.lock();
        let others = shared.running.values().chain(&shared.ended);
        let others = others.filter(|entry| !is_one_of(entry, &STARTING));
        let others = others.filter(|other| calls.iter().all(|entry| entry.id != other.id));
        others.cloned().collect()
    }
}

struct Comparer<'a> {
    watch: &'a Watch,
    snapshots: Snapshots,
    /// The worktree, as agents can name it.
    roots: Vec<PathBuf>,
    before: Snapshot,
    /// Earlier changes were not shown, so they are found later.
    has_missed: bool,
}

impl Comparer<'_> {
    /// Compares the files with those before, and finds out which of these calls changed them.
    fn compare(&mut self, calls: &[Entry], may_wait: bool, started: Instant) -> Result<Compared> {
        let gives_up = || self.watch.gives_up(started);
        let Some(now) = self.snapshots.take(&gives_up)? else {
            return Ok(Compared::TooSlow);
        };
        let running = self.watch.others(calls);
        let found = (self.snapshots).changes(&self.before, &now, FILES, &gives_up)?;
        let Some(found) = found else {
            return Ok(Compared::TooSlow);
        };
        let is_early =
            |change: &FileChange| running.iter().any(|one| self.edits(one, &change.path));
        if may_wait && found.iter().any(is_early) {
            return Ok(Compared::TooEarly);
        }
        let mut others: HashSet<_> = running.iter().map(|entry| entry.id).collect();
        others.extend(&self.watch.lock().background);
        // What an agent reported stays if we cannot know about the file, because git ignores it or
        // because it is somewhere else.
        let mut unknown = HashSet::new();
        for change in calls.iter().filter_map(call).flat_map(|call| &call.changes) {
            let path = self.relative(&change.path);
            let is_found = found.iter().any(|found| found.path == path);
            if !is_found && (path.starts_with('/') || !self.snapshots.has(path, &gives_up)?) {
                unknown.insert(change.path.clone());
            }
        }
        let has_missed = std::mem::take(&mut self.has_missed);
        self.before = now;
        let assigned = self.assign(calls, found, &unknown, &others, has_missed);
        let changed = assigned.into_iter().zip(calls);
        let changed = changed.filter(|(now, before)| now != *before);
        Ok(Compared::Changed(changed.map(|(now, _)| now).collect()))
    }

    /// The path inside the worktree, if it is there.
    fn relative<'p>(&self, path: &'p str) -> &'p str {
        let inside = self.roots.iter().find_map(|root| {
            let root = text::target(&root.to_string_lossy());
            path.strip_prefix(&root)?.strip_prefix('/')
        });
        inside.unwrap_or(path)
    }

    /// Whether a call is an edit of this file. Codex can name several.
    fn edits(&self, entry: &Entry, path: &str) -> bool {
        let is_target = |call: &Call| {
            let changes = call.changes.iter().map(|change| &change.path);
            let mut names = changes.chain([&call.target]);
            names.any(|name| self.relative(name) == path)
        };
        is_one_of(entry, &EDITING) && call(entry).is_some_and(is_target)
    }

    /// Gives every change to one of the calls that ended.
    fn assign(
        &self,
        calls: &[Entry],
        found: Vec<FileChange>,
        unknown: &HashSet<String>,
        others: &HashSet<EntryId>,
        has_missed: bool,
    ) -> Vec<Entry> {
        let is_open = |entry: &Entry| !is_one_of(entry, &EDITING) && !is_one_of(entry, &STARTING);
        // The last one that did not say what it changes, or else the last one.
        let default = calls.iter().rposition(is_open);
        let default = default.unwrap_or(calls.len() - 1);
        let maybe_others = |index: usize| {
            has_missed
                || others.iter().any(|id| *id != calls[index].id)
                || (calls.iter().enumerate()).any(|(other, call)| other != index && is_open(call))
        };
        let reports = |index: usize, path: &str| {
            let mut changes = call(&calls[index])
                .into_iter()
                .flat_map(|call| &call.changes);
            changes.find(|change| self.relative(&change.path) == path)
        };

        // The changes of each call, and whether somebody else can have made some of them.
        let mut assigned: Vec<(Vec<FileChange>, bool)> = calls
            .iter()
            .filter_map(call)
            .map(|call| {
                // Without a difference, the file was changed back, or its change is shown at
                // another call. Then only the name stays.
                let changes = call.changes.iter().filter_map(|change| {
                    let path = self.relative(&change.path);
                    let is_unknown = unknown.contains(&change.path);
                    let name = || FileChange {
                        added: 0,
                        removed: 0,
                        lines: Vec::new(),
                        ..change.clone()
                    };
                    match found.iter().any(|found| found.path == path) {
                        true => None,
                        false if is_unknown => Some(change.clone()),
                        false => Some(name()),
                    }
                });
                (changes.collect(), false)
            })
            .collect();
        for mut change in found {
            let path = std::mem::take(&mut change.path);
            change.path = format!("{}/{path}", self.roots[0].display());
            let reported =
                (0..calls.len()).filter_map(|index| Some((index, reports(index, &path)?)));
            let reported: Vec<_> = reported.collect();
            let have_lines = reported.iter().all(|(_, change)| !change.lines.is_empty());
            let Some(&(last, report)) = reported.last() else {
                let edit = calls.iter().rposition(|entry| self.edits(entry, &path));
                let index = edit.unwrap_or(default);
                assigned[index].1 |= maybe_others(index);
                assigned[index].0.push(change);
                continue;
            };
            if reported.len() > 1 && have_lines && !maybe_others(last) {
                // Several edits of the same file. Each says itself what it did.
                for (index, change) in reported {
                    assigned[index].0.push(change.clone());
                }
                continue;
            }
            let count = |change: &FileChange| (change.added, change.removed);
            let is_same = !report.lines.is_empty() && count(report) == count(&change);
            assigned[last].1 |= !is_same && maybe_others(last);
            if change.lines.is_empty() && is_same {
                change.lines.clone_from(&report.lines);
            }
            assigned[last].0.push(change);
        }

        let calls = calls.iter().cloned().zip(assigned);
        let calls = calls.map(|(mut entry, (changes, maybe_others))| {
            if let What::Call(call) = &mut entry.what {
                call.changes.clear();
                call.more_changes = 0;
                call.maybe_others = maybe_others;
                add_changes(call, changes.into_iter());
            }
            entry
        });
        calls.collect()
    }
}

#[cfg(test)]
mod tests;
