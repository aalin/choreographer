//! Which tasks the graph shows, and how it is arranged.

use super::{App, Selection, View};
use crate::graph::{Direction, Layout};
use crate::panes::Pane;
use choreographer_core::graph::{Progress, Task, TaskId};
use std::collections::BTreeSet;

/// What the user chose for the graph. It lasts until the TUI is closed.
#[derive(Debug, Default)]
pub struct GraphView {
    shows_finished: bool,
    /// Also in a terminal that can show the picture.
    is_text: bool,
}

/// What the shown proposal does to a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    New,
    Changed,
}

impl App {
    /// The tasks that the graph shows now, with their places. Everything about the graph uses
    /// this, so that nothing leads to a task that is not visible there.
    pub fn graph_layout(&self) -> Layout {
        let hidden = match self.graph_view.shows_finished {
            true => BTreeSet::new(),
            false => self.finished_in_graph(),
        };
        let tasks = self.shown_graph().tasks.iter();
        let tasks: Vec<_> = tasks.filter(|task| !hidden.contains(&task.id)).collect();
        Layout::new(&tasks)
    }

    /// The finished tasks that can be hidden. A proposal always shows what it touches.
    fn finished_in_graph(&self) -> BTreeSet<TaskId> {
        let states = self.plan.states.iter();
        let finished = states.filter(|state| state.progress == Progress::Satisfied);
        let finished: BTreeSet<_> = finished.map(|state| state.task).collect();
        let tasks = self.shown_graph().tasks.iter();
        tasks
            .filter(|task| finished.contains(&task.id) && self.proposed_change(task).is_none())
            .map(|task| task.id)
            .collect()
    }

    /// What the shown proposal does to a task of the graph.
    pub fn proposed_change(&self, task: &Task) -> Option<Change> {
        match self.plan.graph.task(task.id) {
            None => Some(Change::New),
            Some(before) if before != task => Some(Change::Changed),
            Some(_) => None,
        }
    }

    /// Whether the finished tasks are visible now, and how many there are to show or hide.
    /// Nothing if there are none.
    pub fn graph_finished(&self) -> Option<(bool, usize)> {
        let count = self.finished_in_graph().len();
        (count > 0).then_some((self.graph_view.shows_finished, count))
    }

    /// Whether keys are about the graph.
    pub fn graph_has_focus(&self) -> bool {
        self.shows_details() && self.panes.focused() == Pane::Details && self.view() == View::Graph
    }

    /// Whether the graph is a picture. Until the first one is ready, there is the text graph.
    pub fn shows_picture(&self) -> bool {
        self.picture.is_supported() && !self.graph_view.is_text
    }

    /// The same, or nothing if the terminal has only the text graph.
    pub fn picture_switch(&self) -> Option<bool> {
        self.picture.is_supported().then(|| self.shows_picture())
    }

    pub(super) fn toggle_picture(&mut self) {
        self.graph_view.is_text ^= true;
        self.reveal.set(true);
    }

    pub(super) fn toggle_graph_finished(&mut self) {
        if self.graph_finished().is_some() {
            self.graph_view.shows_finished ^= true;
            self.reveal.set(true);
        }
    }

    pub(super) fn select_neighbor(&mut self, direction: Direction) {
        let next = self.graph_layout().next(self.selected_id(), direction);
        if let Some(task) = next {
            self.select(Selection::Task(task));
        }
        self.reveal.set(true);
    }
}

#[cfg(test)]
mod tests;
