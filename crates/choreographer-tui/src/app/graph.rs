//! Which tasks the graph shows, and how it is arranged.

use super::{App, Selection, View};
use crate::panes::Pane;
use crate::picture::part::{Part, Place, Sheet};
use choreographer_core::graph::{Progress, Task, TaskId};
use choreographer_core::layout::{Direction, Layout};
use ratatui::crossterm::event::{KeyModifiers, MouseEvent, MouseEventKind};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;

/// How much larger the picture gets with one step of the wheel, and with a key.
const WHEEL: f64 = 1.1;
const KEY: f64 = 1.25;

/// What the user chose for the graph. It lasts until the TUI is closed.
#[derive(Debug, Default)]
pub struct GraphView {
    shows_finished: bool,
    /// Also in a terminal that can show the picture.
    is_text: bool,
    /// The graph gets the whole window when it is opened.
    pub(super) fills_window: bool,
    /// What the user has zoomed to. Nothing if everything is shown.
    place: Cell<Option<Place>>,
    /// What the last drawing has shown as a picture.
    sheet: RefCell<Option<Sheet>>,
    /// The next picture has to show the selected task. The text graph has a flag of its own,
    /// because it moves there also when it is opened.
    shows_selected: Cell<bool>,
}

impl GraphView {
    /// The part that the next picture shows.
    pub fn arrange(&self, sheet: Sheet, selected: Option<TaskId>) -> Part {
        let shows_selected = self.shows_selected.take();
        let before = self.sheet.take();
        let place = self.place.get().map(|mut place| {
            if let Some(before) = &before {
                place = sheet.follow(place, before, selected);
            }
            if let Some(task) = selected.filter(|_| shows_selected) {
                place = sheet.show(place, task);
            }
            sheet.limit(place)
        });
        self.place.set(place);
        let part = sheet.part(place);
        self.sheet.replace(Some(sheet));
        part
    }

    pub(super) fn show_selected(&self) {
        self.shows_selected.set(true);
    }

    /// Whether the picture shows only a part of the graph.
    pub fn is_zoomed(&self) -> bool {
        let sheet = self.sheet.borrow();
        let place = self.place.get().zip(sheet.as_ref());
        place.is_some_and(|(place, sheet)| sheet.is_zoomed(place))
    }

    #[cfg(test)]
    pub fn place(&self) -> Option<Place> {
        self.place.get()
    }

    /// Moves the visible part by cells of the terminal. If everything is visible, it stays.
    pub fn pan(&self, x: isize, y: isize) {
        if self.is_zoomed()
            && let (Some(place), Some(sheet)) = (self.place.get(), &*self.sheet.borrow())
        {
            self.place.set(Some(sheet.pan(place, x as f64, y as f64)));
        }
    }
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

    /// Whether the keys for the width of the panes zoom the picture.
    pub fn graph_zooms(&self) -> bool {
        self.graph_has_focus() && self.shows_picture()
    }

    /// Zooms around the selected task if it is visible, otherwise around the middle.
    pub(super) fn zoom_key(&mut self, key: char) {
        let view = &self.graph_view;
        let factor = match key {
            '+' => KEY,
            '-' => 1.0 / KEY,
            _ => return view.place.set(None),
        };
        if let Some(sheet) = &*view.sheet.borrow() {
            let point = sheet.center(view.place.get(), self.selected_id());
            view.place.set(sheet.zoom(view.place.get(), point, factor));
        }
    }

    /// Zooms with the wheel, so that what is below the pointer stays there. Returns false if this
    /// is no such step.
    pub(super) fn wheel_zooms(&mut self, mouse: &MouseEvent) -> bool {
        let factor = match mouse.kind {
            MouseEventKind::ScrollUp => WHEEL,
            MouseEventKind::ScrollDown => 1.0 / WHEEL,
            _ => return false,
        };
        let is_sideways = mouse.modifiers.contains(KeyModifiers::SHIFT);
        if is_sideways || !self.shows_picture() || self.confirming.is_some() {
            return false;
        }
        let view = &self.graph_view;
        if let Some(sheet) = &*view.sheet.borrow() {
            let point = sheet.point(mouse.column, mouse.row);
            view.place.set(sheet.zoom(view.place.get(), point, factor));
        }
        true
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
        self.graph_view.show_selected();
    }
}

#[cfg(test)]
mod tests;
