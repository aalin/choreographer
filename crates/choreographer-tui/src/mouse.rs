//! What the mouse can reach. Drawing records it, so that a click always means what is visible.

use crate::app::related;
use crate::app::{Selection, View};
use crate::board::Column;
use crate::choice::Spot;
use crate::panes::Pane;
use crate::rows::Row as ItemRow;
use crate::theme::{self, Color};
use choreographer_core::activity::EntryId;
use choreographer_core::assignment::AssignmentId;
use choreographer_core::graph::ProposalId;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyEvent;
use ratatui::layout::{Position, Rect};
use std::time::{Duration, Instant};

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
    /// Goes to a task that belongs to the shown one, or shows more of them.
    Related(related::Row),
    /// Moves to a row of the review, or comments on it if the cursor is already there.
    Row(usize),
    /// Opens or closes a block of the output.
    Fold(EntryId),
    /// Moves the border of a side pane, as long as the button is pressed.
    Border(Pane),
    /// Hides or shows a side pane.
    Toggle(Pane),
    /// Chooses an answer in the list.
    Choice(Spot),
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
    /// The list in which the user answers: the question, and the options below it.
    Question,
    Options,
    /// Problems of the project, and commands that the user has to allow.
    Notice,
}

/// A button that must not react to a click that was meant for what was there before.
#[derive(Debug)]
struct Fresh {
    area: Rect,
    target: Target,
    /// The same key can decide about something else.
    about: String,
    since: Instant,
}

#[derive(Debug, Default)]
pub struct Hits {
    targets: Vec<(Rect, Target)>,
    areas: Vec<(Rect, Area)>,
    /// The buttons of decisions, also those of the drawing before.
    decisions: Vec<Fresh>,
    decisions_before: Vec<Fresh>,
    /// All cells of links with their marks and texts, row by row.
    links: Vec<(Position, Color, String)>,
}

impl Hits {
    pub fn clear(&mut self) {
        self.targets.clear();
        self.areas.clear();
        self.links.clear();
        self.decisions_before = std::mem::take(&mut self.decisions);
    }

    pub fn add(&mut self, area: Rect, target: Target) {
        self.targets.push((area, target));
    }

    /// Adds a button that decides about something.
    pub fn add_decision(&mut self, area: Rect, target: Target, about: &str) {
        let mut before = self.decisions_before.iter();
        let same =
            before.find(|one| (one.area, one.target) == (area, target) && one.about == about);
        self.decisions.push(Fresh {
            area,
            target,
            about: about.into(),
            since: same.map_or_else(Instant::now, |one| one.since),
        });
        self.add(area, target);
    }

    /// Whether a button that decides about something has appeared here a moment ago.
    pub fn is_new(&self, position: Position, moment: Duration) -> bool {
        let mut here = self.decisions.iter();
        here.any(|one| one.area.contains(position) && one.since.elapsed() < moment)
    }

    pub fn add_area(&mut self, place: Rect, area: Area) {
        self.areas.push((place, area));
    }

    /// Records all links of a frame that is complete.
    pub fn add_links(&mut self, buffer: &Buffer) {
        for (position, cell) in buffer.area.positions().zip(&buffer.content) {
            let mark = cell.underline_color;
            if theme::link_number(mark).is_some() {
                self.links.push((position, mark, cell.symbol().into()));
            }
        }
    }

    /// The mark of the link at a position, and as much of its text as can be read there.
    pub fn link(&self, position: Position) -> Option<(Color, String)> {
        let mark = self.links.iter().find(|link| link.0 == position)?.1;
        let cells = || self.links.iter().filter(|link| link.1 == mark);
        // The same text can be on the screen twice. The rows of one link follow each other.
        let has_row = |row: u16| cells().any(|(cell, _, _)| cell.y == row);
        let (mut first, mut last) = (position.y, position.y);
        while first > 0 && has_row(first - 1) {
            first -= 1;
        }
        while has_row(last + 1) {
            last += 1;
        }
        let cells = cells().filter(|(cell, _, _)| (first..=last).contains(&cell.y));
        Some((mark, cells.map(|(_, _, text)| text.as_str()).collect()))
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
