//! Which part of a text is visible. Drawing decides it, because only it knows the size.

use std::cell::{Cell, RefCell};

/// The position in a text that grows at its end, such as a conversation. It shows the newest
/// lines until the user scrolls back. After that the text stays where it is.
#[derive(Debug, Default)]
pub struct Follow {
    /// The entry at the top and the line in it. Nothing if the newest lines are shown.
    top: Cell<Option<(i64, usize)>>,
    /// The text does not move by itself. If it was at the end before, this is where that was.
    held: Cell<Option<Option<(i64, usize)>>>,
    /// How far the user moved since the last drawing. A positive step shows what is further down.
    step: Cell<isize>,
    /// The next drawing begins with this line of the whole text, or shows the end.
    line: Cell<Option<usize>>,
    /// What was at the top of the last drawing, also at the end of the text.
    seen: Cell<Option<(i64, usize)>>,
}

impl Follow {
    /// Keeps what is at the top there, although the length of an entry is about to change.
    pub fn hold(&self) {
        self.top.set(self.seen.get());
    }

    pub fn reset(&self) {
        self.seen.set(None);
        self.top.set(None);
        self.step.set(0);
        self.line.set(None);
    }

    /// Shows a line of an entry near the top, with a little of what is before it.
    pub fn go_to(&self, entry: i64, line: usize) {
        const BEFORE: isize = 2;
        self.held.set(None);
        self.line.set(None);
        self.top.set(Some((entry, line)));
        self.step.set(-BEFORE);
    }

    /// Keeps the text where it is while something new arrives, or lets it go on afterwards.
    pub fn hold_while(&self, holds: bool) {
        if holds == self.held.get().is_some() {
            return;
        }
        if holds {
            let end = self.seen.get().filter(|_| self.top.get().is_none());
            self.held.set(Some(end));
            self.top.set(self.top.get().or(end));
        } else if self
            .held
            .take()
            .flatten()
            .is_some_and(|end| self.top.get() == Some(end))
        {
            // Nobody has scrolled.
            self.top.set(None);
        }
    }

    /// An entry has another number from now on.
    pub fn rename(&self, from: i64, to: i64) {
        let renamed = |(entry, line)| (if entry == from { to } else { entry }, line);
        self.top.set(self.top.get().map(renamed));
        self.seen.set(self.seen.get().map(renamed));
        self.held.set(self.held.get().map(|end| end.map(renamed)));
    }

    /// Shows a line of the whole text at the top.
    pub fn show_line(&self, line: usize) {
        self.line.set(Some(line));
        self.step.set(0);
        // The user has scrolled, so the text does not go back to where it was.
        self.held.set(self.held.get().map(|_| None));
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
        let first = self.line.take().map_or(first, |line| line.min(hidden));
        let first = first.saturating_add_signed(self.step.take()).min(hidden);
        let mut start = 0;
        let mut at = |(entry, lines): &(i64, usize)| {
            start += lines;
            (first < start).then(|| (*entry, first + lines - start))
        };
        let top = entries.iter().find_map(&mut at);
        self.seen.set(top);
        let is_held = self.held.get().is_some();
        self.top.set(top.filter(|_| is_held || first < hidden));
        first
    }
}

/// Where the thumb of a scrollbar with `height` cells starts, and how long it is. Nothing if
/// everything is visible. It only touches an end if there is nothing more in that direction.
pub fn thumb(first: usize, visible: usize, count: usize, height: usize) -> Option<(usize, usize)> {
    if height == 0 || visible >= count {
        return None;
    }
    let hidden = count - visible;
    let size = (visible * height / count).clamp(1, height.saturating_sub(1).max(1));
    let free = height - size;
    let first = first.min(hidden);
    let mut start = first * free / hidden;
    if free >= 2 && first > 0 && first < hidden {
        start = start.clamp(1, free - 1);
    }
    Some((start, size))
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

    pub fn show_line(&self, line: usize) {
        self.top.set(line);
    }

    pub fn next_page(&self) {
        self.move_by(self.height.get() as isize);
    }

    /// Like [`Self::next_page`] for a text that was read, which starts again after its end.
    pub fn turn_page(&self) {
        if self.top.get() + self.height.get() >= self.seen.get() {
            self.top.set(0);
        } else {
            self.next_page();
        }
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
    fn an_entry_that_grows_does_not_move_the_text() {
        let follow = Follow::default();
        let entries = |lines| [(1, 5), (2, lines), (3, 5)];
        assert_eq!(follow.first(&entries(5), 8), 7);
        follow.hold();
        assert_eq!(follow.first(&entries(50), 8), 7);
        assert_eq!(
            follow.first(&entries(50), 8),
            7,
            "it does not follow the end"
        );
        follow.hold();
        assert_eq!(follow.first(&entries(5), 8), 7);
        let longer = [(1, 5), (2, 5), (3, 5), (4, 5)];
        assert_eq!(follow.first(&longer, 8), 12, "it is at the end again");
    }

    #[test]
    fn the_thumb_shows_the_position() {
        assert_eq!(thumb(0, 10, 10, 10), None);
        assert_eq!(thumb(0, 10, 0, 10), None);
        assert_eq!(thumb(0, 10, 40, 10), Some((0, 2)));
        assert_eq!(thumb(15, 10, 40, 10), Some((4, 2)));
        assert_eq!(thumb(30, 10, 40, 10), Some((8, 2)));
        assert_eq!(thumb(0, 10, 11, 10), Some((0, 9)));
        assert_eq!(thumb(1, 10, 11, 10), Some((1, 9)));
        assert_eq!(thumb(1, 10, 9000, 10), Some((1, 1)), "not at the start");
        assert_eq!(thumb(8989, 10, 9000, 10), Some((8, 1)), "not at the end");
        for (height, count) in (0..12).flat_map(|h| (0..40).map(move |c| (h, c))) {
            for first in 0..count + 2 {
                if let Some((start, size)) = thumb(first, height, count, height) {
                    assert!(size > 0 && start + size <= height);
                }
            }
        }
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
