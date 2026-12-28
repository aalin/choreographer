//! What the mouse can reach. Drawing records it, so that a click always means what is visible.

use crate::app::{Selection, View};
use crate::board::Column;
use crate::panes::Pane;
use crate::rows::Row as ItemRow;
use choreographer_core::assignment::AssignmentId;
use choreographer_core::graph::ProposalId;
use ratatui::crossterm::event::KeyEvent;
use ratatui::layout::{Position, Rect};

/// What a click does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// The same as a key outside of a text box.
    Key(KeyEvent),
    /// A key for the text box in which the user writes.
    Typed(KeyEvent),
    Pane(Pane),
    /// Something else in the middle pane.
    View(View),
    /// Shows a proposal that waits.
    Proposal(ProposalId),
    /// Goes to work that needs a decision, and asks for it.
    Decide(AssignmentId),
    /// Selects a task or work, or opens it if it is selected already.
    Select(Selection),
    /// Shows a task or work, from anywhere.
    Show(Selection),
    /// Opens a column of the board.
    Column(Column),
    /// Shows the items that did not fit into a row at the top.
    More(ItemRow),
    /// Moves to a row of the review, or comments on it if the cursor is already there.
    Row(usize),
    /// Moves the border of a side pane, as long as the button is pressed.
    Border(Pane),
    /// Hides or shows a side pane.
    Toggle(Pane),
}

/// What the wheel moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    Pane(Pane),
    /// The part of the middle pane with the graph.
    Graph,
    /// A column of the board.
    Column(Column),
    Help,
    /// The text box in which the user writes.
    Form,
    /// The unsent message to the planner, while the user does something else.
    Draft,
    /// Problems of the project, and commands that the user has to allow.
    Notice,
}

#[derive(Debug, Default)]
pub struct Hits {
    targets: Vec<(Rect, Target)>,
    areas: Vec<(Rect, Area)>,
}

impl Hits {
    pub fn clear(&mut self) {
        self.targets.clear();
        self.areas.clear();
    }

    pub fn add(&mut self, area: Rect, target: Target) {
        self.targets.push((area, target));
    }

    pub fn add_area(&mut self, place: Rect, area: Area) {
        self.areas.push((place, area));
    }

    pub fn target(&self, position: Position) -> Option<Target> {
        find(&self.targets, position)
    }

    /// Whether the last drawing showed something that does this.
    pub fn shows(&self, target: Target) -> bool {
        self.targets.iter().any(|(_, shown)| *shown == target)
    }

    pub fn area(&self, position: Position) -> Option<Area> {
        find(&self.areas, position)
    }
}

/// What was drawn last is on top.
fn find<T: Copy>(areas: &[(Rect, T)], position: Position) -> Option<T> {
    let mut areas = areas.iter().rev();
    let found = areas.find(|(area, _)| area.contains(position));
    found.map(|(_, value)| *value)
}
