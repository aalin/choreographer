//! The text that the planner writes now, before its whole message arrives.

use crate::text;
use choreographer_core::protocol::PlannerNow;
use std::time::{Duration, Instant};

/// The time between two updates for the clients.
const INTERVAL: Duration = Duration::from_millis(50);

/// A step on the way to a whole message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Something new begins. What was written before without a whole message does not count.
    New,
    /// The next piece of the text. It can end anywhere, also inside a control sequence.
    Piece(String),
    /// The answer ended too early. The whole message, if there was one, is not complete.
    Cut,
}

/// What the planner does in its turn, as clients show it.
#[derive(Debug, Default)]
pub struct Writing {
    /// What clients should have. It ends with the current line without its last changes.
    text: String,
    /// Where the current line starts. What is before it never changes.
    fixed: usize,
    /// The current line as it was written. Its control sequences may not be complete.
    line: String,
    /// The first place where clients have something else.
    changed: Option<usize>,
    sent: Option<Instant>,
    /// The message that was stored for the text that came last.
    stored: Option<i64>,
    /// The agent reports pieces, so it says when it goes on after a message.
    has_pieces: bool,
    /// What it does while it writes nothing. Nothing after a message, until something follows.
    does: Option<(Option<String>, i64)>,
}

impl Writing {
    /// Begins a new text. If clients have seen a part of the last one, it disappears.
    pub fn restart(&mut self) {
        self.stored = None;
        if !self.text.is_empty() {
            self.changed = Some(0);
        }
        self.text.clear();
        self.line.clear();
        self.fixed = 0;
    }

    pub fn add(&mut self, piece: &str) {
        self.has_pieces = true;
        for part in piece.split_inclusive('\n') {
            self.changed = Some(self.changed.map_or(self.fixed, |at| at.min(self.fixed)));
            self.line.push_str(part);
            if part.ends_with('\n') {
                self.read_line();
                self.line.clear();
                self.fixed = self.text.len();
            }
        }
    }

    /// Brings the end of the text up to date. A control sequence never goes on in the next line, so
    /// the lines can be cleaned one by one.
    fn read_line(&mut self) {
        self.text.truncate(self.fixed);
        let line = text::clean(&self.line);
        // The whole message has no empty lines at its start either.
        let line = match self.fixed {
            0 => line.trim_start(),
            _ => &line,
        };
        self.text.push_str(line);
    }

    /// The whole message was stored. Clients replace the text by it.
    pub fn complete(&mut self, message: i64) {
        self.restart();
        self.changed = None;
        self.stored = Some(message);
    }

    /// The stored message that turns out to be incomplete.
    pub fn stored(&self) -> Option<i64> {
        self.stored
    }

    /// The text whose whole message never came.
    pub fn unfinished(&mut self) -> Option<String> {
        self.read_line();
        let text = self.text.trim();
        (!text.is_empty()).then(|| text.to_owned())
    }

    /// What clients do not have yet: from which byte on the text is new, and the new part. Or how
    /// long they have to wait for it, if they got something just now.
    pub fn update(&mut self, now: Instant) -> Option<Result<(usize, String), Duration>> {
        let from = self.changed?;
        let passed = self.sent.map(|sent| now.saturating_duration_since(sent));
        if let Some(left) = passed.and_then(|passed| INTERVAL.checked_sub(passed))
            && !left.is_zero()
        {
            return Some(Err(left));
        }
        self.read_line();
        self.changed = None;
        self.sent = Some(now);
        Some(Ok((from, self.text[from..].to_owned())))
    }

    /// Remembers what the planner does, and since when. Returns whether it is new.
    pub fn does(&mut self, running: Option<String>, since: i64) -> bool {
        let still_thinks = running.is_none() && matches!(self.does, Some((None, _)));
        let next = Some((running, since));
        if still_thinks || self.does == next {
            return false;
        }
        self.does = next;
        true
    }

    /// Whether nothing is known about what follows the last message.
    pub fn is_quiet(&self) -> bool {
        self.does.is_none()
    }

    /// After a message that arrived in pieces, the agent says when it goes on. Until then there is
    /// nothing to show, because it is mostly the last message. Returns whether this is so.
    pub fn rest(&mut self) -> bool {
        self.does = None;
        self.has_pieces
    }

    pub fn now(&self) -> Option<PlannerNow> {
        let (running, since) = self.does.clone()?;
        Some(PlannerNow { running, since })
    }

    /// The text that clients have, or get with the next update.
    pub fn text(&self) -> &str {
        &self.text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a client has after all pieces, if it gets an update after each, and how often it got
    /// one.
    fn received(pieces: &[&str]) -> String {
        let (mut writing, mut now) = (Writing::default(), Instant::now());
        let mut client = String::new();
        for piece in pieces {
            writing.add(piece);
            now += INTERVAL;
            if let Some(update) = writing.update(now) {
                let (from, text) = update.unwrap();
                client.truncate(from);
                client.push_str(&text);
            }
            assert!(!client.contains('\u{1b}'), "{client:?}");
            assert_eq!(client, writing.text());
        }
        client
    }

    #[test]
    fn pieces_can_end_anywhere() {
        for whole in [
            "\n\n  A \u{1b}[1;31mred\u{1b}[0m word\r\nand\u{1b}]0;title\u{7} more\n",
            " 10%\r 50%\r100%\ndone\u{1b}[",
            "e\u{301} 日本 👩\u{200d}💻\n\n\n| a | b |\n\u{1b}]8;;https://a.example\u{1b}\\link",
            "a\u{1b}]0;never ends\nb",
        ] {
            let characters: Vec<_> = whole.chars().map(String::from).collect();
            let pieces: Vec<_> = characters.iter().map(String::as_str).collect();
            let expected = text::clean(whole);
            assert_eq!(received(&pieces).trim_end(), expected.trim(), "{whole:?}");
            for (at, _) in whole.char_indices() {
                let (start, end) = whole.split_at(at);
                assert_eq!(received(&[start, end]).trim_end(), expected.trim());
            }
        }
    }

    #[test]
    fn many_pieces_become_few_updates() {
        let mut writing = Writing::default();
        let start = Instant::now();
        assert_eq!(writing.update(start), None);
        let mut updates = 0;
        for piece in 0..1000 {
            writing.add("word ");
            let now = start + Duration::from_millis(piece);
            updates += usize::from(matches!(writing.update(now), Some(Ok(_))));
        }
        assert_eq!(updates, 20);
        // Nothing gets lost: the rest comes a little later.
        let now = start + Duration::from_millis(999);
        let left = writing.update(now).unwrap().unwrap_err();
        let (from, rest) = writing.update(now + left).unwrap().unwrap();
        assert_eq!(from + rest.len(), 5000);
        assert_eq!(writing.update(now + left), None);
    }

    #[test]
    fn a_new_text_replaces_the_one_before() {
        let (mut writing, start) = (Writing::default(), Instant::now());
        writing.add("Lost");
        writing.update(start);
        // The provider was overloaded, and the answer begins again.
        writing.restart();
        writing.add("Again");
        let update = writing.update(start + INTERVAL);
        assert_eq!(update, Some(Ok((0, "Again".into()))));
        assert_eq!(writing.unfinished().as_deref(), Some("Again"));
        writing.complete(7);
        assert_eq!((writing.stored(), writing.unfinished()), (Some(7), None));
        assert_eq!(writing.update(start + INTERVAL * 2), None);
        writing.restart();
        assert_eq!(writing.stored(), None);
    }
}
