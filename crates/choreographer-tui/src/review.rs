//! Reading finished work and collecting comments on it.

pub mod align;
mod code;
pub mod outline;

use crate::markdown::visible_lines;
use choreographer_core::assignment::{Review, WorkMessage};
pub use code::{Code, Marks};
use outline::Outline;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A line of the summary, which is Markdown.
    Summary,
    /// A message that the worker has read.
    Told,
    /// About the work as a whole.
    Text,
    Passed,
    Failed,
    File,
    Hunk,
    Added,
    Removed,
    Context,
    /// What git says about a file, such as a new mode.
    Note,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub kind: Kind,
    pub text: String,
    /// The line in the new file, or in the old one if it was removed.
    pub number: Option<usize>,
}

#[derive(Debug)]
pub struct Reviewing {
    pub review: Review,
    pub rows: Vec<Row>,
    code: Code,
    pub summary: String,
    /// The lines of the summary with which the first rows start.
    pub summary_lines: Vec<usize>,
    /// What the worker was told during the work, by row.
    pub told: BTreeMap<usize, WorkMessage>,
    pub cursor: usize,
    /// The first visible row. Drawing moves it so that the cursor is visible.
    pub top: Cell<usize>,
    /// How many lines of the screen are above the row of the cursor. Drawing finds it out.
    pub above: Cell<usize>,
    /// Drawing has to keep that many lines above the cursor, because the rows are new.
    pub holds: Cell<bool>,
    /// How many lines of the row of the cursor are above the screen, if it is too high for it.
    /// Drawing limits it.
    pub inside: Cell<usize>,
    /// How many lines are left out of the rows near the cursor that are too high for the screen.
    pub high: RefCell<BTreeMap<usize, usize>>,
    /// Such a row at the lower edge, whose rest is not visible.
    pub cut: Cell<Option<usize>>,
    /// How wide the rows are.
    pub width: Cell<usize>,
    /// How many lines are visible.
    pub height: Cell<usize>,
    /// Comments by row.
    pub comments: BTreeMap<usize, String>,
    /// Rows with a mark, because the user has not seen them before.
    pub new: BTreeSet<usize>,
    /// The functions and types of the changed files, when they are known.
    outline: Option<Outline>,
    /// The daemon was asked for the complete files.
    pub has_asked: bool,
}

/// How many lines were changed.
pub fn changed(added: usize, removed: usize) -> String {
    let lines = if added == 1 { "line" } else { "lines" };
    format!("{added} {lines} added, {removed} removed")
}

impl Reviewing {
    /// Of the messages to the worker, only those count that it has read.
    pub fn new(review: Review, summary: &str, messages: &[WorkMessage]) -> Self {
        let row = |kind, text: &str| Row {
            kind,
            text: text.to_owned(),
            number: None,
        };
        let summary_lines = visible_lines(summary);
        let lines: Vec<_> = summary.lines().collect();
        let shown = summary_lines.iter().filter_map(|line| lines.get(*line));
        let mut rows: Vec<_> = shown.map(|line| row(Kind::Summary, line)).collect();
        if !rows.is_empty() {
            rows.push(row(Kind::Text, ""));
        }
        let mut told = BTreeMap::new();
        for message in messages.iter().filter(|m| m.delivered_at.is_some()) {
            told.insert(rows.len(), message.clone());
            rows.push(row(Kind::Told, &message.text));
            rows.push(row(Kind::Text, ""));
        }
        for check in &review.checks {
            if check.passed {
                rows.push(row(Kind::Passed, &format!("passed: {}", check.command)));
                continue;
            }
            rows.push(row(Kind::Failed, &format!("failed: {}", check.command)));
            let output = check.output.lines();
            rows.extend(output.map(|line| row(Kind::Text, &format!("    {line}"))));
        }
        let diff = parse(&review.diff);
        let count = |kind| diff.iter().filter(|row| row.kind == kind).count();
        let files = count(Kind::File);
        let total = format!(
            "{files} {}, {}",
            if files == 1 { "file" } else { "files" },
            changed(count(Kind::Added), count(Kind::Removed))
        );
        rows.push(row(Kind::Text, &total));
        rows.extend(diff);
        Self {
            summary: summary.into(),
            summary_lines,
            told,
            ..Self::with_rows(review, rows)
        }
    }

