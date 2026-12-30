//! The whole width for a review that the user opens, until they leave it.
//!
//! [`Panes`](crate::panes::Panes) knows which sides make room. This decides when.

use super::{App, View};
use crate::panes::Columns;
use ratatui::crossterm::event::KeyCode;

impl App {
    /// The user has opened something on purpose. If that is a review, it gets the whole width.
    pub(super) fn widen_review(&mut self) {
        if self.view() == View::Review && self.panes.columns.get() != Columns::One {
            self.wide = self.work().map(|work| work.id);
            self.panes.make_room();
        }
    }

    /// Brings back the panes when the review is not open any more, for whatever reason. What
    /// covers all panes changes nothing until it is closed.
    pub(super) fn check_wide(&mut self) {
        if self.wide.is_none() || self.covers_panes() {
            return;
        }
        let work = self.work().map(|work| work.id);
        if self.view() != View::Review || work != self.wide {
            self.end_wide();
        }
    }

    /// Switches between the whole width and the normal panes.
    pub(super) fn wide_key(&mut self, key: KeyCode) -> bool {
        if key != KeyCode::Char('z') || self.wide_hint().is_none() {
            return false;
        }
        if self.panes.is_middle_alone() {
            self.end_wide();
        } else {
            self.widen_review();
        }
        true
    }

    /// What the key does for the review in the middle, or nothing if it would change nothing.
    pub fn wide_hint(&self) -> Option<&'static str> {
        if self.panes.columns.get() == Columns::One {
            return None;
        }
        match self.panes.is_middle_alone() {
            true => self.panes.can_end_room().then_some("show panes"),
            false => Some("whole width"),
        }
    }

    fn end_wide(&mut self) {
        self.wide = None;
        self.panes.end_room();
    }
}

#[cfg(test)]
mod tests;
