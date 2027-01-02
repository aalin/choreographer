//! The whole width for a review that the user opens, or for the graph, until they leave it.
//!
//! [`Panes`](crate::panes::Panes) knows which sides make room. This decides when.

use super::{App, View};
use crate::panes::Columns;
use choreographer_core::assignment::AssignmentId;
use choreographer_texts::tui as texts;
use ratatui::crossterm::event::KeyCode;

/// What has the whole width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wide {
    Review(AssignmentId),
    Graph,
}

impl App {
    /// The user has opened something on purpose. If that is a review, it gets the whole width.
    pub(super) fn widen_review(&mut self) {
        if self.view() == View::Review && self.panes.columns.get() != Columns::One {
            self.wide = self.work().map(|work| Wide::Review(work.id));
            self.panes.make_room();
        }
    }

    /// Brings back the panes when the review or the graph is not open any more, for whatever
    /// reason, or when another pane is visible beside the graph. What covers all panes changes
    /// nothing until it is closed.
    pub(super) fn check_wide(&mut self) {
        if self.wide.is_none() || self.covers_panes() {
            return;
        }
        let is_open = match self.wide {
            Some(Wide::Graph) => {
                let is_one = self.panes.columns.get() == Columns::One;
                self.view() == View::Graph && (is_one || self.panes.is_middle_alone())
            }
            wide => {
                let work = self.work().map(|work| Wide::Review(work.id));
                self.view() == View::Review && work == wide
            }
        };
        if !is_open {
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
            true => self
                .panes
                .can_end_room()
                .then_some(texts::key_hints::SHOW_PANES),
            false => Some(texts::key_hints::WHOLE_WIDTH),
        }
    }

    /// The graph has been opened. It fills the window if it did so the last time.
    pub(super) fn widen_graph(&mut self) {
        // The graph has taken the place of the review.
        if matches!(self.wide, Some(Wide::Review(_))) {
            self.end_wide();
        }
        if self.graph_view.fills_window && self.graph_fills() == Some(false) {
            self.wide = Some(Wide::Graph);
            self.panes.make_room();
        }
    }

    /// Whether the graph has the whole window. Nothing if there is no other pane to hide or show.
    pub fn graph_fills(&self) -> Option<bool> {
        if self.panes.columns.get() == Columns::One || self.view() != View::Graph {
            return None;
        }
        match self.wide == Some(Wide::Graph) {
            true => self.panes.can_end_room().then_some(true),
            false => (!self.panes.is_middle_alone()).then_some(false),
        }
    }

    /// Gives the graph the whole window, or brings back the panes.
    pub(super) fn toggle_full_graph(&mut self) {
        if !self.leave_full_graph() {
            self.graph_view.fills_window = true;
            self.widen_graph();
        }
    }

    /// Returns whether the graph had the whole window. The next time, it opens beside the panes.
    pub(super) fn leave_full_graph(&mut self) -> bool {
        let is_full = !self.covers_panes() && self.graph_fills() == Some(true);
        if is_full {
            self.graph_view.fills_window = false;
            self.end_wide();
        }
        is_full
    }

    fn end_wide(&mut self) {
        self.wide = None;
        self.panes.end_room();
    }
}

#[cfg(test)]
mod tests;
