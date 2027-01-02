//! Ideas that the user discusses before any task exists. Each has a conversation of its own.
//! `view/ideas.rs` draws them, and covers the panes with it.

use super::choosing::Asked;
use super::conversation::Conversation;
use super::draft::{self, Drafted};
use super::help::Help;
use super::images::Place;
use super::{Action, App, Confirm, architect, handed_over};
use crate::form::{Form, Purpose};
use crate::links::Links;
use choreographer_client::images::Draft;
use choreographer_core::assignment::Question;
use choreographer_core::graph::Edit;
use choreographer_core::idea::{
    self, DECIDE_REST, Decision, Idea as Whole, IdeaId, IdeaState, IdeaSummary,
};
use choreographer_core::protocol::{ChatMessage, Command, PlannerNow, Speaker};
use choreographer_core::question::QuestionId;
use choreographer_texts::tui as texts;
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

/// The part of an idea to which the user goes from elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wanted {
    /// The list to answer its current question.
    Question,
    Draft,
}

#[derive(Debug)]
pub struct Idea {
    pub summary: IdeaSummary,
    pub talk: Conversation,
    pub reading: Reading,
    /// The agent has written something that the user has not looked at.
    pub is_new: bool,
    /// What was settled, the oldest first.
    pub decisions: Vec<Decision>,
    pub drafted: Drafted,
    /// The question that the keys are about. Without it, or if it is over, it is the oldest one.
    question: Option<QuestionId>,
    /// The first visible line of the questions, the decisions and the draft.
    pub settled_top: Cell<usize>,
    /// The current question has to be moved into view.
    pub reveal_question: Cell<bool>,
    /// The same for the draft.
    pub reveal_draft: Cell<bool>,
}

impl Idea {
    fn new(summary: IdeaSummary, links: Links) -> Self {
        Self {
            summary,
            talk: Conversation::new(links),
            reading: Reading::Needed,
            is_new: false,
            decisions: Vec::new(),
            drafted: Drafted::default(),
            question: None,
            settled_top: Cell::default(),
            reveal_question: Cell::default(),
            reveal_draft: Cell::default(),
        }
    }

    pub fn title(&self) -> String {
        self.summary.name()
    }

    /// The questions that the user can answer, the oldest first.
    pub fn questions(&self) -> &[Question] {
        match self.is_open() {
            true => &self.talk.questions,
            false => &[],
        }
    }

    pub fn current_question(&self) -> Option<QuestionId> {
        let mut questions = self.questions().iter();
        let chosen = questions.find(|one| Some(one.id) == self.question);
        chosen.or(self.questions().first()).map(|one| one.id)
    }

    /// The current question, or another one if the architect decides that.
    fn question_for_user(&self) -> Option<QuestionId> {
        let current = self.current_question();
        let waits = |one: &&Question| one.with_architect_since().is_none();
        let mut waiting = self.questions().iter().filter(waits);
        let same = waiting.clone().find(|one| Some(one.id) == current);
        same.or(waiting.next()).map(|one| one.id).or(current)
    }

    /// Whether there is something to show beside the conversation.
    fn has_settled(&self) -> bool {
        !self.questions().is_empty()
            || !self.decisions.is_empty()
            || self.has_draft()
            || !self.drafted.planned.is_empty()
    }

    pub fn is_open(&self) -> bool {
        self.summary.is_open()
    }

