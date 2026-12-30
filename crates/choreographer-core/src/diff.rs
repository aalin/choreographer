//! Reads the output of `git diff`, for every client that shows changes.

use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The name of a file. Everything until the next one belongs to it.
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

/// How many lines were changed.
pub fn changed(added: usize, removed: usize) -> String {
    let lines = if added == 1 { "line" } else { "lines" };
    format!("{added} {lines} added, {removed} removed")
}

/// Such as "3 files, 12 lines added, 4 removed".
pub fn total(rows: &[Row]) -> String {
    let count = |kind| rows.iter().filter(|row| row.kind == kind).count();
    let files = count(Kind::File);
    format!(
        "{files} {}, {}",
        if files == 1 { "file" } else { "files" },
        changed(count(Kind::Added), count(Kind::Removed))
    )
}

/// Reads the output of `git diff`.
pub fn parse(diff: &str) -> Vec<Row> {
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
pub fn range(text: Option<&str>) -> Range<usize> {
    let text = text.unwrap_or_default().trim_start_matches(['-', '+']);
    let (start, count) = text.split_once(',').unwrap_or((text, "1"));
    let start = start.parse().unwrap_or(0);
    start..start + count.parse().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(total(&rows), "2 files, 1 line added, 1 removed");
    }
}
