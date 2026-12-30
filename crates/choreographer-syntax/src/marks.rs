//! What the code in a diff consists of, and which words of a line changed.
//!
//! A part of a file is only looked at when somebody asks for one of its lines.

use crate::{Language, Lines, MAX_LINE, MAX_TEXT, Token, highlight_part};
use choreographer_core::diff::{self, Kind};
use std::ops::Range;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use unicode_segmentation::UnicodeSegmentation;

/// After so many parts that took too long, the others are not tried any more.
const MAX_FAILURES: usize = 3;
/// How many added lines a removed line is compared with.
const MAX_CANDIDATES: usize = 10;
/// How many words and signs of a line are compared, without those that are the same at both ends.
const MAX_WORDS: usize = 200;
/// How many pairs of words are compared for one part of a diff.
const MAX_PAIRS: usize = 5_000_000;
/// How many threads look at all parts together.
const MAX_THREADS: usize = 4;

/// A row of a diff. A client can have others between them.
pub trait Row {
    /// Nothing if it does not come from the diff.
    fn kind(&self) -> Option<Kind>;
    fn text(&self) -> &str;
    /// The line in the new file, or in the old one if it was removed.
    fn number(&self) -> Option<usize>;
}

impl Row for diff::Row {
    fn kind(&self) -> Option<Kind> {
        Some(self.kind)
    }

    fn text(&self) -> &str {
        &self.text
    }

    fn number(&self) -> Option<usize> {
        self.number
    }
}

#[derive(Debug, Default)]
pub struct Code {
    parts: Vec<Part>,
    failures: AtomicUsize,
}

/// The lines after one `@@` of the diff.
#[derive(Debug)]
struct Part {
    rows: Range<usize>,
    language: Option<Language>,
    marks: OnceLock<Vec<Marks>>,
}

/// All ranges are bytes in the text of the row.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Marks {
    pub tokens: Vec<Token>,
    /// The words that changed. Empty if the whole line is new or gone.
    pub changed: Vec<Range<usize>>,
}

impl Code {
    pub fn new(rows: &[impl Row]) -> Self {
        let mut parts = Vec::new();
        let mut file = None;
        for (index, row) in rows.iter().enumerate() {
            match row.kind() {
                Some(Kind::File) => file = Some((row.text(), None)),
                Some(Kind::Hunk) => {
                    let start = index + 1;
                    let count = rows[start..].iter().take_while(|row| {
                        matches!(row.kind(), Some(Kind::Added | Kind::Removed | Kind::Context))
                            // Git says that a file has no line break at its end.
                            || (row.kind() == Some(Kind::Note) && row.text().starts_with('\\'))
                    });
                    let rows_of_part = start..start + count.count();
                    let language = file.as_mut().and_then(|(name, language)| {
                        *language.get_or_insert_with(|| {
                            // The new version comes after the old one.
                            let mut lines = rows[rows_of_part.clone()].iter().rev();
                            let first = lines.find(|row| row.number() == Some(1));
                            Language::from_file(name, first.map(|row| row.text()))
                        })
                    });
                    parts.push(Part {
                        rows: rows_of_part,
                        language,
                        marks: OnceLock::new(),
                    });
                }
                _ => {}
            }
        }
        Self {
            parts,
            failures: AtomicUsize::new(0),
        }
    }

    /// `rows` are the same as before.
    pub fn marks(&self, rows: &[impl Row], index: usize) -> Option<&Marks> {
        let part = self.parts.partition_point(|part| part.rows.end <= index);
        let part = self.parts.get(part)?;
        let at = index.checked_sub(part.rows.start)?;
        let marks = part.marks.get_or_init(|| {
            let rows = &rows[part.rows.clone()];
            let mut marks = vec![Marks::default(); rows.len()];
            if rows.iter().map(|row| row.text().len() + 1).sum::<usize>() <= MAX_TEXT {
                self.add_tokens(part.language, rows, &mut marks);
                add_changes(rows, &mut marks);
            }
            marks
        });
        marks.get(at)
    }

    /// Looks at all parts now, for a client that needs every line. `rows` are the same as before.
    pub fn prepare(&self, rows: &[impl Row + Sync]) {
        let next = AtomicUsize::new(0);
        let work = || {
            while let Some(part) = self.parts.get(next.fetch_add(1, Ordering::Relaxed)) {
                self.marks(rows, part.rows.start);
            }
        };
        let threads = thread::available_parallelism().map_or(1, usize::from);
        thread::scope(|scope| {
            for _ in 1..threads.min(MAX_THREADS).min(self.parts.len()) {
                // Without another thread, this one does it all.
                let _ = thread::Builder::new().spawn_scoped(scope, work);
            }
            work();
        });
    }

    fn has_failed(&self) -> bool {
        self.failures.load(Ordering::Relaxed) >= MAX_FAILURES
    }

    /// How many parts were looked at. For tests.
    pub fn parsed(&self) -> usize {
        let parsed = self.parts.iter().filter(|part| part.marks.get().is_some());
        parsed.count()
    }

    /// The old and the new version are parsed separately, because together they make no sense.
    fn add_tokens(&self, language: Option<Language>, rows: &[impl Row], marks: &mut [Marks]) {
        let Some(language) = language else {
            return;
        };
        for (changed, other) in [(Kind::Removed, Kind::Added), (Kind::Added, Kind::Removed)] {
            if !rows.iter().any(|row| row.kind() == Some(changed)) || self.has_failed() {
                continue;
            }
            let lines = rows.iter().enumerate();
            let lines =
                lines.filter(|(_, row)| ![Some(other), Some(Kind::Note)].contains(&row.kind()));
            let (places, lines): (Vec<_>, Vec<_>) =
                lines.map(|(place, row)| (place, row.text())).unzip();
            match highlight_part(language, &lines.join("\n")) {
                Some(tokens) => put(tokens, &places, marks),
                None => _ = self.failures.fetch_add(1, Ordering::Relaxed),
            }
        }
    }
}

