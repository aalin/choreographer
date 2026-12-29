//! A text that grows while it is shown.

use super::open::{Fence, fence, prepare};
use super::{Text, format};
use crate::links::Links;
use ratatui::text::Line;

/// Formats a text again and again while it is written. Only its last blocks are formatted each
/// time, so that a long text costs no more than a short one, and nothing of the earlier versions is
/// kept.
#[derive(Debug, Default)]
pub struct Growing {
    links: Links,
    source: String,
    width: usize,
    /// All lines, and how many of them belong to finished blocks and never change.
    lines: Vec<Line<'static>>,
    finished: usize,
    /// The part of the source that these blocks are from.
    end: usize,
    /// The links in the finished blocks and in the rest.
    finished_links: Vec<u32>,
    open_links: Vec<u32>,
    /// The tasks that existed when the lines were made, see [`Links::task_changes`].
    task_changes: u64,
    /// The source has changed since the lines were made.
    is_old: bool,
    /// The lines stay as they are, although the source grows.
    is_held: bool,
    #[cfg(test)]
    pub formatted: usize,
}

impl Growing {
    pub fn new(links: Links) -> Self {
        Self {
            links,
            ..Self::default()
        }
    }

    /// Replaces everything from this byte on. A place that does not exist changes nothing, because
    /// the whole text arrives later anyway.
    pub fn update(&mut self, from: usize, text: &str) {
        if !self.source.is_char_boundary(from) {
            return;
        }
        self.source.truncate(from);
        self.source.push_str(text);
        if from < self.end {
            self.start_again();
        }
        self.is_old = true;
    }

    pub fn clear(&mut self) {
        self.source.clear();
        self.start_again();
        self.is_held = false;
    }

    /// Whether anything is visible.
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Keeps the lines as they are, or lets them grow again.
    pub fn hold(&mut self, holds: bool) {
        self.is_held = holds;
    }

    fn start_again(&mut self) {
        self.links.replace(&self.open_links);
        self.links.replace(&self.finished_links);
        self.open_links.clear();
        self.finished_links.clear();
        self.lines.clear();
        (self.finished, self.end) = (0, 0);
        self.is_old = true;
    }

    /// Brings the lines up to date.
    pub fn format(&mut self, width: usize) {
        let task_changes = self.links.task_changes();
        if self.width != width {
            self.width = width;
            self.start_again();
        } else if self.is_held && !self.lines.is_empty() {
            return;
        } else if self.task_changes != task_changes {
            self.start_again();
        } else if !self.is_old {
            return;
        }
        self.task_changes = task_changes;
        self.is_old = false;
        self.links.replace(&self.open_links);
        self.open_links.clear();
        self.lines.truncate(self.finished);
        let rest = &self.source[self.end..];
        let split = match has_definition(rest) {
            // It can belong to a link in any block.
            true if self.end > 0 => {
                self.start_again();
                self.is_old = false;
                0
            }
            true => 0,
            false => last_block(rest),
        };
        if split > 0 {
            let block = self.source[self.end..self.end + split].to_owned();
            let numbers = self.add(&block, false);
            self.finished_links.extend(numbers);
            self.finished = self.lines.len();
            self.end += split;
        }
        let rest = self.source[self.end..].to_owned();
        let has_open_number = rest.ends_with(|c: char| c.is_ascii_digit());
        self.open_links = self.add(&prepare(&rest), has_open_number);
    }

    /// Adds a part of the text, and returns its links.
    fn add(&mut self, source: &str, has_open_number: bool) -> Vec<u32> {
        if source.trim().is_empty() {
            return Vec::new();
        }
        #[cfg(test)]
        {
            self.formatted += source.len();
        }
        let Text { lines, links, .. } = format(source, self.width, &self.links, has_open_number);
        if self.finished > 0 {
            // The empty lines between two blocks are in neither of them.
            let before = &self.source[..self.end];
            let empty = before.len() - before.trim_end_matches('\n').len();
            let empty = empty.saturating_sub(1);
            self.lines.extend((0..empty).map(|_| Line::default()));
        }
        self.lines.extend(lines.iter().cloned());
        links
    }

    pub fn lines(&self) -> &[Line<'static>] {
        &self.lines
    }
}

/// Where the last block starts that begins after an empty line and can belong to nothing before
/// it. What is before that place looks the same whatever follows.
fn last_block(text: &str) -> usize {
    let mut open: Option<Fence> = None;
    let (mut found, mut start) = (0, 0);
    let mut is_after_gap = false;
    for line in text.split_inclusive('\n') {
        let begins = line.chars().next();
        // Items and indented lines can belong to the list above the gap.
        let is_new = begins.is_some_and(|c| {
            c.is_alphabetic() || matches!(c, '#' | '`' | '|') || line.starts_with("**")
        });
        if is_after_gap && open.is_none() && is_new && line.ends_with('\n') {
            found = start;
        }
        if open.is_none() && begins == Some('<') {
            // HTML can go on after an empty line.
            break;
        }
        if let Some(fence) = fence(line, open) {
            open = if open.is_some() { None } else { Some(fence) };
        }
        is_after_gap = line.trim().is_empty();
        start += line.len();
    }
    found
}

