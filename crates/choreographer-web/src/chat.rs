//! A conversation with the planner or with the agent of an idea, as the page shows it. A page gets
//! all messages once, and then only what is new. The text that the agent writes grows many times each
//! second.

use crate::images::shown_name;
use crate::markdown::{self, is_unsafe};
use crate::messages::{
    Asked, AskedOption, Author, Icon, Message, Picture, SeenPicture, SessionState, ToPage, Writing,
};
use crate::settled;
use choreographer_core::doing::doing;
use choreographer_core::fresh::{self, FreshStart};
use choreographer_core::idea::Idea;
use choreographer_core::image::ImageId;
use choreographer_core::project::{Project, ProjectState};
use choreographer_core::protocol::{ChatMessage, Event, Opened, PlannerNow, Speaker};
use choreographer_core::question::{Part, title};
use choreographer_core::report;
use choreographer_core::seen::SeenImage;
use choreographer_texts::web as texts;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// As many as the daemon sends at first.
const MAX_MESSAGES: usize = 200;
/// What the planner does is one line. Commands can be very long.
const MAX_DOING: usize = 200;

/// What this keeps of a conversation: first from [`Opened`] or an [`Idea`], and then from the events.
pub struct Kept {
    path: PathBuf,
    state: ProjectState,
    /// The agent is in a turn.
    is_working: bool,
    messages: Vec<Arc<Message>>,
    /// The titles of the questions by the ID of their messages, because an answer says what it is
    /// about.
    titles: BTreeMap<i64, String>,
    images: Arc<BTreeMap<ImageId, String>>,
    /// Those that the planner opened since the oldest message, in this order.
    seen: Arc<Vec<SeenPicture>>,
    read: i64,
    now: Option<PlannerNow>,
    /// What the planner has written of a message that is not complete.
    writing: String,
    session: Option<SessionState>,
    /// When the architect was asked what it has not answered yet.
    architect_since: Option<i64>,
}

/// The conversation at one moment. A copy costs little, because it shares the messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chat {
    /// Oldest first.
    messages: Vec<Arc<Message>>,
    /// The files of the images, for the server only. Also those of messages that were here before,
    /// because a page can have more of them.
    images: Arc<BTreeMap<ImageId, String>>,
    seen: Arc<Vec<SeenPicture>>,
    read: i64,
    does: Option<String>,
    writing: String,
    session: Option<SessionState>,
    architect_since: Option<i64>,
}

/// The ID of the oldest message that the page shows, or 0 if there are no older ones.
pub fn oldest(opened: &Opened) -> i64 {
    let first = opened.chat.len().checked_sub(MAX_MESSAGES);
    first.map_or(0, |first| opened.chat[first].id)
}

impl Kept {
    /// Takes the conversation out of `opened`. `seen` are the images that the planner opened.
    pub fn new(opened: &mut Opened, seen: Vec<SeenImage>) -> Self {
        let mut kept = Self {
            path: PathBuf::new(),
            state: opened.project.state,
            is_working: false,
            messages: Vec::new(),
            titles: BTreeMap::new(),
            images: Arc::default(),
            seen: Arc::default(),
            read: opened.planner_read.unwrap_or(0),
            now: opened.planner_now.take(),
            writing: std::mem::take(&mut opened.planner_text),
            session: None,
            architect_since: None,
        };
        for message in std::mem::take(&mut opened.chat) {
            kept.add(&message);
        }
        for image in &seen {
            kept.add_seen(image);
        }
        kept.project_changed(&opened.project);
        kept
    }

    /// The conversation with the agent of an idea, which is in a project at this path. The project
    /// can also be stopped.
    pub fn of_idea(path: &Path, idea: &mut Idea) -> Self {
        let mut kept = Self {
            path: path.to_owned(),
            state: ProjectState::Active,
            is_working: idea.summary.is_working,
            messages: Vec::new(),
            titles: BTreeMap::new(),
            images: Arc::default(),
            seen: Arc::default(),
            read: 0,
            now: idea.agent_now.take(),
            writing: std::mem::take(&mut idea.agent_text),
            session: None,
            architect_since: idea.summary.architect_since,
        };
        for message in &idea.messages {
            kept.add(message);
        }
        kept
    }

    /// Returns whether the conversation has changed. The events of ideas are in `ideas.rs`.
    pub fn apply(&mut self, event: &Event) -> bool {
        match event {
            Event::ProjectChanged { project } => self.project_changed(project),
            Event::Chat { message } => self.hear(message),
            Event::PlannerSaw { image } => return self.add_seen(image),
            Event::PlannerRead { message } => self.read = self.read.max(*message),
            Event::PlannerNow { now } => self.does(now),
            Event::PlannerText { from, text } => return self.grows(*from, text),
            _ => return false,
        }
        true
    }

