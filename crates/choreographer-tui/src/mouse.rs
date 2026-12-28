//! What the mouse can reach. Drawing records it, so that a click always means what is visible.

use crate::app::Screen;
use choreographer_core::assignment::AssignmentId;
use choreographer_core::graph::TaskId;
use ratatui::crossterm::event::KeyEvent;
use ratatui::layout::{Position, Rect};

/// What a click does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// The same as a key.
    Key(KeyEvent),
    Screen(Screen),
    /// Selects work, or opens it if it is selected already.
    Work(AssignmentId),
    /// Goes to work that needs a decision, and asks for it.
    Decide(AssignmentId),
    /// Selects a task, or goes to its work if it is selected already.
    Task(TaskId),
    /// Moves to a row of the review, or comments on it if the cursor is already there.
    Row(usize),
}

/// What the wheel moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    /// A text that is read from its start.
    Text,
    /// A text that grows, of which the end is shown.
    Newest,
    /// A list with a selection.
    List,
    Graph,
    Review,
}

#[derive(Debug, Default)]
pub struct Hits {
    targets: Vec<(Rect, Target)>,
    panes: Vec<(Rect, Pane)>,
}

impl Hits {
    pub fn clear(&mut self) {
        self.targets.clear();
        self.panes.clear();
    }

    pub fn add(&mut self, area: Rect, target: Target) {
        self.targets.push((area, target));
    }

    pub fn add_pane(&mut self, area: Rect, pane: Pane) {
        self.panes.push((area, pane));
    }

    pub fn target(&self, position: Position) -> Option<Target> {
        find(&self.targets, position)
    }

    pub fn pane(&self, position: Position) -> Option<Pane> {
        find(&self.panes, position)
    }
}

fn find<T: Copy>(areas: &[(Rect, T)], position: Position) -> Option<T> {
    let mut areas = areas.iter();
    let found = areas.find(|(area, _)| area.contains(position));
    found.map(|(_, value)| *value)
}
