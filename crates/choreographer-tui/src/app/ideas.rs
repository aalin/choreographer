//! Ideas that the user discusses before any task exists. Each has a conversation of its own.
//! `view/ideas.rs` draws them, and covers the panes with it.

use super::conversation::Conversation;
use super::images::Place;
use super::{Action, App, Confirm};
use crate::form::{Form, Purpose};
use crate::links::Links;
use choreographer_client::images::Draft;
use choreographer_core::assignment::Question;
use choreographer_core::idea::{self, Idea as Whole, IdeaId, IdeaState, IdeaSummary};
use choreographer_core::protocol::{ChatMessage, Command, PlannerNow, Speaker};
use ratatui::crossterm::event::KeyCode;
use std::cell::Cell;

/// What begins an idea in the box for messages to the planner.
const COMMAND: &str = "/plan";
/// How far `page up` and `page down` go.
const PAGE: isize = 10;

/// How much the TUI knows of a conversation.
#[derive(Debug, Default, PartialEq, Eq)]
pub enum Reading {
    /// It has to be read when the user looks at it, for the first time or once more.
    #[default]
    Needed,
    /// The number of the request, as soon as it has one.
    Asked(Option<u64>),
    Failed(String),
    Done,
}

#[derive(Debug)]
pub struct Idea {
    pub summary: IdeaSummary,
    pub talk: Conversation,
    pub reading: Reading,
    /// The agent has written something that the user has not looked at.
    pub is_new: bool,
}

impl Idea {
    pub fn is_open(&self) -> bool {
        self.summary.state == IdeaState::Open
    }

    /// Whether the user should look at it.
    fn waits(&self) -> bool {
        let summary = &self.summary;
        self.is_open() && (self.is_new || summary.problem.is_some() || summary.open_questions > 0)
    }
}

#[derive(Debug, Default)]
pub struct Ideas {
    is_open: bool,
    /// The user has seen the view, so what was chosen there stays.
    was_open: bool,
    all: Vec<Idea>,
    /// Nothing is the idea that the user is about to begin.
    chosen: Option<IdeaId>,
    /// What was written for the new idea and is not confirmed.
    new: Conversation,
    /// Without room for both, the list is there and not the conversation.
    hides_talk: bool,
    /// There is only room for one of them. Drawing sets it.
    pub is_narrow: Cell<bool>,
    /// The first visible line of the list.
    pub top: Cell<usize>,
    /// The chosen idea has to be moved into view.
    pub reveal: Cell<bool>,
    links: Links,
}

impl Ideas {
    pub fn new(links: Links) -> Self {
        Self {
            new: Conversation::new(links.clone()),
            hides_talk: true,
            links,
            ..Self::default()
        }
    }

    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn shows_list(&self) -> bool {
        !self.is_narrow.get() || self.hides_talk
    }

    pub fn shows_talk(&self) -> bool {
        !self.is_narrow.get() || !self.hides_talk
    }

    pub fn chosen(&self) -> Option<&Idea> {
        self.find(self.chosen?)
    }

    pub fn chosen_id(&self) -> Option<IdeaId> {
        self.chosen
    }

    fn find(&self, id: IdeaId) -> Option<&Idea> {
        self.all.iter().find(|idea| idea.summary.id == id)
    }

    fn find_mut(&mut self, id: IdeaId) -> Option<&mut Idea> {
        self.all.iter_mut().find(|idea| idea.summary.id == id)
    }

    /// Those that can go on, and then the others. The newest is first in both, so that nothing
    /// moves below the mouse when an agent writes.
    pub fn ordered(&self) -> [Vec<&Idea>; 2] {
        let (mut open, mut others): (Vec<_>, Vec<_>) =
            self.all.iter().partition(|idea| idea.is_open());
        for ideas in [&mut open, &mut others] {
            ideas.sort_by_key(|idea| std::cmp::Reverse(idea.summary.id));
        }
        [open, others]
    }

    /// How many ideas the user should look at.
    pub fn waiting(&self) -> usize {
        self.all.iter().filter(|idea| idea.waits()).count()
    }

    /// The conversation that is on the screen.
    pub(super) fn talk(&self) -> &Conversation {
        self.chosen().map_or(&self.new, |idea| &idea.talk)
    }

    fn talk_mut(&mut self) -> &mut Conversation {
        let chosen = self.chosen;
        let mut all = self.all.iter_mut();
        let idea = all.find(|idea| Some(idea.summary.id) == chosen);
        idea.map_or(&mut self.new, |idea| &mut idea.talk)
    }

