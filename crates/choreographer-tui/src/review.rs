//! Reading finished work and collecting comments on it.

pub mod align;
pub mod outline;

use crate::markdown::visible_lines;
use choreographer_core::assignment::{Review, WorkMessage};
use choreographer_core::comments::{self, Comment, Place};
use choreographer_core::diff;
use choreographer_core::finding::Suggestion;
use choreographer_syntax::marks;
pub use choreographer_syntax::marks::{Code, Marks};
use outline::Outline;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A line of the summary, which is Markdown.
    Summary,
    /// What the worker suggests for the documentation.
    Suggestion,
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
    /// What the worker suggests for the documentation, by row.
    pub suggestions: BTreeMap<usize, Suggestion>,
    /// What the worker was told during the work, by row.
    pub told: BTreeMap<usize, WorkMessage>,
    pub cursor: usize,
    /// The first visible row. Drawing moves it so that the cursor is visible.
    pub top: Cell<usize>,
    /// How many lines of the screen are above the row of the cursor. Drawing finds it out.
    pub above: Cell<usize>,
    /// Drawing has to keep that many lines above the cursor, because the rows are new.
    pub holds: Cell<bool>,
    /// The width and the number of the lines above the first row that say what connected agents
    /// think. Drawing finds them out.
    pub reviewed: Cell<Option<(usize, usize)>>,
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
    /// The row below the images that agents opened. They are no rows of their own, because they can
    /// arrive later, when comments belong to rows already.
    pub below_images: Option<usize>,
    /// The daemon was asked for the complete files.
    pub has_asked: bool,
}

impl From<diff::Row> for Row {
    fn from(row: diff::Row) -> Self {
        let kind = match row.kind {
            diff::Kind::File => Kind::File,
            diff::Kind::Hunk => Kind::Hunk,
            diff::Kind::Added => Kind::Added,
            diff::Kind::Removed => Kind::Removed,
            diff::Kind::Context => Kind::Context,
            diff::Kind::Note => Kind::Note,
        };
        Self {
            kind,
            text: row.text,
            number: row.number,
        }
    }
}

impl marks::Row for Row {
    fn kind(&self) -> Option<diff::Kind> {
        match self.kind {
            Kind::File => Some(diff::Kind::File),
            Kind::Hunk => Some(diff::Kind::Hunk),
            Kind::Added => Some(diff::Kind::Added),
            Kind::Removed => Some(diff::Kind::Removed),
            Kind::Context => Some(diff::Kind::Context),
            Kind::Note => Some(diff::Kind::Note),
            Kind::Summary
            | Kind::Suggestion
            | Kind::Told
            | Kind::Text
            | Kind::Passed
            | Kind::Failed => None,
        }
    }

    fn text(&self) -> &str {
        &self.text
    }

    fn number(&self) -> Option<usize> {
        self.number
    }
}

/// Reads the output of `git diff`.
fn parse(text: &str) -> Vec<Row> {
    diff::parse(text).into_iter().map(Row::from).collect()
}

impl Reviewing {
    /// Of the messages to the worker, only those count that it has read.
    pub fn new(
        review: Review,
        summary: &str,
        suggested: &[Suggestion],
        messages: &[WorkMessage],
    ) -> Self {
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
        let mut suggestions = BTreeMap::new();
        for suggestion in suggested {
            suggestions.insert(rows.len(), suggestion.clone());
            let text = format!("{}\n{}", suggestion.title, suggestion.details);
            rows.push(row(Kind::Suggestion, &text));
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
        let diff = diff::parse(&review.diff);
        let below_images = Some(rows.len());
        rows.push(row(Kind::Text, &diff::total(&diff)));
        rows.extend(diff.into_iter().map(Row::from));
        Self {
            summary: summary.into(),
            summary_lines,
            suggestions,
            told,
            below_images,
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
            suggestions: BTreeMap::new(),
            told: BTreeMap::new(),
            cursor: 0,
            top: Cell::new(0),
            above: Cell::new(0),
            holds: Cell::new(false),
            reviewed: Cell::new(None),
            inside: Cell::new(0),
            high: RefCell::default(),
            cut: Cell::new(None),
            width: Cell::new(0),
            height: Cell::new(0),
            comments: BTreeMap::new(),
            new: BTreeSet::new(),
            outline: None,
            below_images: None,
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
        let comments = self.comments.iter().map(|(index, text)| {
            let row = &self.rows[*index];
            let place = match (row.kind, row.number) {
                (Kind::File, _) => Place::File,
                (kind, Some(number)) => Place::Line {
                    number,
                    is_removed: kind == Kind::Removed,
                    code: &row.text,
                },
                _ => Place::Text(&row.text),
            };
            Comment {
                file: self.file(*index).unwrap_or_default(),
                place,
                text,
            }
        });
        comments::message(general, comments)
    }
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
            was_reviewed: false,
            checks: vec![Check {
                command: "make test".into(),
                passed: false,
                output: "it broke".into(),
            }],
            diff: DIFF.into(),
        }
    }

    #[test]
    fn comments_say_where_they_belong() {
        let mut reviewing = Reviewing::new(review(), "Done", &[], &[]);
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
        let mut earlier = Reviewing::new(review(), "Done", &[], &[]);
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
        let mut newer = Reviewing::new(review, "Done", &[], &[]);
        newer.take_comments(&earlier);
        let expected = "src/a.rs:\nKeep it (about src/a.rs:11 in the version before)\n\
             Too large (about image.png in the version before)\n\n\
             src/a.rs, line 14:\n> -- new comment\nWrong";
        assert_eq!(newer.message(""), expected);
    }

    #[test]
    fn the_cursor_moves_between_files() {
        let mut reviewing = Reviewing::new(review(), "Done", &[], &[]);
        let mut visit = |forward| {
            reviewing.move_to_file(forward);
            reviewing.rows[reviewing.cursor].text.clone()
        };
        assert_eq!([visit(true), visit(true)], ["src/a.rs", "image.png"]);
        assert_eq!(visit(true), "image.png", "it stays at the last file");
        assert_eq!([visit(false), visit(false)], ["src/a.rs", "Done"]);
    }
}