/// Whether a line says where a link leads that stands somewhere else.
fn has_definition(text: &str) -> bool {
    let mut lines = text.lines();
    lines.any(|line| line.trim_start().starts_with('[') && line.contains("]:"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::Markdown;

    const TEXT: &str = "# Plan\n\nSome **bold text** and `code`, see [the docs](https://a.example/x) \
        or https://b.example.\nThe next line, 2 * 3 * 4.\n\n\n1. One\n   - nested **item**\n\n\
        2. Two\n\nAfter the list.\n\n> A quote\n> goes on\n\n```rust\nfn main() {\n\n    \
        let x = 1;\n}\n```\n\n| Order | What it is |\n|:--|--:|\n| 1 | **new** |\n| 20 | a `b` |\n\n\
        ---\n- [x] done\n- [ ] open\n\n## End 🎉\n\n~~~\nplain\n~~~\nSee [later].\n\n[later]: https://c.example\n";

    fn shown(lines: &[Line<'_>]) -> Vec<String> {
        lines.iter().map(ToString::to_string).collect()
    }

    fn whole(source: &str, width: usize) -> Vec<String> {
        shown(&Markdown::default().format(source, width))
    }

    #[test]
    fn a_text_in_pieces_looks_like_the_whole_one() {
        for width in [16, 40, 100] {
            for step in [1, 7, 50] {
                let mut growing = Growing::default();
                let characters: Vec<_> = TEXT.chars().collect();
                let mut source = String::new();
                for piece in characters.chunks(step) {
                    let piece: String = piece.iter().collect();
                    growing.update(source.len(), &piece);
                    source.push_str(&piece);
                    growing.format(width);
                    // Dividing it into blocks changes nothing.
                    let expected = whole(&prepare(&source), width);
                    assert_eq!(shown(growing.lines()), expected, "{source:?}");
                }
                assert_eq!(shown(growing.lines()), whole(TEXT, width));
            }
        }
    }

    #[test]
    fn a_number_becomes_a_link_when_it_is_complete() {
        use choreographer_core::graph::TaskId;
        let links = Links::default();
        links.know_tasks([TaskId(8), TaskId(85)].into_iter());
        let mut growing = Growing::new(links.clone());
        let mut seen = Vec::new();
        for (at, character) in "See **task 85**, #8 now".char_indices() {
            growing.update(at, character.encode_utf8(&mut [0; 4]));
            growing.format(40);
            let spans = growing.lines().iter().flat_map(|line| line.spans.iter());
            let marks = spans.filter_map(|span| span.style.underline_color);
            let tasks: Vec<_> = marks.filter_map(|m| links.task(m)).map(|t| t.0).collect();
            if seen.last() != Some(&tasks) {
                seen.push(tasks);
            }
        }
        assert_eq!(seen, [vec![], vec![85], vec![85, 8]]);
        // The text on the screen follows the plan, although nothing is added to it.
        links.know_tasks([TaskId(8)].into_iter());
        growing.format(40);
        assert_eq!(growing.open_links.len(), 1);
    }

    #[test]
    fn open_code_and_tables_look_right_from_the_start() {
        let mut growing = Growing::default();
        let mut seen: Vec<Vec<String>> = Vec::new();
        let text = "Look:\n\n```rust\nlet a = 1;\n```\n\n| A | B |\n|---|---|\n| 1 | 2 |\n";
        for (at, character) in text.char_indices() {
            growing.update(at, character.encode_utf8(&mut [0; 4]));
            growing.format(40);
            let lines = shown(growing.lines());
            // No sign of Markdown is ever visible.
            assert!(!lines.iter().any(|line| line.contains(['`', '|'])));
            if seen.last() != Some(&lines) {
                // Nothing moves up again, and what is there stays.
                assert!(seen.last().is_none_or(|last| last.len() <= lines.len()));
                seen.push(lines);
            }
        }
        let bar = |line: &String| line.starts_with('\u{2502}');
        let code = seen.iter().find(|lines| lines.iter().any(bar)).unwrap();
        assert_eq!(code[..2], ["Look:", ""], "the first line of the block");
        let is_table = |line: &String| line.contains('\u{253c}');
        assert!(seen.last().unwrap().iter().any(is_table));
    }

    #[test]
    fn a_long_text_costs_no_more_with_each_piece() {
        let mut growing = Growing::default();
        let paragraph = "Some words with a [link](https://a.example) here.\n\n";
        let mut length = 0;
        let mut costs = Vec::new();
        for _ in 0..500 {
            for piece in [&paragraph[..20], &paragraph[20..]] {
                let before = growing.formatted;
                growing.update(length, piece);
                length += piece.len();
                growing.format(60);
                costs.push(growing.formatted - before);
            }
        }
        assert!(costs.iter().all(|cost| *cost <= 3 * paragraph.len()));
        // The links that are not shown any more are gone, and a button keeps its number.
        assert_eq!(growing.finished_links.len() + growing.open_links.len(), 500);
        growing.update(length, "```\na");
        growing.format(60);
        let button = growing.open_links.clone();
        growing.update(length + 5, "b");
        growing.format(60);
        assert_eq!(growing.open_links, button);
        // Nothing is left of a text that was replaced.
        growing.update(0, "New");
        growing.format(60);
        assert_eq!(shown(growing.lines()), ["New"]);
        assert!(growing.finished_links.is_empty() && growing.open_links.is_empty());
    }
}
