//! Reading finished work and collecting comments on it.

use crate::markdown::visible_lines;
use choreographer_core::assignment::Review;
use std::cell::Cell;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A line of the summary, which is Markdown.
    Summary,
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
    pub summary: String,
    /// The lines of the summary with which the first rows start.
    pub summary_lines: Vec<usize>,
    pub cursor: usize,
    /// The first visible row. Drawing moves it so that the cursor is visible.
    pub top: Cell<usize>,
    /// Comments by row.
    pub comments: BTreeMap<usize, String>,
}

impl Reviewing {
    pub fn new(review: Review, summary: &str) -> Self {
        let row = |kind, text: &str| Row {
            kind,
            text: text.to_owned(),
            number: None,
        };
        let summary_lines = visible_lines(summary);
        let lines: Vec<_> = summary.lines().collect();
        let shown = summary_lines.iter().filter_map(|line| lines.get(*line));
        let mut rows: Vec<_> = shown.map(|line| row(Kind::Summary, line)).collect();
        rows.push(row(Kind::Text, ""));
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
            "{files} {}, {} lines added, {} removed",
            if files == 1 { "file" } else { "files" },
            count(Kind::Added),
            count(Kind::Removed)
        );
        rows.push(row(Kind::Text, &total));
        rows.extend(diff);
        Self {
            review,
            rows,
            summary: summary.into(),
            summary_lines,
            cursor: 0,
            top: Cell::new(0),
            comments: BTreeMap::new(),
        }
    }

    pub fn move_by(&mut self, step: isize) {
        let last = self.rows.len().saturating_sub(1);
        self.cursor = self.cursor.saturating_add_signed(step).min(last);
    }

    /// Moves the text below the cursor, which stays at the same place of the screen.
    pub fn scroll_by(&mut self, step: isize) {
        self.top.set(self.top.get().saturating_add_signed(step));
        self.move_by(step);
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
        let mut reviewing = Reviewing::new(review(), "Done");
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
    fn the_cursor_moves_between_files() {
        let mut reviewing = Reviewing::new(review(), "Done");
        let mut visit = |forward| {
            reviewing.move_to_file(forward);
            reviewing.rows[reviewing.cursor].text.clone()
        };
        assert_eq!([visit(true), visit(true)], ["src/a.rs", "image.png"]);
        assert_eq!(visit(true), "image.png", "it stays at the last file");
        assert_eq!([visit(false), visit(false)], ["src/a.rs", "Done"]);
    }
}