    /// Whether the user should look at it.
    fn waits(&self) -> bool {
        let summary = &self.summary;
        // As long as the architect is asked, its answer follows by itself.
        let has_answer = self.is_new && summary.architect_since.is_none();
        let needs_user = has_answer || summary.problem.is_some() || summary.needs_answer();
        self.is_open() && (needs_user || summary.draft_waits())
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
    /// The questions, the decisions and the draft have no column of their own, so a switch leads to them. Drawing
    /// sets it.
    pub has_switch: Cell<bool>,
    /// They are there instead of the conversation, if there is a switch.
    is_switched: bool,
    /// The open list for an answer did not fit into the column, so it stays in the place of the
    /// conversation. Drawing sets it.
    pub list_covers: Cell<bool>,
    /// What the user wants to see of this idea, as soon as it has been read.
    asks_for: Option<(IdeaId, Wanted)>,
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

    /// Whether the user sees this idea, and not only its name.
    pub fn shows(&self, id: IdeaId) -> bool {
        self.is_open && self.chosen == Some(id) && self.shows_talk()
    }

    /// Whether the idea on the screen has questions, decisions, a draft or tasks.
    pub fn has_settled(&self) -> bool {
        self.chosen().is_some_and(Idea::has_settled)
    }

    /// Whether they are in the place of the conversation.
    pub fn shows_settled(&self) -> bool {
        self.has_switch.get() && self.is_switched && self.has_settled()
    }

    /// Scrolls the questions, the decisions and the draft.
    pub(super) fn scroll_settled(&self, step: isize) {
        if let Some(idea) = self.chosen() {
            super::scroll(&idea.settled_top, step);
        }
    }

    /// The question of an idea, if the user can answer it.
    pub(super) fn question(&self, idea: IdeaId, id: QuestionId) -> Option<&Question> {
        let mut questions = self.find(idea)?.questions().iter();
        questions.find(|one| one.id == id)
    }

    /// Makes room for the list with the answers to this question of the chosen idea.
    pub(super) fn show_question(&mut self, id: QuestionId) {
        self.hides_talk = false;
        self.list_covers.set(false);
        let chosen = self.chosen;
        if let Some(idea) = chosen.and_then(|chosen| self.find_mut(chosen)) {
            idea.question = Some(id);
        }
    }

    pub fn chosen(&self) -> Option<&Idea> {
        self.find(self.chosen?)
    }

    pub fn chosen_id(&self) -> Option<IdeaId> {
        self.chosen
    }

    pub(super) fn find(&self, id: IdeaId) -> Option<&Idea> {
        self.all.iter().find(|idea| idea.summary.id == id)
    }

    pub(super) fn all_mut(&mut self) -> impl Iterator<Item = &mut Idea> {
        self.all.iter_mut()
    }

    fn find_mut(&mut self, id: IdeaId) -> Option<&mut Idea> {
        self.all.iter_mut().find(|idea| idea.summary.id == id)
    }

    /// Those that can go on, and then the others.
    pub fn ordered(&self) -> [Vec<&Idea>; 2] {
        idea::ordered(&self.all, |idea| &idea.summary)
    }

    pub fn summaries(&self) -> impl Iterator<Item = &IdeaSummary> {
        self.all.iter().map(|idea| &idea.summary)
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
            let title = idea::title(sent.said());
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
                self.all.push(Idea::new(summary, self.links.clone()));
                self.all.last_mut().expect("it was just added")
            }
        };
        if !is_working {
            idea.talk.stops();
        }
        if idea.summary.state == IdeaState::Planned {
            idea.drafted.begins_again();
        }
    }

    pub(super) fn questions_changed(&mut self, id: IdeaId, questions: Vec<Question>) {
        if let Some(idea) = self.find_mut(id) {
            idea.talk.questions = questions;
        }
    }

    pub(super) fn decisions_changed(&mut self, id: IdeaId, decisions: Vec<Decision>) {
        if let Some(idea) = self.find_mut(id) {
            idea.decisions = decisions;
        }
    }

    pub(super) fn draft_changed(&mut self, id: IdeaId, edits: Vec<Edit>) {
        if let Some(idea) = self.find_mut(id) {
            idea.drafted.arrived(edits);
        }
    }

    /// The user has written or answered.
    pub(super) fn compare_from_now(&mut self, id: IdeaId) {
        if let Some(idea) = self.find_mut(id) {
            idea.drafted.compare_from_now();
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
        idea.decisions = whole.decisions;
        idea.drafted.read(whole.draft.edits);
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
        self.leave_choice();
        self.ideas.asks_for = None;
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
        self.ideas.asks_for = None;
        if self.ideas.chosen != id {
            self.leave_choice();
            self.ideas.chosen = id;
            self.ideas.is_switched = false;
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

    /// Shows an idea with the list to answer this question, or else one that waits for the user.
    pub(super) fn ask_about_idea(&mut self, id: IdeaId, question: Option<QuestionId>) {
        if !self.ideas.is_open {
            self.open_ideas();
        }
        self.open_idea(Some(id));
        let Some(idea) = self.ideas.chosen() else {
            return;
        };
        if idea.reading != Reading::Done {
            // Its questions are not known, or are those from before the connection was lost.
            self.ideas.asks_for = Some((id, Wanted::Question));
        } else if let Some(question) = question.or(idea.question_for_user()) {
            self.answer(Asked::Idea(id, question));
        }
    }

    /// Shows an idea at its draft, about which the user can decide there.
    pub(super) fn open_idea_draft(&mut self, id: IdeaId) {
        if !self.ideas.is_open {
            self.open_ideas();
        }
        self.open_idea(Some(id));
        let idea = self.ideas.chosen();
        if idea.is_some_and(|idea| idea.reading != Reading::Done) {
            // The draft is not known, or is the one from before the connection was lost.
            self.ideas.asks_for = Some((id, Wanted::Draft));
        } else {
            self.show_draft();
        }
    }

    /// The question of the idea on the screen that the keys are about.
    pub fn idea_question(&self) -> Option<(IdeaId, QuestionId)> {
        let idea = self.ideas.chosen()?;
        Some((idea.summary.id, idea.current_question()?))
    }

    /// Makes the next open question the current one, and after the last one the first.
    fn next_idea_question(&mut self) {
        let current = self.idea_question();
        let chosen = self.ideas.chosen;
        let Some(idea) = chosen.and_then(|id| self.ideas.find_mut(id)) else {
            return;
        };
        let ids: Vec<_> = idea.questions().iter().map(|one| one.id).collect();
        let index = ids
            .iter()
            .position(|id| Some(*id) == current.map(|(_, id)| id));
        if let Some(index) = index {
            idea.question = Some(ids[(index + 1) % ids.len()]);
            idea.reveal_question.set(true);
            self.ideas.is_switched = true;
        }
    }

    /// Lets the agent end the discussion, after the user has confirmed it.
    pub(super) fn decide_rest(&mut self, id: IdeaId) -> Vec<Action> {
        let idea = self.ideas.chosen();
        if idea.is_none_or(|idea| idea.summary.id != id || !idea.is_open()) {
            self.notice = Some(texts::notices::IDEA_CLOSED.into());
            return Vec::new();
        }
        self.tell_idea(Some(id), DECIDE_REST.into(), Vec::new())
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
            if let Some(idea) = idea {
                self.ideas.compare_from_now(idea);
            }
            let at = (self.clock)();
            self.ideas.is_switched = false;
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
            self.notice = Some(texts::notices::IDEA_CLOSED_WRITE.into());
        }
    }

    /// Shows the draft of the idea on the screen where there is no room for everything.
    pub(super) fn show_draft(&mut self) {
        let Some(idea) = self.ideas.chosen().filter(|idea| idea.has_draft()) else {
            return;
        };
        idea.reveal_draft.set(true);
        self.ideas.hides_talk = false;
        if !std::mem::replace(&mut self.ideas.is_switched, true) && self.ideas.has_switch.get() {
            self.leave_text();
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
            KeyCode::Down | KeyCode::Char('j') if !self.ideas.shows_list() => self.scroll_idea(1),
            KeyCode::Up | KeyCode::Char('k') if !self.ideas.shows_list() => self.scroll_idea(-1),
            KeyCode::Down | KeyCode::Char('j') => self.choose_idea(self.ideas.next(1)),
            KeyCode::Up | KeyCode::Char('k') => self.choose_idea(self.ideas.next(-1)),
            KeyCode::PageDown => self.scroll_idea(PAGE),
            KeyCode::PageUp => self.scroll_idea(-PAGE),
            KeyCode::Char(']') => self.ideas.scroll_settled(PAGE / 2),
            KeyCode::Char('[') => self.ideas.scroll_settled(-PAGE / 2),
            KeyCode::Char('v') if self.ideas.has_switch.get() => {
                self.ideas.is_switched = !self.ideas.is_switched;
                self.leave_text();
            }
            KeyCode::Tab => self.next_idea_question(),
            KeyCode::Char('a') => {
                if let Some((id, _)) = chosen {
                    let waits = self
                        .ideas
                        .chosen()
                        .is_some_and(|idea| idea.is_open() && idea.summary.open_questions > 0);
                    let question = self.idea_question().map(|(_, question)| question);
                    if waits || question.is_some() {
                        self.ask_about_idea(id, question);
                    } else {
                        self.notice = Some(texts::notices::IDEA_WITHOUT_QUESTION.into());
                    }
                }
            }
            KeyCode::Char('X') => {
                if let Some((idea, question)) = self.idea_question() {
                    self.confirming = Some(Confirm::DismissInIdea(idea, question));
                }
            }
            handed_over::KEY => return Some(self.hand_over().unwrap_or_default()),
            draft::ACCEPT => self.ask_to_plan(),
            architect::STOP => self.ask_to_stop_architect(),
            KeyCode::Char('d') => {
                if let Some((id, true)) = chosen {
                    self.confirming = Some(Confirm::DecideRest(id));
                }
            }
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
            KeyCode::Char(
                '?' | 'q' | 'S' | 'P' | 'E' | 'o' | 'p' | 'b' | 'u' | 'C' | 'G' | 'T',
            ) => {
                return None;
            }
            _ => {}
        }
        Some(Vec::new())
    }

    /// Scrolls the conversation, or what is in its place.
    fn scroll_idea(&self, step: isize) {
        match self.ideas.shows_settled() {
            true => self.ideas.scroll_settled(step),
            false => self.talk().follow.move_by(step),
        }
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
        self.ideas.fit(&self.plan);
        if is_begun && self.ideas.is_open && self.ideas.chosen.is_none() && self.form.is_none() {
            self.choose_idea(Some(id));
        }
        // Whatever the user does meanwhile goes on.
        let is_free = self.form.is_none() && self.confirming.is_none();
        let asks_for = self.ideas.asks_for.take_if(|(asks, _)| *asks == id);
        if let Some((_, wanted)) = asks_for
            && is_free
            && self.ideas.shows(id)
        {
            match wanted {
                Wanted::Question => self.ask_about_idea(id, None),
                Wanted::Draft => self.open_idea_draft(id),
            }
        }
    }

    /// Asks for the conversation on the screen, and leaves a text that nobody can send now.
    pub(super) fn check_ideas(&mut self) -> Vec<Command> {
        let purpose = self.form.as_ref().map(|form| &form.purpose);
        if matches!(purpose, Some(Purpose::Idea(Some(_)))) && !self.can_write() {
            self.leave();
            self.notice = Some(texts::notices::IDEA_CLOSED_TEXT_KEPT.into());
        }
        if !self.ideas.is_open || self.help == Help::Complete || !self.ideas.shows_talk() {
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
pub mod tests;
