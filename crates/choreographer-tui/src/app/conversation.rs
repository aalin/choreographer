//! A conversation with an agent: the one with the planner, and one for each idea. Both are the same
//! for `view/chat.rs`, which draws the one that is on the screen.

use super::sent::Sent;
use super::{App, WRITING};
use crate::appearing::Appearing;
use crate::links::Links;
use crate::markdown::growing::Growing;
use crate::scroll::Follow;
use crate::selection::Region;
use choreographer_core::assignment::Question;
use choreographer_core::protocol::{ChatMessage, PlannerNow, Speaker};
use std::cell::{Cell, RefCell};

#[derive(Debug, Default)]
pub struct Conversation {
    pub messages: Vec<ChatMessage>,
    /// The message that stands for those left out between an older part and the newest ones.
    pub gap: Option<i64>,
    /// What the user has sent and the daemon has not confirmed, and how much there was of it.
    pub sent: Vec<Sent>,
    pub(super) sent_count: i64,
    /// The agent has started a turn with all messages up to this one. Only the planner tells it.
    pub read: i64,
    /// The newest message that was visible, or before the end when that was visible.
    pub seen: Cell<i64>,
    /// The button that leads to the newest messages is there.
    pub has_newest_button: Cell<bool>,
    /// The questions of the agent that wait for the user.
    pub questions: Vec<Question>,
    pub follow: Follow,
    /// The new messages.
    pub appearing: Appearing,
    /// The message that the agent writes now.
    pub writing: RefCell<Growing>,
    /// What the agent does while it writes nothing.
    pub now: Option<PlannerNow>,
}

impl Conversation {
    pub fn new(links: Links) -> Self {
        Self {
            writing: RefCell::new(Growing::new(links)),
            ..Self::default()
        }
    }

    /// The agent has ended its turn.
    pub fn stops(&mut self) {
        self.now = None;
        self.writing.get_mut().clear();
    }

    /// What the agent does and writes now, from its start.
    pub fn starts(&mut self, now: Option<PlannerNow>, text: &str) {
        self.now = now;
        self.writing.get_mut().clear();
        self.writing.get_mut().update(0, text);
    }

    /// All messages have arrived, at the start or after a new connection.
    pub fn read_again(&mut self, messages: Vec<ChatMessage>) {
        for message in &messages {
            self.confirm_sent(message);
        }
        self.messages = messages;
        self.gap = None;
        self.appearing.opened();
    }

    pub fn knows(&self, id: i64) -> bool {
        self.messages.iter().rev().any(|known| known.id == id)
    }

    /// A message is new, or has changed. Returns the numbers that others have become.
    pub fn arrived(&mut self, message: ChatMessage) -> Vec<(i64, i64)> {
        let mut known = self.messages.iter_mut().rev();
        if let Some(known) = known.find(|known| known.id == message.id) {
            *known = message;
            return Vec::new();
        }
        let mut renamed: Vec<_> = self.confirm_sent(&message).into_iter().collect();
        let is_asked = !message.asks.is_empty() || message.for_architect;
        if message.speaker == Speaker::Planner && !is_asked {
            // It takes the place of the text that has grown until now.
            renamed.push(self.rename(WRITING, message.id));
            self.stops();
        }
        if self.messages.last().is_none_or(|last| last.id < message.id) {
            self.messages.push(message);
        }
        renamed
    }

    pub(super) fn rename(&self, from: i64, to: i64) -> (i64, i64) {
        self.follow.rename(from, to);
        self.appearing.rename(from, to);
        (from, to)
    }
}

impl App {
    /// The conversation that is on the screen, or would be there if its pane was visible.
    pub fn talk(&self) -> &Conversation {
        match self.ideas.is_open() {
            true => self.ideas.talk(),
            false => &self.chat,
        }
    }

    /// All conversations.
    pub fn talks(&self) -> impl Iterator<Item = &Conversation> {
        std::iter::once(&self.chat).chain(self.ideas.talks())
    }

    pub(super) fn talks_mut(&mut self) -> impl Iterator<Item = &mut Conversation> {
        std::iter::once(&mut self.chat).chain(self.ideas.talks_mut())
    }

    /// The user can have selected text in messages that have other numbers now.
    pub(super) fn rename_selected(&mut self, renamed: &[(i64, i64)]) {
        let selecting = self.selecting.get_mut();
        for (from, to) in renamed {
            selecting.rename(Region::Conversation, *from, *to);
        }
    }
}
