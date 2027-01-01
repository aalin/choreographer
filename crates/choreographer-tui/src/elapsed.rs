//! The times that count up by themselves, such as `12m` after the state of a task.
//!
//! What draws a time marks it with [`counting`]. When the frame is complete, [`settle`] looks for
//! the marks. So a time that is scrolled away or covered needs no drawing, and the others need it
//! only when their text changes. This is no movement, so it does not depend on the animations.

use crate::app::App;
use crate::theme;
use choreographer_core::times;
use ratatui::buffer::{Buffer, Cell};
use ratatui::style::Style;
use std::cell::{Cell as Shared, RefCell};
use std::time::Duration;

#[derive(Debug, Default)]
pub struct Elapsed {
    /// When the marked texts of this frame change, in milliseconds since the Unix epoch.
    changes: RefCell<Vec<i64>>,
    /// When the first visible one changes.
    next: Shared<Option<i64>>,
}

impl Elapsed {
    /// Call this before each drawing.
    pub fn start_frame(&self) {
        self.changes.borrow_mut().clear();
        self.next.set(None);
    }

    /// How long no visible time changes.
    pub fn idle(&self, now: i64) -> Option<Duration> {
        let left = self.next.get()? - now;
        Some(Duration::from_millis(left.max(0) as u64))
    }
}

/// Marks the text of a duration that grows, as the color of an underline that nobody sees. The mark
/// is the place of its time in a list. Links use other colors, and a moving sign uses 0.
pub fn counting(app: &App, duration: i64) -> Style {
    let at = (app.clock)() + times::until_next(duration);
    let mut changes = app.elapsed.changes.borrow_mut();
    let index = changes.iter().position(|known| *known == at);
    let index = index.unwrap_or_else(|| {
        if changes.len() < usize::from(u8::MAX) {
            changes.push(at);
        } else if let Some(last) = changes.last_mut() {
            // Too many for a mark of their own, so they share the earliest time.
            *last = at.min(*last);
        }
        changes.len() - 1
    });
    theme::counting(index as u8)
}

/// Removes all marks, and remembers when the first of these times changes.
pub fn settle(buffer: &mut Buffer, app: &App) {
    let changes = app.elapsed.changes.borrow();
    let mut next: Option<i64> = None;
    for cell in &mut buffer.content {
        let Some(place) = theme::counted(cell.underline_color) else {
            continue;
        };
        cell.underline_color = Cell::EMPTY.underline_color;
        let at = changes.get(place).copied();
        next = next.into_iter().chain(at).min();
    }
    app.elapsed.next.set(next);
}

#[cfg(test)]
mod tests;