    /// Only the changes, without anything about the work.
    pub fn only_changes(review: Review) -> Self {
        let rows = parse(&review.diff);
        Self::with_rows(review, rows)
    }

    fn with_rows(review: Review, rows: Vec<Row>) -> Self {
        Self {
            review,
            code: Code::new(&rows),
            rows,
            summary: String::new(),
            summary_lines: Vec::new(),
            told: BTreeMap::new(),
            cursor: 0,
            top: Cell::new(0),
            above: Cell::new(0),
            holds: Cell::new(false),
            inside: Cell::new(0),
            high: RefCell::default(),
            cut: Cell::new(None),
            width: Cell::new(0),
            height: Cell::new(0),
            comments: BTreeMap::new(),
            new: BTreeSet::new(),
            outline: None,
            has_asked: false,
        }
    }

    /// What is special in a line of code.
    pub fn marks(&self, row: usize) -> Option<&Marks> {
        self.code.marks(&self.rows, row)
    }

    /// Moves the cursor. A row that is too high for the screen is scrolled to its end first, and
    /// none is passed without showing it.
    pub fn move_by(&mut self, step: isize) {
        if self.move_inside(step) {
            return;
        }
        let high = self.high.borrow();
        // What is next to a high row was not visible yet.
        let step = match high.contains_key(&self.cursor) {
            true => step.signum(),
            false => step,
        };
        let last = self.rows.len().saturating_sub(1);
        let target = self.cursor.saturating_add_signed(step).min(last);
        let next = if target > self.cursor {
            high.range(self.cursor + 1..=target).next()
        } else {
            high.range(target..self.cursor).next_back()
        };
        let target = next.map_or(target, |(row, _)| *row);
        if target != self.cursor {
            self.cursor = target;
            // From below, its end comes first.
            self.inside.set(if step < 0 { usize::MAX } else { 0 });
        }
    }

    /// Scrolls within the row of the cursor. Returns whether there was anything left to show.
    fn move_inside(&self, step: isize) -> bool {
        let hidden = self.high.borrow().get(&self.cursor).copied();
        let hidden = hidden.unwrap_or(0);
        // No line is skipped, however low the place is.
        let most = self.height.get().max(1) as isize;
        let before = self.inside.get().min(hidden);
        let now = before.saturating_add_signed(step.clamp(-most, most));
        self.inside.set(now.min(hidden));
        self.inside.get() != before
    }

    /// Scrolls only within a long line, that of the cursor or the one that is cut off below it.
    pub fn scroll_line(&mut self, step: isize) {
        if self.high.borrow().contains_key(&self.cursor) {
            self.move_inside(step);
        } else if let Some(row) = self.cut.get().filter(|_| step > 0) {
            self.go_to(row);
        }
    }

    /// Moves the text below the cursor, which stays at the same place of the screen.
    pub fn scroll_by(&mut self, step: isize) {
        let before = self.cursor;
        self.move_by(step);
        let top = self.top.get() + self.cursor;
        self.top.set(top.saturating_sub(before));
    }

    /// Moves the cursor to a row.
    pub fn go_to(&mut self, row: usize) {
        self.cursor = row.min(self.rows.len().saturating_sub(1));
        self.inside.set(0);
    }

    /// Shows a row at the top, or the end of the last one. The cursor goes along, because it is
    /// always visible.
    pub fn show_row(&mut self, row: usize) {
        self.go_to(row);
        self.top.set(self.cursor);
        self.inside.set(if row == usize::MAX { row } else { 0 });
    }

    /// Moves to the next or previous file. Before the first file is the text about the work.
    pub fn move_to_file(&mut self, forward: bool) {
        let is_file = |index: &usize| self.rows[*index].kind == Kind::File;
        self.cursor = if forward {
            let mut next = self.cursor + 1..self.rows.len();
            next.find(is_file).unwrap_or(self.cursor)
        } else {
            (0..self.cursor).rev().find(is_file).unwrap_or(0)
        };
        self.top.set(self.cursor);
        self.inside.set(0);
    }

    /// The file that a row belongs to.
    pub fn file(&self, row: usize) -> Option<&str> {
        let mut before = self.rows[..=row].iter().rev();
        let file = before.find(|row| row.kind == Kind::File)?;
        Some(&file.text)
    }