    pub(super) fn talks(&self) -> impl Iterator<Item = &Conversation> {
        let all = self.all.iter().map(|idea| &idea.talk);
        std::iter::once(&self.new).chain(all)
    }

    pub(super) fn talks_mut(&mut self) -> impl Iterator<Item = &mut Conversation> {
        let all = self.all.iter_mut().map(|idea| &mut idea.talk);
        std::iter::once(&mut self.new).chain(all)
    }

    /// All ideas have arrived, at the start or after a new connection.
    pub(super) fn arrived(&mut self, summaries: Vec<IdeaSummary>) {
        // An idea can have begun although the connection was lost before the answer.
        self.new.sent.retain(|sent| {
            let title = idea::title(&sent.text);
            let mut same = summaries.iter();
            title.is_empty() || !same.any(|one| one.title == title && one.created_at >= sent.at)
        });
        self.all
            .retain(|idea| summaries.iter().any(|one| one.id == idea.summary.id));
        for summary in summaries {
            let before = self.find(summary.id).map(|idea| idea.summary.changed_at);
            let (id, changed_at) = (summary.id, summary.changed_at);
            self.changed(summary);
            if let Some(idea) = self.find_mut(id) {
                idea.reading = Reading::Needed;
                idea.is_new |= before.is_some_and(|before| before < changed_at);
            }
        }
        if self.chosen().is_none() {
            self.chosen = None;
        }
    }

    pub(super) fn changed(&mut self, summary: IdeaSummary) {
        let is_working = summary.is_working;
        let idea = match self.find_mut(summary.id) {
            Some(idea) => {
                idea.summary = summary;
                idea
            }
            None => {
                self.all.push(Idea {
                    summary,
                    talk: Conversation::new(self.links.clone()),
                    reading: Reading::Needed,
                    is_new: false,
                });
                self.all.last_mut().expect("it was just added")
            }
        };
        if !is_working {
            idea.talk.stops();
        }
    }

    pub(super) fn questions_changed(&mut self, id: IdeaId, questions: Vec<Question>) {
        if let Some(idea) = self.find_mut(id) {
            idea.talk.questions = questions;
        }
    }

    /// What the agent does now. The answer with the whole idea has everything from before.
    pub(super) fn does(&mut self, id: IdeaId, now: PlannerNow) {
        let idea = self.find_mut(id);
        if let Some(idea) = idea.filter(|idea| idea.reading == Reading::Done) {
            idea.talk.now = Some(now);
        }
    }

    pub(super) fn writes(&mut self, id: IdeaId, from: usize, text: &str) {
        let idea = self.find_mut(id);
        if let Some(idea) = idea.filter(|idea| idea.reading == Reading::Done) {
            idea.talk.writing.get_mut().update(from, text);
        }
    }

    /// The request for a conversation got this number.
    pub fn requested(&mut self, request: Option<u64>) {
        let mut all = self.all.iter_mut();
        if let Some(idea) = all.find(|idea| idea.reading == Reading::Asked(None)) {
            idea.reading = Reading::Asked(request);
        }
    }

    /// Returns whether this was the answer to a request for a conversation, which failed.
    pub(super) fn failed(&mut self, request: u64, problem: Option<&str>) -> bool {
        let mut all = self.all.iter_mut();
        let idea = all.find(|idea| idea.reading == Reading::Asked(Some(request)));
        let (Some(idea), Some(problem)) = (idea, problem) else {
            return false;
        };
        idea.reading = Reading::Failed(problem.into());
        true
    }

    /// Whether this is the request that begins an idea.
    pub(super) fn begins(&self, request: u64) -> bool {
        self.new.waits_for(request)
    }

    fn read(&mut self, whole: Whole) {
        let id = whole.summary.id;
        self.changed(whole.summary);
        let Some(idea) = self.find_mut(id) else {
            return;
        };
        idea.reading = Reading::Done;
        idea.talk.read_again(whole.messages);
        idea.talk.questions = whole.questions;
        idea.talk.starts(whole.agent_now, &whole.agent_text);
    }

    /// The idea before or after the chosen one, in the order of the list. The new one is first.
    fn next(&self, step: isize) -> Option<IdeaId> {
        let all = self.ordered().concat();
        let ids: Vec<_> = all.iter().map(|idea| idea.summary.id).collect();
        let position = |id| ids.iter().position(|one| *one == id);
        let row = self.chosen.and_then(position).map_or(0, |index| index + 1);
        let row = row.saturating_add_signed(step).min(ids.len());
        row.checked_sub(1).map(|index| ids[index])
    }
}

