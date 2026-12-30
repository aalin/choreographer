//! What unfinished work has changed so far, while the user looks at it.

use crate::review::align::align;
use crate::review::{Kind, Reviewing, Row};
use choreographer_core::assignment::{Assignment, AssignmentId, AssignmentState, Review};
use choreographer_core::so_far::SoFar;
use std::collections::BTreeMap;
use std::ops::Range;

type Changes = Result<Box<SoFar>, String>;

/// Whether the changes of this work can still grow, and nobody has to decide about them.
pub fn is_unfinished(work: &Assignment) -> bool {
    match work.state {
        AssignmentState::Running
        | AssignmentState::NeedsInput
        | AssignmentState::Reviewing
        | AssignmentState::Failed => true,
        AssignmentState::Queued => !work.runs.is_empty(),
        _ => false,
    }
}

/// The changes that the daemon sent.
#[derive(Debug)]
pub struct Shown {
    pub reviewing: Reviewing,
    pub added: usize,
    pub removed: usize,
    pub more_files: usize,
}

/// What the user looks at, and what they have seen before.
#[derive(Debug, Default)]
pub struct Watched {
    /// The work whose changes are visible.
    looks_at: Option<AssignmentId>,
    /// What the daemon was told about it.
    requested: Option<AssignmentId>,
    shown: Option<Shown>,
    /// Why the newest changes are not known.
    pub problem: Option<String>,
    /// Arrived while the user was selecting text.
    waiting: Option<Changes>,
    /// The rows that the user has seen when they left the view.
    seen: BTreeMap<AssignmentId, Seen>,
}

#[derive(Debug, Default)]
struct Seen {
    rows: Vec<Row>,
    cursor: usize,
    above: usize,
}

impl Watched {
    pub fn looks_at(&self) -> Option<AssignmentId> {
        self.looks_at
    }

    pub fn shown(&self) -> Option<&Shown> {
        self.shown.as_ref()
    }

    pub fn reviewing_mut(&mut self) -> Option<&mut Reviewing> {
        Some(&mut self.shown.as_mut()?.reviewing)
    }

    /// The user looks at the changes of this work now. Returns whether the daemon has to know.
    pub fn look_at(&mut self, work: Option<AssignmentId>) -> bool {
        if self.looks_at != work {
            if let Some((id, shown)) = self.looks_at.zip(self.shown.take()) {
                let reviewing = shown.reviewing;
                let seen = Seen {
                    cursor: reviewing.cursor,
                    above: reviewing.above.get(),
                    rows: reviewing.rows,
                };
                self.seen.insert(id, seen);
            }
            self.looks_at = work;
            self.problem = None;
            self.waiting = None;
        }
        std::mem::replace(&mut self.requested, work) != work
    }

    /// The daemon knows nothing about us any more.
    pub fn forget_request(&mut self) {
        self.requested = None;
    }

    /// Forgets work that nobody can look at any more.
    pub fn keep_seen(&mut self, is_known: impl Fn(AssignmentId) -> bool) {
        self.seen.retain(|id, _| is_known(*id));
    }

    pub fn arrived(&mut self, work: AssignmentId, changes: Changes) {
        // The user may look at something else since.
        if self.looks_at == Some(work) {
            self.waiting = Some(changes);
        }
    }