    /// What the user calls a row, such as `src/a.rs:12`.
    pub fn place(&self, row: usize) -> String {
        let file = self.file(row).unwrap_or_default();
        let number = self.rows[row].number;
        number.map_or_else(|| file.into(), |number| format!("{file}:{number}"))
    }

    pub fn failed_checks(&self) -> usize {
        let checks = self.review.checks.iter();
        checks.filter(|check| !check.passed).count()
    }

    /// Takes over the comments on an earlier version of the work. They move to the same lines, or
    /// to the file and say where they were.
    pub fn take_comments(&mut self, earlier: &Self) {
        for (index, comment) in &earlier.comments {
            let (old, file) = (&earlier.rows[*index], earlier.file(*index));
            let distance = |row: &Row| {
                let numbers = row.number.zip(old.number);
                numbers.map_or(0, |(new, old)| new.abs_diff(old))
            };
            let rows = self.rows.iter().enumerate();
            let same = rows.filter(|(index, row)| {
                row.kind == old.kind && row.text == old.text && self.file(*index) == file
            });
            let same = same.min_by_key(|(_, row)| distance(row));
            let (target, text) = match same {
                Some((target, _)) => (target, comment.clone()),
                None => {
                    let is_file = |row: &Row| row.kind == Kind::File;
                    let mut rows = self.rows.iter();
                    let target = rows.position(|row| is_file(row) && Some(&*row.text) == file);
                    let target = target.or_else(|| self.rows.iter().position(is_file));
                    let place = earlier.place(*index);
                    let text = format!("{comment} (about {place} in the version before)");
                    (target.unwrap_or(self.rows.len() - 1), text)
                }
            };
            let comments = self.comments.entry(target).or_default();
            if !comments.is_empty() {
                comments.push('\n');
            }
            comments.push_str(&text);
        }
    }

    /// Everything that the user wrote, as a message to the worker.
    pub fn message(&self, general: &str) -> String {
        let mut parts = Vec::new();
        if !general.is_empty() {
            parts.push(general.to_owned());
        }
        for (index, comment) in &self.comments {
            let row = &self.rows[*index];
            let file = self.file(*index).unwrap_or_default();
            parts.push(match (row.kind, row.number) {
                (Kind::File, _) => format!("{file}:\n{comment}"),
                (Kind::Removed, Some(number)) => {
                    format!("{file}, removed line {number}:\n> {}\n{comment}", row.text)
                }
                (_, Some(number)) => {
                    format!("{file}, line {number}:\n> {}\n{comment}", row.text)
                }
                _ => format!("{file}, {}:\n{comment}", row.text),
            });
        }
        parts.join("\n\n")
    }
}

/// Reads the output of `git diff`.
fn parse(diff: &str) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    // How many lines of the current hunk are left, and their numbers. Inside a hunk, a line can
    // look like a header.
    let (mut old, mut new) = (0..0, 0..0);
    for line in diff.lines() {
        let mut push = |kind, text: &str, number| {
            let text = text.to_owned();
            rows.push(Row { kind, text, number });
        };
        if !old.is_empty() || !new.is_empty() {
            let text = line.get(1..).unwrap_or_default();
            match line.as_bytes().first() {
                Some(b'+') => push(Kind::Added, text, new.next()),
                Some(b'-') => push(Kind::Removed, text, old.next()),
                Some(b'\\') => push(Kind::Note, line, None),
                _ => {
                    old.next();
                    push(Kind::Context, text, new.next());
                }
            }
        } else if let Some(names) = line.strip_prefix("diff --git ") {
            // Both names are the same, unless the file was renamed.
            let name = names.rsplit_once(" b/").map_or(names, |(_, name)| name);
            push(Kind::File, name, None);
        } else if let Some(ranges) = line.strip_prefix("@@ ") {
            let mut ranges = ranges.split(' ');
            old = range(ranges.next());
            new = range(ranges.next());
            push(Kind::Hunk, line, None);
        } else if !["index ", "--- ", "+++ "]
            .iter()
            .any(|p| line.starts_with(p))
        {
            push(Kind::Note, line, None);
        }
    }
    rows
}