/// The idea in a message that begins with `/plan`. It can be empty.
pub fn planned(text: &str) -> Option<&str> {
    let rest = text.trim_start().strip_prefix(COMMAND)?;
    let is_whole = rest.is_empty() || rest.starts_with(char::is_whitespace);
    is_whole.then(|| rest.trim())
}

impl App {
    /// What a message is about now: the planner, or the idea on the screen.
    pub fn message_purpose(&self) -> Purpose {
        match self.ideas.is_open {
            true => Purpose::Idea(self.ideas.chosen),
            false => Purpose::Message,
        }
    }

    /// Whether the conversation on the screen takes messages.
    pub fn can_write(&self) -> bool {
        !self.ideas.is_open || self.ideas.chosen().is_none_or(Idea::is_open)
    }

    pub(super) fn open_ideas(&mut self) {
        self.leave();
        self.leave_choice();
        self.uncover_panes();
        self.after = None;
        self.ideas.is_open = true;
        self.ideas.reveal.set(true);
        if !std::mem::replace(&mut self.ideas.was_open, true) {
            let [open, _] = self.ideas.ordered();
            self.ideas.chosen = open.first().map(|idea| idea.summary.id);
        }
        self.leave_text();
    }

    pub(super) fn close_ideas(&mut self) {
        if !self.ideas.is_open {
            return;
        }
        // The text belongs to the idea, which nobody sees any more.
        self.leave();
        self.ideas.is_open = false;
        self.leave_text();
    }

    /// Another conversation is on the screen. Its messages can have the same numbers.
    fn leave_text(&mut self) {
        self.selecting.get_mut().clear();
        self.selecting.get_mut().forget_clicks();
        self.linked = None;
    }

    /// Shows the conversation of an idea, or the place to begin one.
    pub(super) fn choose_idea(&mut self, id: Option<IdeaId>) {
        self.leave();
        if self.ideas.chosen != id {
            self.ideas.chosen = id;
            self.leave_text();
        }
        self.ideas.reveal.set(true);
        let idea = id.and_then(|id| self.ideas.find_mut(id));
        if let Some(idea) = idea.filter(|idea| matches!(idea.reading, Reading::Failed(_))) {
            idea.reading = Reading::Needed;
        }
    }

    pub(super) fn open_idea(&mut self, id: Option<IdeaId>) {
        self.choose_idea(id);
        self.ideas.hides_talk = false;
    }

    /// Begins an idea with what the user wrote to the planner. Without a text, it only opens the
    /// place for it.
    pub(super) fn discuss(&mut self, text: String, images: Vec<Draft>) -> Vec<Action> {
        self.open_ideas();
        self.open_idea(None);
        if !text.is_empty() {
            return self.tell_idea(None, text, images);
        }
        self.open_form(Purpose::Idea(None));
        self.add_to_message(Place::Idea(None), images);
        Vec::new()
    }

    /// Sends a message about an idea, and shows it at once.
    pub(super) fn tell_idea(
        &mut self,
        idea: Option<IdeaId>,
        text: String,
        images: Vec<Draft>,
    ) -> Vec<Action> {
        let new: Vec<_> = images.iter().map(Draft::to_send).collect();
        let actions = self.send(|path| match idea {
            Some(idea) => Command::TellIdea {
                path,
                idea,
                text: text.clone(),
                images: new,
            },
            None => Command::StartIdea {
                path,
                text: text.clone(),
                images: new,
            },
        });
        if !actions.is_empty() {
            let at = (self.clock)();
            let talk = self.ideas.talk_mut();
            talk.follow.reset();
            talk.sends(text, images, at);
        }
        actions
    }

    /// Opens the box for a message about the idea on the screen.
    fn write_idea(&mut self) {
        if self.can_write() {
            self.ideas.hides_talk = false;
            self.open_form(self.message_purpose());
        } else {
            self.notice = Some("Press r to open this idea again, then write to it".into());
        }
    }

    /// Goes back to the list if there is no room for both, or else to the panes.
    fn leave_idea(&mut self) {
        if self.ideas.shows_list() {
            self.close_ideas();
        } else {
            self.ideas.hides_talk = true;
            self.ideas.reveal.set(true);
            self.leave_text();
        }
    }

