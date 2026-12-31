//! The ideas of an open project, as the page shows them: the list that every page of the project
//! gets, and the conversation of an idea, which only goes to a page that shows it. The daemon is
//! asked for a conversation when a page needs it for the first time.

use crate::chat::{self, Chat, cut};
use crate::daemon;
use crate::messages::{IdeaStatus, ListedIdea, ToPage, WorkingIdea};
use choreographer_client::Sender;
use choreographer_core::doing::short;
use choreographer_core::idea::{self, Idea, IdeaId, IdeaState, IdeaSummary};
use choreographer_core::image::ImageId;
use choreographer_core::protocol::{ChatMessage, Command, Event, Reply, Speaker};
use choreographer_core::question::QuestionId;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

/// What an agent does is one line in the list. Commands can be very long.
const MAX_DOING: usize = 80;

/// What a working agent does, as far as an event has said it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Doing {
    Writes,
    Runs(String),
}

/// The short forms of all ideas: first from `Opened`, and then from the events.
pub struct Ideas {
    all: Vec<IdeaSummary>,
    /// The newest message of an agent since the project was opened: its ID and its time.
    answers: BTreeMap<IdeaId, (i64, i64)>,
    /// What was known at first may have an answer up to this time.
    first: BTreeMap<IdeaId, i64>,
    doing: BTreeMap<IdeaId, Doing>,
}

impl Ideas {
    pub fn new(all: Vec<IdeaSummary>) -> Self {
        Self {
            first: all.iter().map(|one| (one.id, one.changed_at)).collect(),
            all,
            answers: BTreeMap::new(),
            doing: BTreeMap::new(),
        }
    }

    pub fn all(&self) -> &[IdeaSummary] {
        &self.all
    }

    pub fn has(&self, id: IdeaId) -> bool {
        self.all.iter().any(|one| one.id == id)
    }

    /// Returns whether the list looks different now.
    pub fn apply(&mut self, event: &Event) -> bool {
        match event {
            Event::IdeaChanged { idea } => {
                if !idea.is_working {
                    self.doing.remove(&idea.id);
                }
                match self.all.iter_mut().find(|one| one.id == idea.id) {
                    Some(known) => known.clone_from(idea),
                    None => self.all.push(idea.clone()),
                }
                true
            }
            Event::IdeaMessage { idea, message } => {
                let is_new = is_from_agent(message)
                    && (self.answers.get(idea)).is_none_or(|(id, _)| *id < message.id);
                if is_new {
                    self.answers.insert(*idea, (message.id, message.at));
                    self.doing.remove(idea);
                }
                is_new
            }
            Event::IdeaNow { idea, now } => match &now.running {
                Some(line) => self.does(*idea, Doing::Runs(line.clone())),
                None => self.doing.remove(idea).is_some(),
            },
            // It comes many times each second, and only the first one says something new.
            Event::IdeaText { idea, .. } => self.does(*idea, Doing::Writes),
            _ => false,
        }
    }

    fn does(&mut self, idea: IdeaId, doing: Doing) -> bool {
        let before = self.doing.insert(idea, doing);
        before.as_ref() != self.doing.get(&idea)
    }

    /// In the order of the TUI.
    pub fn list(&self) -> ToPage {
        let ideas = idea::ordered(&self.all, |one| one).concat();
        ToPage::Ideas {
            ideas: ideas.into_iter().map(|one| self.listed(one)).collect(),
        }
    }

    /// What the agents that work do now, on its own because it changes often.
    pub fn work(&self, path: &Path) -> ToPage {
        let working = self.all.iter().filter(|one| one.is_working);
        let words = |id: IdeaId| match self.doing.get(&id) {
            Some(Doing::Writes) => "writes".into(),
            Some(Doing::Runs(line)) => cut(&short(line, path), MAX_DOING),
            None => "works".into(),
        };
        ToPage::IdeaWork {
            working: working
                .map(|one| WorkingIdea {
                    id: one.id,
                    words: words(one.id),
                })
                .collect(),
        }
    }