    /// A new message, or a new state of one.
    pub fn hear(&mut self, message: &ChatMessage) {
        let is_known = self.messages.iter().any(|known| known.id == message.id);
        let is_asked = !message.asks.is_empty() || message.for_architect;
        if !is_known && message.speaker == Speaker::Planner && !is_asked {
            // It takes the place of the text that has grown until now.
            self.stops();
        }
        self.add(message);
    }

    pub fn does(&mut self, now: &PlannerNow) {
        self.now = Some(now.clone());
    }

    /// The text of the agent goes on from there. Returns whether it has changed.
    pub fn grows(&mut self, from: usize, text: &str) -> bool {
        // Without this place, the whole text arrives later anyway.
        if !self.writing.is_char_boundary(from) {
            return false;
        }
        self.writing.truncate(from);
        self.writing.push_str(text);
        true
    }

    /// Whether the agent is in a turn.
    pub fn works(&mut self, is_working: bool) {
        self.is_working = is_working;
        if !is_working {
            self.stops();
        }
    }

    /// Since when the agent waits for the architect, or that it does not.
    pub fn asks_architect(&mut self, since: Option<i64>) {
        self.architect_since = since;
    }

    /// Nothing for a stopped project, as with its tasks.
    pub fn shown(&self) -> Option<Chat> {
        (self.state != ProjectState::Stopped).then(|| self.now())
    }

    pub fn now(&self) -> Chat {
        let writes = !self.writing.is_empty();
        let now = self.now.as_ref().filter(|_| self.is_working && !writes);
        Chat {
            messages: self.messages.clone(),
            images: self.images.clone(),
            seen: self.seen.clone(),
            read: self.read,
            does: now.map(|now| match &now.running {
                Some(line) => cut(&doing(line, &self.path), MAX_DOING),
                None => texts::conversation::THINKING.into(),
            }),
            writing: self.writing.clone(),
            session: self.session.clone(),
            architect_since: self.architect_since,
        }
    }

    fn project_changed(&mut self, project: &Project) {
        self.path.clone_from(&project.path);
        self.state = project.state;
        self.session = project.planner_session.as_ref().map(shown_session);
        self.asks_architect(project.architect_since);
        self.works(project.planning);
    }

    /// The agent has written its message, or ended its turn.
    fn stops(&mut self) {
        self.now = None;
        self.writing.clear();
    }

    /// Adds a new message, or the new state of one.
    fn add(&mut self, message: &ChatMessage) {
        if !message.asks.is_empty() {
            self.titles.insert(message.id, title(&message.asks));
        }
        if !message.images.is_empty() {
            let files = message.images.iter();
            let files = files.map(|image| (image.id, image.file.clone()));
            Arc::make_mut(&mut self.images).extend(files);
        }
        let place = self.messages.partition_point(|one| one.id < message.id);
        let shown = Arc::new(self.shown_message(message, place));
        match self.messages.get_mut(place) {
            Some(known) if known.id == message.id => *known = shown,
            // It is older than what the daemon sent, so it would leave a gap.
            Some(_) => {}
            None => self.messages.push(shown),
        }
        let excess = self.messages.len().saturating_sub(MAX_MESSAGES);
        if excess == 0 {
            return;
        }
        self.messages.drain(..excess);
        let first = self.messages[0].id;
        if self.seen.iter().any(|image| image.after < first) {
            Arc::make_mut(&mut self.seen).retain(|image| image.after >= first);
        }
    }

    /// Returns whether it is new.
    fn add_seen(&mut self, image: &SeenImage) -> bool {
        let id = format!("{} {} {}", image.entry.run, image.entry.number, image.file);
        if self.seen.iter().any(|known| known.id == id) {
            return false;
        }
        Arc::make_mut(&mut self.seen).push(SeenPicture {
            id,
            file: image.file.clone(),
            after: image.after.unwrap_or(0),
        });
        true
    }

