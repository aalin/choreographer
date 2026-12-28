//! Which part of a text is visible. Drawing decides it, because only it knows the size.

use std::cell::{Cell, RefCell};

/// The position in a text that grows at its end, such as a conversation. It shows the newest
/// lines until the user scrolls back. After that the text stays where it is.
#[derive(Debug, Default)]
pub struct Follow {
    /// The entry at the top and the line in it. Nothing if the newest lines are shown.
    top: Cell<Option<(i64, usize)>>,
    /// How far the user moved since the last drawing. A positive step shows what is further down.
    step: Cell<isize>,
}

impl Follow {
    pub fn reset(&self) {
        self.top.set(None);
        self.step.set(0);
    }

    pub fn move_by(&self, step: isize) {
        self.step.set(self.step.get().saturating_add(step));
    }

    /// Returns the first visible line. Every entry has a number, which grows and never changes,
    /// and a count of lines.
    pub fn first(&self, entries: &[(i64, usize)], height: usize) -> usize {
        let count: usize = entries.iter().map(|(_, lines)| lines).sum();
        let hidden = count.saturating_sub(height);
        let first = self.top.get().map_or(hidden, |(top, offset)| {
            let mut start = 0;
            for (entry, lines) in entries {
                if *entry == top {
                    return start + offset.min(lines.saturating_sub(1));
                }
                // Old entries are dropped at some point.
                if *entry > top {
                    return start;
                }
                start += lines;
            }
            hidden
        });
        let first = first.saturating_add_signed(self.step.take()).min(hidden);
        let mut start = 0;
        let mut at = |(entry, lines): &(i64, usize)| {
            start += lines;
            (first < start).then(|| (*entry, first + lines - start))
        };
        let top = entries.iter().find_map(&mut at);
        self.top.set(top.filter(|_| first < hidden));
        first
    }
}

/// A text that the user has to see completely before deciding about it.
#[derive(Debug, Default)]
pub struct Reading {
    text: RefCell<String>,
    width: Cell<usize>,
    /// The first visible line, and how many are visible.
    top: Cell<usize>,
    height: Cell<usize>,
    /// How many lines from the start on were visible at some time.
    seen: Cell<usize>,
    is_complete: Cell<bool>,
}

impl Reading {
    /// Records that a part of the text is drawn, and returns its first line. `count` is the
    /// number of lines at this width.
    pub fn show(&self, text: &str, width: usize, count: usize, height: usize) -> usize {
        let is_new = *self.text.borrow() != text;
        if is_new {
            text.clone_into(&mut self.text.borrow_mut());
            self.is_complete.set(false);
        }
        if is_new || self.width.replace(width) != width {
            self.width.set(width);
            self.top.set(0);
            self.seen.set(0);
        }
        self.height.set(height);
        let top = self.top.get().min(count.saturating_sub(height));
        self.top.set(top);
        if height > 0 && width > 0 {
            if top <= self.seen.get() {
                self.seen
                    .set(self.seen.get().max((top + height).min(count)));
            }
            if self.seen.get() >= count {
                self.is_complete.set(true);
            }
        }
        top
    }

    /// Whether the user could read all of exactly this text.
    pub fn is_complete(&self, text: &str) -> bool {
        self.is_complete.get() && *self.text.borrow() == text
    }

    /// Whether anything is visible at all.
    pub fn is_visible(&self) -> bool {
        self.height.get() > 0
    }

    pub fn move_by(&self, step: isize) {
        self.top.set(self.top.get().saturating_add_signed(step));
    }

    pub fn next_page(&self) {
        self.move_by(self.height.get() as isize);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(from: i64, to: i64) -> Vec<(i64, usize)> {
        (from..to).map(|entry| (entry, 2)).collect()
    }

    #[test]
    fn new_and_dropped_entries_do_not_move_a_text_that_was_scrolled_back() {
        let follow = Follow::default();
        assert_eq!(follow.first(&entries(0, 10), 4), 16);
        assert_eq!(follow.first(&entries(0, 11), 4), 18, "it follows");
        follow.move_by(-3);
        assert_eq!(follow.first(&entries(0, 11), 4), 15);
        assert_eq!(follow.first(&entries(0, 20), 4), 15);
        assert_eq!(follow.first(&entries(5, 25), 4), 5);
        assert_eq!(follow.first(&entries(9, 30), 4), 0, "it is gone");
        // Back at the end, it follows again.
        follow.move_by(isize::MAX);
        assert_eq!(follow.first(&entries(9, 30), 4), 38);
        assert_eq!(follow.first(&entries(9, 31), 4), 40);
        follow.move_by(isize::MIN);
        assert_eq!(follow.first(&entries(9, 31), 4), 0);
        assert_eq!(follow.first(&[], 4), 0);
    }

    #[test]
    fn a_text_is_read_when_every_line_was_visible() {
        let reading = Reading::default();
        reading.show("a", 80, 10, 4);
        // Skipping a part does not count.
        reading.move_by(6);
        assert_eq!(reading.show("a", 80, 10, 4), 6);
        assert!(!reading.is_complete("a"));
        reading.move_by(-3);
        reading.show("a", 80, 10, 4);
        reading.move_by(3);
        reading.show("a", 80, 10, 4);
        assert!(reading.is_complete("a") && !reading.is_complete("b"));
        reading.show("a", 40, 20, 4);
        assert!(reading.is_complete("a"), "another width hides nothing");
        reading.show("b", 40, 20, 4);
        assert!(!reading.is_complete("b"));
        // Another width breaks the lines in other places, so it starts again.
        reading.next_page();
        reading.show("b", 40, 20, 4);
        assert_eq!(reading.show("b", 80, 10, 4), 0);
        reading.show("c", 80, 1, 0);
        assert!(!reading.is_complete("c"), "nothing was visible");
    }
}
