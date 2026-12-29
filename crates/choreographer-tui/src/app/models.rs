//! Choosing the model for a task that no worker has yet.

use super::{Action, App, View};
use crate::panes::Pane;
use choreographer_core::graph::TaskId;
use choreographer_core::protocol::Command;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use std::time::Instant;

/// The list while it is open. The first row is the default, and the offered models follow.
#[derive(Debug)]
pub struct ModelList {
    pub task: TaskId,
    pub row: usize,
    since: Instant,
}

impl App {
    /// The task whose model can be changed now. The user has to see that it is selected.
    pub fn model_task(&self) -> Option<TaskId> {
        let (task, _) = self.holdable()?;
        (!self.models.is_empty()).then_some(task)
    }

    pub(super) fn open_models(&mut self) {
        let Some(task) = self.model_task() else {
            self.notice = Some(
                match self.models.is_empty() {
                    true => "Your settings offer no other models",
                    false => "Select a task that has not started, to choose its model",
                }
                .into(),
            );
            return;
        };
        let choice = self.plan.graph.task(task).and_then(|t| t.model.as_ref());
        let name = choice.and_then(|choice| choice.name.as_deref());
        let row = self.models.iter().position(|m| Some(&*m.name) == name);
        self.show_view(View::Instructions);
        self.panes.focus(Pane::Details);
        self.model_list = Some(ModelList {
            task,
            row: row.map_or(0, |row| row + 1),
            since: Instant::now(),
        });
    }

    /// Gives a key to the list. Returns nothing if the key does what it always does.
    pub(super) fn model_key(&mut self, key: KeyEvent) -> Option<Vec<Action>> {
        let last = self.models.len();
        let list = self.model_list.as_mut()?;
        match key.code {
            KeyCode::Down | KeyCode::Char('j') => list.row = (list.row + 1).min(last),
            KeyCode::Up | KeyCode::Char('k') => list.row = list.row.saturating_sub(1),
            KeyCode::Enter => {
                let row = list.row;
                return Some(self.choose_model(row));
            }
            KeyCode::Esc | KeyCode::Char('M') => self.model_list = None,
            _ => {
                self.model_list = None;
                return None;
            }
        }
        Some(Vec::new())
    }

    pub(super) fn click_model(&mut self, row: usize) -> Vec<Action> {
        // The second click of a double click on the button that opened the list.
        let mut list = self.model_list.iter();
        if list.any(|list| list.since.elapsed() < self.caution) {
            return Vec::new();
        }
        self.choose_model(row)
    }

    fn choose_model(&mut self, row: usize) -> Vec<Action> {
        let Some(list) = self.model_list.take() else {
            return Vec::new();
        };
        let offered = row.checked_sub(1).and_then(|row| self.models.get(row));
        let (task, model) = (list.task, offered.map(|offered| offered.name.clone()));
        self.send(|path| Command::ChooseModel { path, task, model })
    }

    /// Closes the list when it is covered, or when a worker has got the task.
    pub(super) fn check_models(&mut self) {
        let Some(list) = &self.model_list else {
            return;
        };
        let task = list.task;
        let is_visible = self.shows_details() && self.view() == View::Instructions;
        if is_visible && self.model_task() == Some(task) {
            return;
        }
        self.model_list = None;
        if self.selected_id() == Some(task) && is_visible {
            self.notice = Some("The model of this task cannot be changed any more".into());
        }
    }
}