    fn listed(&self, one: &IdeaSummary) -> ListedIdea {
        let status = match one.state {
            IdeaState::Planned => IdeaStatus::Planned,
            IdeaState::Closed => IdeaStatus::Closed,
            IdeaState::Open if one.is_working => IdeaStatus::Works,
            IdeaState::Open if one.problem.is_some() => IdeaStatus::Failed,
            IdeaState::Open if one.open_questions > 0 => IdeaStatus::Asks,
            IdeaState::Open if one.has_draft => IdeaStatus::Draft,
            IdeaState::Open => IdeaStatus::Open,
        };
        let answer = self.answers.get(&one.id).map(|(_, at)| *at);
        let first = self.first.get(&one.id).copied();
        ListedIdea {
            id: one.id,
            title: one.name(),
            status,
            waits: one.is_open()
                && (one.problem.is_some() || one.open_questions > 0 || one.draft_waits()),
            changed_at: one.changed_at,
            answered_at: answer.or(first).unwrap_or(0),
            problem: one.problem.clone().filter(|_| one.is_open()),
        }
    }
}

fn is_from_agent(message: &ChatMessage) -> bool {
    matches!(message.speaker, Speaker::Planner | Speaker::Mcp)
}

/// The conversation about one idea at one moment. A copy costs little.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TalkNow {
    chat: Chat,
    /// The questions that wait for the user.
    open: Vec<QuestionId>,
}

impl TalkNow {
    /// What a page does not have yet, if this is the last that it got.
    pub fn new_since(&self, last: Option<&Self>) -> impl Iterator<Item = ToPage> {
        let had = last.map(|last| &last.chat);
        let chat = (had != Some(&self.chat)).then(|| self.chat.new_since(had));
        let is_known = last.is_some_and(|last| last.open == self.open);
        // Before the messages, so that a question never looks as if it was over.
        let open = (!is_known).then(|| ToPage::IdeaQuestions {
            open: self.open.clone(),
        });
        open.into_iter().chain(chat)
    }

    fn differs_only_in_text(&self, other: &Self) -> bool {
        self.open == other.open && self.chat.differs_only_in_text(&other.chat)
    }
}

enum Talk {
    /// The daemon has not answered yet. Its answer has everything from before.
    Asked,
    Failed(ToPage),
    Read(Box<Reading>),
}

struct Reading {
    kept: chat::Kept,
    now: TalkNow,
}

impl Reading {
    fn new(path: &Path, mut idea: Idea) -> Self {
        let kept = chat::Kept::of_idea(path, &mut idea);
        let now = TalkNow {
            chat: kept.now(),
            open: idea.questions.iter().map(|one| one.id).collect(),
        };
        Self { kept, now }
    }

    /// Returns whether a page may have to hear of it.
    fn apply(&mut self, event: &Event) -> bool {
        match event {
            Event::IdeaMessage { message, .. } => self.kept.hear(message),
            Event::IdeaNow { now, .. } => self.kept.does(now),
            Event::IdeaText { from, text, .. } => {
                if !self.kept.grows(*from, text) {
                    return false;
                }
            }
            Event::IdeaChanged { idea } => self.kept.works(idea.is_working),
            Event::IdeaQuestionsChanged { questions, .. } => {
                self.now.open = questions.iter().map(|one| one.id).collect();
            }
            _ => return false,
        }
        self.now.chat = self.kept.now();
        true
    }
}