/// Unchanged lines get their tokens twice. The new version comes last and stays.
fn put(tokens: Lines, places: &[usize], marks: &mut [Marks]) {
    for (place, tokens) in places.iter().zip(tokens) {
        marks[*place].tokens = tokens;
    }
}

/// Finds the added line that replaces each removed one: the first that is similar enough, in the
/// order of the lines.
fn add_changes(rows: &[impl Row], marks: &mut [Marks]) {
    let mut budget = MAX_PAIRS;
    let mut start = 0;
    while start < rows.len() {
        let count = |from: usize, kind| {
            let same = rows[from..]
                .iter()
                .take_while(|row| row.kind() == Some(kind));
            same.count()
        };
        let removed = start..start + count(start, Kind::Removed);
        let mut added = removed.end;
        if rows
            .get(added)
            .is_some_and(|row| row.kind() == Some(Kind::Note))
        {
            added += 1;
        }
        let end = added + count(added, Kind::Added);
        start = end.max(start + 1);
        for old in removed {
            let mut candidates = added..end.min(added + MAX_CANDIDATES);
            let found = candidates.find_map(|new| {
                let changes = changes(rows[old].text(), rows[new].text(), &mut budget)?;
                Some((new, changes))
            });
            if let Some((new, (before, after))) = found {
                marks[old].changed = before;
                marks[new].changed = after;
                added = new + 1;
            }
        }
    }
}

type Ranges = Vec<Range<usize>>;

/// Returns what differs between two lines. Returns nothing if they are not similar enough: at
/// least half of the letters and digits of the longer one have to be in words that both have, in
/// the same order.
fn changes(old: &str, new: &str, budget: &mut usize) -> Option<(Ranges, Ranges)> {
    if old.len().max(new.len()) > MAX_LINE {
        return None;
    }
    let (old_words, new_words) = (words(old), words(new));
    let weight = |text: &str| text.chars().filter(|c| c.is_alphanumeric()).count();
    let needed = weight(old).max(weight(new)).div_ceil(2).max(1);
    if weight(old).min(weight(new)) < needed {
        return None;
    }
    let same = |(one, other): &(&(usize, &str), &(usize, &str))| one.1 == other.1;
    let before = old_words.iter().zip(&new_words).take_while(same).count();
    let (old_rest, new_rest) = (&old_words[before..], &new_words[before..]);
    let ends = old_rest.iter().rev().zip(new_rest.iter().rev());
    let after = ends.take_while(same).count();
    let old_rest = &old_rest[..old_rest.len() - after];
    let new_rest = &new_rest[..new_rest.len() - after];

    let (rows, columns) = (old_rest.len(), new_rest.len());
    if rows.max(columns) > MAX_WORDS {
        return None;
    }
    *budget = budget.checked_sub(rows * columns)?;
    // How much two ends have in common at most, starting at each pair of words.
    let mut common = vec![0; (rows + 1) * (columns + 1)];
    let at = |row: usize, column: usize| row * (columns + 1) + column;
    for row in (0..rows).rev() {
        for column in (0..columns).rev() {
            let (old, new) = (old_rest[row].1, new_rest[column].1);
            common[at(row, column)] = if old == new {
                common[at(row + 1, column + 1)] + old.len()
            } else {
                common[at(row + 1, column)].max(common[at(row, column + 1)])
            };
        }
    }
    let ends = [&old_words[..before], &old_words[before + rows..]].concat();
    let mut kept: usize = ends.iter().map(|(_, word)| weight(word)).sum();
    let (mut old_changes, mut new_changes) = (Ranges::new(), Ranges::new());
    let (mut row, mut column) = (0, 0);
    while row < rows || column < columns {
        if row < rows && column < columns && old_rest[row].1 == new_rest[column].1 {
            kept += weight(old_rest[row].1);
            row += 1;
            column += 1;
        } else if column == columns
            || (row < rows && common[at(row + 1, column)] >= common[at(row, column + 1)])
        {
            add(&mut old_changes, old_rest[row], old);
            row += 1;
        } else {
            add(&mut new_changes, new_rest[column], new);
            column += 1;
        }
    }
    (kept >= needed).then_some((old_changes, new_changes))
}

/// Several words with only spaces between them are one change.
fn add(changes: &mut Ranges, (start, word): (usize, &str), line: &str) {
    let end = start + word.len();
    match changes.last_mut() {
        Some(last) if line[last.end..start].trim().is_empty() => last.end = end,
        _ => changes.push(start..end),
    }
}

/// Splits a line into names and numbers, spaces, and single signs, each with its place.
fn words(line: &str) -> Vec<(usize, &str)> {
    #[derive(PartialEq, Clone, Copy)]
    enum Class {
        Name,
        Space,
        Sign,
    }
    let mut words: Vec<(usize, &str)> = Vec::new();
    let mut last = Class::Sign;
    for (start, symbol) in line.grapheme_indices(true) {
        let class = match symbol.chars().next() {
            Some(c) if c.is_alphanumeric() || c == '_' => Class::Name,
            Some(c) if c.is_whitespace() => Class::Space,
            _ => Class::Sign,
        };
        match words.last_mut() {
            Some((first, word)) if class == last && class != Class::Sign => {
                *word = &line[*first..start + symbol.len()];
            }
            _ => words.push((start, symbol)),
        }
        last = class;
    }
    words
}

#[cfg(test)]
mod tests;