/// Reads `-12,3` as the lines 12 to 14.
fn range(text: Option<&str>) -> std::ops::Range<usize> {
    let text = text.unwrap_or_default().trim_start_matches(['-', '+']);
    let (start, count) = text.split_once(',').unwrap_or((text, "1"));
    let start = start.parse().unwrap_or(0);
    start..start + count.parse().unwrap_or(0)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use choreographer_core::assignment::{AssignmentId, Check};

    const DIFF: &str = "diff --git a/src/a.rs b/src/a.rs
index 111..222 100644
--- a/src/a.rs
+++ b/src/a.rs
@@ -10,3 +10,3 @@ fn main() {
 same
--- old comment
+-- new comment
 end
diff --git a/image.png b/image.png
new file mode 100644
index 000..333
Binary files /dev/null and b/image.png differ";

    pub fn review() -> Review {
        Review {
            assignment: AssignmentId(1),
            commit: "abc".into(),
            checks: vec![Check {
                command: "make test".into(),
                passed: false,
                output: "it broke".into(),
            }],
            diff: DIFF.into(),
        }
    }

    #[test]
    fn a_diff_has_line_numbers_and_lines_that_look_like_headers() {
        let rows = parse(DIFF);
        let find = |text: &str| rows.iter().find(|row| row.text == text).unwrap();
        let removed = find("-- old comment");
        assert_eq!((removed.kind, removed.number), (Kind::Removed, Some(11)));
        let added = find("-- new comment");
        assert_eq!((added.kind, added.number), (Kind::Added, Some(11)));
        assert_eq!(find("end").number, Some(12));
        let files = rows.iter().filter(|row| row.kind == Kind::File);
        let files: Vec<_> = files.map(|row| row.text.as_str()).collect();
        assert_eq!(files, ["src/a.rs", "image.png"]);
    }

    #[test]
    fn comments_say_where_they_belong() {
        let mut reviewing = Reviewing::new(review(), "Done", &[]);
        reviewing.move_to_file(true);
        reviewing
            .comments
            .insert(reviewing.cursor, "Split this".into());
        reviewing.move_by(4);
        reviewing.comments.insert(reviewing.cursor, "Wrong".into());
        assert_eq!(
            reviewing.message("Almost"),
            "Almost\n\nsrc/a.rs:\nSplit this\n\nsrc/a.rs, line 11:\n> -- new comment\nWrong"
        );
    }

    #[test]
    fn comments_move_to_the_next_version_of_the_work() {
        let mut earlier = Reviewing::new(review(), "Done", &[]);
        let row = |reviewing: &Reviewing, text: &str| {
            let mut rows = reviewing.rows.iter();
            rows.position(|row| row.text == text).unwrap()
        };
        for (text, comment) in [
            ("-- new comment", "Wrong"),
            ("-- old comment", "Keep it"),
            ("image.png", "Too large"),
        ] {
            let row = row(&earlier, text);
            earlier.comments.insert(row, comment.into());
        }
        let mut review = review();
        // Three lines were added above, one line is not removed any more, and the image is gone.
        let diff = review
            .diff
            .replace("@@ -10,3 +10,3 @@", "@@ -13,2 +13,3 @@");
        let diff = diff.replace("--- old comment\n", "");
        review.diff = diff.split("diff --git a/image.png").next().unwrap().into();
        let mut newer = Reviewing::new(review, "Done", &[]);
        newer.take_comments(&earlier);
        let expected = "src/a.rs:\nKeep it (about src/a.rs:11 in the version before)\n\
             Too large (about image.png in the version before)\n\n\
             src/a.rs, line 14:\n> -- new comment\nWrong";
        assert_eq!(newer.message(""), expected);
    }

    #[test]
    fn the_cursor_moves_between_files() {
        let mut reviewing = Reviewing::new(review(), "Done", &[]);
        let mut visit = |forward| {
            reviewing.move_to_file(forward);
            reviewing.rows[reviewing.cursor].text.clone()
        };
        assert_eq!([visit(true), visit(true)], ["src/a.rs", "image.png"]);
        assert_eq!(visit(true), "image.png", "it stays at the last file");
        assert_eq!([visit(false), visit(false)], ["src/a.rs", "Done"]);
    }
}
