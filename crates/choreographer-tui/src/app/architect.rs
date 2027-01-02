//! The architect, which the user, the planner or the agent of an idea has asked: since when, and how
//! the user stops it. And whether a message that the user writes is for it.

use super::{Action, App, Confirm, Connection, ideas};
use crate::form::{Form, Purpose};
use crate::panes::Pane;
use choreographer_core::idea::IdeaId;
use choreographer_core::protocol::{Command, Speaker};
use choreographer_core::to_architect;
use choreographer_texts::tui as texts;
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

    /// Whether the user asked what waits for an answer in the conversation on the screen. Its agent
    /// then does nothing when the architect ends.
    pub fn user_asked_architect(&self) -> bool {
        let mut messages = self.talk().messages.iter().rev();
        let question = messages.find(|message| message.for_architect);
        question.is_some_and(|message| message.speaker == Speaker::User)
    }

    /// Why the architect would not get this text now. Nothing if it would, or if the text is for
    /// somebody else.
    pub fn architect_refuses(&self, form: &Form) -> Option<&'static str> {
        let (idea, question) = to_whom(form)?;
        let is_asked = match idea {
            Some(None) => false,
            Some(idea) => self.architect_since(idea).is_some(),
            None => self.architect_since(None).is_some(),
        };
        to_architect::refusal(&question, self.has_architect(), is_asked)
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
            self.notice = Some(texts::notices::ARCHITECT_ENDED.into());
            return Vec::new();
        }
        self.send(|path| Command::StopArchitect { path, idea })
    }
}

/// A reason as a sentence of its own.
pub fn capitalized(text: &str) -> String {
    let mut rest = text.chars();
    let first = rest.next().map(|first| first.to_uppercase().to_string());
    first.unwrap_or_default() + rest.as_str()
}

/// Whether this text goes to the architect when the user sends it.
pub fn is_for_architect(form: &Form) -> bool {
    to_whom(form).is_some()
}

/// The question, if the text is one to the architect, and the idea to whose conversation it goes.
/// That is nothing with the planner, and the inner one is nothing for a new idea.
fn to_whom(form: &Form) -> Option<(Option<Option<IdeaId>>, String)> {
    let text = form.text();
    let (idea, text) = match form.purpose {
        Purpose::Idea(idea) => (Some(idea), text.as_str()),
        Purpose::Message => match ideas::planned(&text) {
            Some(idea) => (Some(None), idea),
            None => (None, text.as_str()),
        },
        _ => return None,
    };
    Some((idea, to_architect::question(text)?.to_owned()))
}

#[cfg(test)]
mod tests;
