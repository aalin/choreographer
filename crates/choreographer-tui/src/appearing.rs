//! Which messages of the conversation are new and appear softly. `view/chat.rs` draws them.
//!
//! Like the slides, this belongs to drawing: each drawing compares the conversation with the one
//! before. A message has its place and its text at once, and only its colors come from those of the
//! background. So everything that depends on its text works from the first frame.

use crate::animation::{Animations, Movement};
use crate::app::{WRITING, sent};
use crate::graphics;
use crate::theme::{self, Color};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

/// How long a new message takes to appear.
const DURATION: Duration = Duration::from_millis(250);
/// If more than this arrive within [`DURATION`], all of them are there at once.
const MOST: usize = 3;

#[derive(Debug, Default)]
pub struct Appearing {
    /// Whether this frame and the one before show the conversation.
    is_drawn: Cell<bool>,
    was_drawn: Cell<bool>,
    state: RefCell<State>,
}

#[derive(Debug, Default)]
struct State {
    /// What the last drawing showed. Nothing if the next one is the first.
    known: Option<Known>,
    /// Messages that the user has already seen with another number.
    renamed: Vec<i64>,
    /// When the latest messages arrived.
    arrived: Vec<Instant>,
    /// The messages that appear, from 0 to 1.
    movements: Vec<(i64, Movement)>,
}

/// The highest numbers of a conversation. What the daemon loads later from its start is not new.
#[derive(Debug, Clone, Copy, Default)]
struct Known {
    message: i64,
    sent: i64,
    is_writing: bool,
}

impl Known {
    fn contains(&self, id: i64) -> bool {
        match id {
            WRITING => self.is_writing,
            sent::FIRST.. => id <= self.sent,
            _ => id <= self.message,
        }
    }

    fn add(&mut self, id: i64) {
        match id {
            WRITING => self.is_writing = true,
            sent::FIRST.. => self.sent = self.sent.max(id),
            _ => self.message = self.message.max(id),
        }
    }
}

impl Appearing {
    /// The daemon has sent everything, at the start or after a new connection. Nothing in it is
    /// new.
    pub fn opened(&self) {
        self.state.take();
    }

    /// Call this before each drawing, also if it does not show the conversation.
    pub fn start_frame(&self) {
        self.was_drawn.set(self.is_drawn.take());
    }

    /// A message has another number from now on. If the user has seen it, it is not new.
    pub fn rename(&self, from: i64, to: i64) {
        let mut state = self.state.borrow_mut();
        let Some(known) = state.known.as_mut().filter(|known| known.contains(from)) else {
            return;
        };
        if from == WRITING {
            // What the planner writes next is another message.
            known.is_writing = false;
        }
        state.renamed.push(to);
        for (id, _) in &mut state.movements {
            if *id == from {
                *id = to;
            }
        }
    }

    /// Finds what is new since the last drawing. `entries` are the numbers of all messages, and
    /// whether they are visible. Without a time, nothing may move.
    pub fn advance(&self, entries: impl Iterator<Item = (i64, bool)>, now: Option<Instant>) {
        self.is_drawn.set(true);
        let mut state = self.state.borrow_mut();
        let before = state.known.take().filter(|_| self.was_drawn.get());
        let renamed = std::mem::take(&mut state.renamed);
        let mut known = Known {
            is_writing: false,
            ..before.unwrap_or_default()
        };
        let mut new = Vec::new();
        for (id, is_visible) in entries {
            known.add(id);
            let was_known = before.is_none_or(|before| before.contains(id));
            if !was_known && !renamed.contains(&id) {
                new.push((id, is_visible));
            }
        }
        state.known = Some(known);
        let Some(now) = now.filter(|_| before.is_some()) else {
            state.arrived.clear();
            state.movements.clear();
            return;
        };
        state.arrived.retain(|arrived| now < *arrived + DURATION);
        state.movements.retain(|(_, one)| !one.is_over(now));
        for (id, is_visible) in new {
            state.arrived.push(now);
            if is_visible {
                let movement = Movement::new(0.0, 1.0, now, DURATION);
                state.movements.push((id, movement));
            }
        }
        if state.arrived.len() > MOST {
            state.movements.clear();
        }
    }

    /// Changes the colors of a message that is drawn already, if it still appears, and asks for the
    /// next frame. `behind` is the color of the pane.
    pub fn draw(
        &self,
        buffer: &mut Buffer,
        id: i64,
        area: Rect,
        behind: Color,
        animations: &Animations,
    ) {
        let state = self.state.borrow();
        let mut movements = state.movements.iter();
        let movement = movements.find(|(moving, _)| *moving == id);
        let (Some((_, movement)), Some(now)) = (movement, animations.now()) else {
            return;
        };
        movement.request(animations);
        let strength = movement.at(now);
        for position in area.intersection(buffer.area).positions() {
            let cell = &mut buffer[position];
            // The color of the text in a preview is the number of its image.
            if !graphics::is_placeholder(cell.symbol()) {
                theme::appear(cell, behind, strength);
            }
        }
    }
}

#[cfg(test)]
mod tests;