    /// `place` is how many messages are before it.
    fn shown_message(&self, message: &ChatMessage, place: usize) -> Message {
        let from = match message.speaker {
            Speaker::User => Author::User {},
            Speaker::Planner => Author::Planner {},
            Speaker::Mcp => Author::Agent {},
            Speaker::Architect => Author::Architect {},
            Speaker::Event => {
                let outcome = report::outcome(message.text.lines().next().unwrap_or_default());
                let icon = outcome.and_then(|outcome| match outcome.symbol {
                    "\u{2713}" => Some(Icon::Done),
                    "\u{2717}" => Some(Icon::Failed),
                    "\u{2013}" => Some(Icon::Cancelled),
                    "?" => Some(Icon::Answer),
                    _ => None,
                });
                Author::Report { icon }
            }
        };
        let is_report = message.speaker == Speaker::Event;
        let text = match message.speaker {
            // What the architect decided, and why, is nowhere else.
            Speaker::Event if message.text.starts_with("The architect ") => {
                markdown::parse(&message.text)
            }
            Speaker::Event => markdown::plain(report::short(&message.text, cut)),
            _ if message.asks.is_empty() => markdown::parse(&message.text),
            _ => Vec::new(),
        };
        let by_agent = matches!(message.speaker, Speaker::Mcp | Speaker::Architect)
            && message.closes.is_some();
        let answered_by = by_agent.then(|| {
            let words = settled::answered(message.settled_by.as_ref());
            words.unwrap_or(texts::conversation::ANSWERED_BY_AGENT.into())
        });
        let who = settled::adviser(message).or(answered_by);
        let is_user = message.speaker == Speaker::User;
        let is_own = is_user && message.closes.is_none();
        Message {
            id: message.id,
            from,
            who,
            at: message.at,
            text,
            asks: message.asks.iter().map(asked).collect(),
            answers: message
                .closes
                .filter(|_| !is_report)
                .and_then(|question| self.title_for_answer(question.0, place)),
            for_architect: message.for_architect,
            images: message
                .images
                .iter()
                .map(|one| Picture {
                    id: one.id,
                    name: shown_name(&one.name),
                })
                .collect(),
            is_unfinished: message.is_unfinished,
            source: is_own.then(|| message.text.clone()),
        }
    }

    /// Nothing if the answer directly follows its question, because that is clear.
    fn title_for_answer(&self, question: i64, place: usize) -> Option<String> {
        let mut before = self.messages[..place].iter().rev();
        let last = before.find(|one| !matches!(one.from, Author::Report { .. }));
        if last.is_some_and(|last| last.id == question) {
            return None;
        }
        let title = self.titles.get(&question);
        Some(title.map_or("an earlier question".into(), |title| cut(title, 100)))
    }
}

impl Chat {
    /// The file of an image in the conversation.
    pub fn image(&self, id: ImageId) -> Option<&str> {
        self.images.get(&id).map(String::as_str)
    }

    /// What a page does not have yet, if this is the last that it got.
    pub fn new_since(&self, last: Option<&Self>) -> ToPage {
        let blocks = markdown::parse(&self.writing);
        let had = last.map(|last| markdown::parse(&last.writing));
        let same = had.iter().flatten().zip(&blocks);
        let keep = same.take_while(|(old, new)| old == new).count();
        let writing = Writing {
            keep,
            blocks: blocks.into_iter().skip(keep).collect(),
        };
        // If it has missed too much, the newest messages do not follow the ones that it has.
        let newest = last.and_then(|last| last.messages.last());
        let goes_on = last.filter(|_| {
            newest.is_none_or(|newest| self.messages.iter().any(|one| one.id == newest.id))
        });
        let is_new = |one: &&Arc<Message>| {
            goes_on.is_none_or(|last| {
                let place = last.messages.binary_search_by_key(&one.id, |old| old.id);
                place.map_or(true, |place| last.messages[place] != **one)
            })
        };
        let messages = self.messages.iter().filter(is_new);
        let seen = self.seen.iter().filter(|image| {
            goes_on.is_none_or(|last| !last.seen.iter().any(|old| old.id == image.id))
        });
        ToPage::Conversation {
            messages: messages.map(|one| (**one).clone()).collect(),
            seen: seen.cloned().collect(),
            is_all: goes_on.is_none(),
            read: self.read,
            does: self.does.clone(),
            writing: Box::new(writing),
            session: self.session.clone().map(Box::new),
            architect_since: self.architect_since,
        }
    }

    /// Whether the other one has the same, apart from the text that the planner writes.
    pub fn differs_only_in_text(&self, other: &Self) -> bool {
        self.messages == other.messages
            && self.seen == other.seen
            && self.read == other.read
            && self.does == other.does
            && self.session == other.session
            && self.architect_since == other.architect_since
            && self.writing != other.writing
    }
}

fn shown_session(session: &fresh::PlannerSession) -> SessionState {
    match session.fresh_start {
        None => SessionState::GoesOn {
            question: session.question(),
        },
        Some(FreshStart::Waits) => SessionState::Waits {
            words: fresh::WAITS.into(),
        },
        Some(FreshStart::Runs) => SessionState::StartsFresh {},
    }
}

/// The question in short, with the titles of its options.
fn asked(part: &Part) -> Asked {
    let options = part.options.iter().map(|option| AskedOption {
        title: markdown::parse(&option.title),
        is_recommended: option.recommendation.is_some(),
    });
    Asked {
        text: markdown::parse(&part.question),
        options: options.collect(),
    }
}

/// One line with at most so many characters.
pub fn cut(text: &str, length: usize) -> String {
    let text = text.replace(|c| c == '\n' || is_unsafe(c), " ");
    if text.chars().count() <= length {
        return text;
    }
    let start: String = text.chars().take(length.saturating_sub(1)).collect();
    format!("{start}\u{2026}")
}

#[cfg(test)]
mod tests;
