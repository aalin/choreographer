//! The architect, which the planner or the agent of an idea has asked: since when, and how the user
//! stops it.

use super::{Action, App, Confirm, Connection};
use crate::panes::Pane;
use choreographer_core::idea::IdeaId;
use choreographer_core::protocol::Command;
use ratatui::crossterm::event::KeyCode;

/// Stops it, after a question.
pub const STOP: KeyCode = KeyCode::Char('K');

impl App {
    /// When the question was asked that the architect has not answered yet: in the conversation about
    /// this idea, or else in the one with the planner.
    fn architect_since(&self, idea: Option<IdeaId>) -> Option<i64> {
        if self.connection != Connection::Connected {
            return None;
        }
        match idea {
            Some(id) => self.ideas.find(id)?.summary.architect_since,
            None => self.project.as_ref()?.architect_since,
        }
    }

    /// The same for the conversation on the screen, or the one that would be there if its pane was
    /// visible.
    pub fn architect_asked(&self) -> Option<i64> {
        match self.ideas.is_open() {
            true => self.architect_since(Some(self.ideas.chosen_id()?)),
            false => self.architect_since(None),
        }
    }

    /// Whether a question is certainly being answered. Otherwise it can also wait until the project
    /// goes on, and nobody tells the clients which of the two it is.
    pub fn architect_thinks(&self) -> bool {
        let project = self.project.as_ref();
        project.is_some_and(|one| one.state.may_start_runs() && one.problem.is_none())
    }

    /// Asks the user first. The key only works while they see the conversation.
    pub(super) fn ask_to_stop_architect(&mut self) {
        let (is_visible, idea) = match self.ideas.is_open() {
            true => (self.ideas.shows_talk(), self.ideas.chosen_id()),
            false => {
                let is_visible = !self.covers_panes() && self.panes.is_visible(Pane::Planner);
                (is_visible, None)
            }
        };
        if let Some(since) = self.architect_asked().filter(|_| is_visible) {
            self.confirming = Some(Confirm::StopArchitect(idea, since));
        }
    }

    /// Stops the answer to the question that was asked at this time, and never a later one.
    pub(super) fn stop_architect(&mut self, idea: Option<IdeaId>, since: i64) -> Vec<Action> {
        if self.connection == Connection::Connected && self.architect_since(idea) != Some(since) {
            self.notice = Some("The architect has ended already, so nothing was stopped".into());
            return Vec::new();
        }
        self.send(|path| Command::StopArchitect { path, idea })
    }
}

#[cfg(test)]
mod tests;