    /// Shows what has arrived.
    pub fn update(&mut self) {
        let (Some(id), Some(changes)) = (self.looks_at, self.waiting.take()) else {
            return;
        };
        let changes = match changes {
            Ok(changes) => *changes,
            Err(problem) => {
                self.problem = Some(problem);
                return;
            }
        };
        self.problem = None;
        let mut reviewing = Reviewing::only_changes(Review {
            assignment: id,
            // Nobody can approve this.
            commit: String::new(),
            checks: Vec::new(),
            diff: changes.diff,
            was_reviewed: false,
        });
        // At first, the user goes on where they were when they left the view.
        let seen = self.seen.get(&id);
        let before = match &self.shown {
            Some(shown) => {
                let before = &shown.reviewing;
                Some((&before.rows, before.cursor, before.above.get()))
            }
            None => seen.map(|seen| (&seen.rows, seen.cursor, seen.above)),
        };
        if let Some((rows, cursor, above)) = before {
            reviewing.cursor = find(rows, cursor, &reviewing.rows);
            reviewing.above.set(above);
            reviewing.holds.set(true);
        }
        // A long line stays where it is, too.
        if let Some(shown) = &self.shown {
            let before = &shown.reviewing;
            if before.rows.get(before.cursor) == reviewing.rows.get(reviewing.cursor) {
                reviewing.inside.set(before.inside.get());
            }
        }
        match seen {
            Some(seen) => reviewing.new = new_rows(&seen.rows, &reviewing.rows).collect(),
            // What is there at the first look is not marked, because that would be everything.
            None => {
                let rows = reviewing.rows.clone();
                self.seen.insert(
                    id,
                    Seen {
                        rows,
                        ..Seen::default()
                    },
                );
            }
        }
        self.shown = Some(Shown {
            reviewing,
            added: changes.added,
            removed: changes.removed,
            more_files: changes.more_files,
        });
    }
}

/// The files of a diff, with the rows of each. The first row has the name.
fn files(rows: &[Row]) -> impl Iterator<Item = (&str, Range<usize>)> {
    let starts = (0..rows.len()).filter(|index| rows[*index].kind == Kind::File);
    let starts: Vec<_> = starts.collect();
    let ends: Vec<_> = starts.iter().skip(1).copied().chain([rows.len()]).collect();
    let files = starts.into_iter().zip(ends);
    files.map(|(start, end)| (&*rows[start].text, start..end))
}

/// Where the row is in the new rows, or the closest place in the same file.
fn find(old: &[Row], row: usize, new: &[Row]) -> usize {
    let last = new.len().saturating_sub(1);
    let Some((name, before)) = files(old).find(|(_, rows)| rows.contains(&row)) else {
        return 0;
    };
    let now = files(new).find(|(other, _)| *other == name);
    let Some((_, now)) = now else {
        // Git sorts the files, so the next one takes its place.
        let next = files(new).find(|(other, _)| *other > name);
        return next.map_or(last, |(_, rows)| rows.start);
    };
    // A line stays the same if it is removed or added now.
    let texts = |rows: &'_ [Row]| rows.iter().map(|row| row.text.clone()).collect::<Vec<_>>();
    let found = align(&texts(&old[before.clone()]), &texts(&new[now.clone()]));
    let row = row - before.start;
    let distances = 0..found.len();
    let mut closest = distances.flat_map(|distance| {
        let below = found.get(row + distance).copied().flatten();
        let above = row.checked_sub(distance).and_then(|above| found[above]);
        [below, above]
    });
    now.start + closest.find_map(|found| found).unwrap_or(0)
}

/// The changes that the user has not seen, and the names of their files.
fn new_rows(seen: &[Row], now: &[Row]) -> impl Iterator<Item = usize> {
    let known: BTreeMap<_, _> = files(seen).collect();
    let changed = |rows: &[Row], range: Range<usize>| {
        let is_change = |row: &Row| matches!(row.kind, Kind::Added | Kind::Removed | Kind::Note);
        let range = range.filter(|index| is_change(&rows[*index]));
        let range = range.map(|index| (index, (rows[index].kind, rows[index].text.clone())));
        range.unzip::<_, _, Vec<_>, Vec<_>>()
    };
    let mut result = Vec::new();
    for (name, range) in files(now) {
        let title = range.start;
        let (rows, lines) = changed(now, range);
        let Some(before) = known.get(name) else {
            result.push(title);
            result.extend(rows);
            continue;
        };
        let (_, before) = changed(seen, before.clone());
        let mut is_known = vec![false; rows.len()];
        for index in align(&before, &lines).into_iter().flatten() {
            is_known[index] = true;
        }
        let new = rows.into_iter().zip(is_known);
        let new: Vec<_> = new.filter(|(_, is)| !is).map(|(row, _)| row).collect();
        if !new.is_empty() {
            result.push(title);
            result.extend(new);
        }
    }
    result.into_iter()
}

#[cfg(test)]
mod tests;