    /// Handles the keys that mean something else in the view, or nothing. Returns whether the key
    /// is done.
    pub(super) fn idea_key(&mut self, key: KeyCode) -> Option<Vec<Action>> {
        let chosen = self
            .ideas
            .chosen()
            .map(|idea| (idea.summary.id, idea.is_open()));
        match key {
            KeyCode::Char('i') => self.close_ideas(),
            KeyCode::Esc => self.leave_idea(),
            KeyCode::Enter if !self.ideas.shows_talk() => self.open_idea(self.ideas.chosen),
            KeyCode::Enter | KeyCode::Char('m') => self.write_idea(),
            KeyCode::Char('n') => {
                self.open_idea(None);
                self.write_idea();
            }
            KeyCode::Down | KeyCode::Char('j') if !self.ideas.shows_list() => {
                self.talk().follow.move_by(1);
            }
            KeyCode::Up | KeyCode::Char('k') if !self.ideas.shows_list() => {
                self.talk().follow.move_by(-1);
            }
            KeyCode::Down | KeyCode::Char('j') => self.choose_idea(self.ideas.next(1)),
            KeyCode::Up | KeyCode::Char('k') => self.choose_idea(self.ideas.next(-1)),
            KeyCode::PageDown => self.talk().follow.move_by(PAGE),
            KeyCode::PageUp => self.talk().follow.move_by(-PAGE),
            KeyCode::Char('x') => {
                if let Some((id, true)) = chosen {
                    self.confirming = Some(Confirm::CloseIdea(id));
                }
            }
            KeyCode::Char('r') => {
                if let Some((idea, false)) = chosen {
                    return Some(self.send(|path| Command::ReopenIdea { path, idea }));
                }
            }
            // The commands of the project can be allowed as soon as the panes are back.
            KeyCode::Char('t') if !self.notice_text().is_empty() => self.close_ideas(),
            KeyCode::Char('1' | '2' | '3') => {
                self.close_ideas();
                return None;
            }
            KeyCode::Char('?' | 'q' | 'S' | 'P' | 'o' | 'p' | 'b' | 'u' | 'C' | 'G' | 'T') => {
                return None;
            }
            _ => {}
        }
        Some(Vec::new())
    }

    /// A new or changed message in the conversation about an idea.
    pub(super) fn idea_message(&mut self, id: IdeaId, message: ChatMessage) {
        let is_shown = self.ideas.is_open && self.ideas.chosen == Some(id);
        let is_from_agent = !matches!(message.speaker, Speaker::User | Speaker::Event);
        let Some(idea) = self.ideas.find_mut(id) else {
            return;
        };
        // `check_ideas` takes it back if the user sees the idea.
        idea.is_new |= is_from_agent && !idea.talk.knows(message.id);
        if idea.reading != Reading::Done {
            // The answer will have it, but nothing must be there twice until then.
            idea.talk.confirm_sent(&message);
            return;
        }
        let renamed = idea.talk.arrived(message);
        if is_shown {
            self.rename_selected(&renamed);
        }
    }

    /// The whole idea has arrived. `is_begun` if the user has just begun it here.
    pub(super) fn idea_read(&mut self, whole: Whole, is_begun: bool) {
        let id = whole.summary.id;
        self.ideas.read(whole);
        if is_begun && self.ideas.is_open && self.ideas.chosen.is_none() && self.form.is_none() {
            self.choose_idea(Some(id));
        }
    }

    /// Asks for the conversation on the screen, and leaves a text that nobody can send now.
    pub(super) fn check_ideas(&mut self) -> Vec<Command> {
        let purpose = self.form.as_ref().map(|form| &form.purpose);
        if matches!(purpose, Some(Purpose::Idea(Some(_)))) && !self.can_write() {
            self.leave();
            self.notice = Some("This idea is closed now. Your text is kept".into());
        }
        if !self.ideas.is_open || self.help || !self.ideas.shows_talk() {
            return Vec::new();
        }
        let is_connected = self.connection == super::Connection::Connected;
        let chosen = self.ideas.chosen;
        let Some(idea) = chosen.and_then(|id| self.ideas.find_mut(id)) else {
            return Vec::new();
        };
        idea.is_new = false;
        if idea.reading != Reading::Needed || !is_connected {
            return Vec::new();
        }
        idea.reading = Reading::Asked(None);
        vec![Command::ReadIdea {
            path: self.path.clone(),
            idea: idea.summary.id,
        }]
    }

    /// The text that the user has left for an idea.
    pub fn idea_draft(&self, id: Option<IdeaId>) -> Option<&Form> {
        self.draft(&Purpose::Idea(id))
    }

    /// Takes back what was not sent to the idea on the screen.
    pub(super) fn take_unsent_idea(&mut self) -> Option<super::sent::Sent> {
        self.ideas.talk_mut().take_unsent()
    }
}

#[cfg(test)]
mod tests;