/// The conversations that pages have asked for.
#[derive(Default)]
pub struct Talks {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
struct State {
    /// To the daemon, on the connection that also brings the events: so the answer is in the right
    /// place between them. Nothing if the project is not open.
    daemon: Option<(Sender, PathBuf)>,
    /// The numbers of the requests.
    asked: BTreeMap<u64, IdeaId>,
    all: BTreeMap<IdeaId, Talk>,
}

impl State {
    fn ask(&mut self, idea: IdeaId) {
        let Some((sender, path)) = &mut self.daemon else {
            return;
        };
        let path = path.clone();
        // If this fails, the connection is over, and `end` follows.
        if let Ok(request) = sender.send(Command::ReadIdea { path, idea }) {
            self.asked.insert(request, idea);
            self.all.insert(idea, Talk::Asked);
        }
    }
}

impl Talks {
    /// The project is open now.
    pub fn begin(&self, sender: Sender, path: PathBuf) {
        *self.state.lock().unwrap() = State {
            daemon: Some((sender, path)),
            ..State::default()
        };
        self.changed.notify_all();
    }

    /// The connection to the daemon is gone. Pages keep what they have.
    pub fn end(&self) {
        *self.state.lock().unwrap() = State::default();
    }

    /// An answer on the connection with the events.
    pub fn answered(&self, request: u64, reply: Reply) {
        let mut state = self.state.lock().unwrap();
        let State { daemon, asked, all } = &mut *state;
        let (Some(id), Some((_, path))) = (asked.remove(&request), daemon) else {
            return;
        };
        let talk = match reply {
            Reply::Idea(idea) => Talk::Read(Box::new(Reading::new(path, *idea))),
            Reply::Error { message } => Talk::Failed(ToPage::Failed { message }),
            _ => Talk::Failed(daemon::unexpected()),
        };
        all.insert(id, talk);
        self.changed.notify_all();
    }

    pub fn apply(&self, event: &Event) {
        let id = match event {
            Event::IdeaChanged { idea } => idea.id,
            Event::IdeaMessage { idea, .. }
            | Event::IdeaNow { idea, .. }
            | Event::IdeaText { idea, .. }
            | Event::IdeaQuestionsChanged { idea, .. } => *idea,
            _ => return,
        };
        let mut state = self.state.lock().unwrap();
        if let Some(Talk::Read(reading)) = state.all.get_mut(&id)
            && reading.apply(event)
        {
            self.changed.notify_all();
        }
    }

    /// A page begins to show this idea, so one that could not be read is tried again.
    pub fn try_again(&self, idea: IdeaId) {
        let mut state = self.state.lock().unwrap();
        if matches!(state.all.get(&idea), Some(Talk::Failed(_))) {
            state.all.remove(&idea);
        }
    }

    /// Waits until there is something else than `last`, but not longer than `patience`, and with
    /// only a longer text until `text_from`. Nothing if the conversation is not there yet. An error
    /// says why it cannot be read.
    pub fn wait(
        &self,
        idea: IdeaId,
        last: Option<&TalkNow>,
        patience: Duration,
        text_from: Option<Instant>,
    ) -> Result<Option<TalkNow>, ToPage> {
        let end = Instant::now() + patience;
        let mut state = self.state.lock().unwrap();
        loop {
            if !state.all.contains_key(&idea) {
                state.ask(idea);
            }
            let now = match state.all.get(&idea) {
                Some(Talk::Failed(problem)) => return Err(problem.clone()),
                Some(Talk::Read(reading)) => Some(&reading.now),
                Some(Talk::Asked) | None => None,
            };
            let until = match (now, last) {
                (None, _) => end,
                (Some(now), Some(last)) if now == last => end,
                (Some(now), Some(last)) if now.differs_only_in_text(last) => {
                    text_from.map_or(end, |from| from.min(end))
                }
                _ => return Ok(now.cloned()),
            };
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(now.cloned());
            }
            state = self.changed.wait_timeout(state, left).unwrap().0;
        }
    }

    /// The file of an image in one of the conversations.
    pub fn image(&self, image: ImageId) -> Option<String> {
        let state = self.state.lock().unwrap();
        state.all.values().find_map(|talk| match talk {
            Talk::Read(reading) => reading.now.chat.image(image).map(String::from),
            _ => None,
        })
    }
}
