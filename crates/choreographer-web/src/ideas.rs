//! The ideas of an open project, as the page shows them: the list that every page of the project
//! gets, and the conversation of an idea, which only goes to a page that shows it. The daemon is
//! asked for a conversation when a page needs it for the first time.

use crate::chat::{self, Chat, cut};
use crate::daemon;
use crate::drafted;
use crate::handed_over;
use crate::markdown;
use crate::messages::{IdeaDecision, IdeaStatus, ListedIdea, ToPage, WorkingIdea};
use crate::overview::idea_question;
use crate::settled;
use choreographer_client::Sender;
use choreographer_core::assignment::Question;
use choreographer_core::doing::short;
use choreographer_core::graph::{Author, Edit};
use choreographer_core::idea::{self, Decision, Idea, IdeaId, IdeaState, IdeaSummary};
use choreographer_core::image::ImageId;
use choreographer_core::protocol::{ChatMessage, Command, Event, Plan, Reply, Speaker};
use choreographer_core::question::QuestionId;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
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
        self.find(id).is_some()
    }

    pub fn find(&self, id: IdeaId) -> Option<&IdeaSummary> {
        self.all.iter().find(|one| one.id == id)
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
    pub fn list(&self, plan: &Plan) -> ToPage {
        let ideas = idea::ordered(&self.all, |one| one).concat();
        ToPage::Ideas {
            ideas: ideas
                .into_iter()
                .map(|one| self.listed(one, plan))
                .collect(),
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

    fn listed(&self, one: &IdeaSummary, plan: &Plan) -> ListedIdea {
        let status = match one.state {
            IdeaState::Planned => IdeaStatus::Planned,
            IdeaState::Closed => IdeaStatus::Closed,
            IdeaState::Open if one.is_working => IdeaStatus::Works,
            IdeaState::Open if one.architect_since.is_some() => IdeaStatus::AsksArchitect,
            IdeaState::Open if one.problem.is_some() => IdeaStatus::Failed,
            IdeaState::Open if one.needs_answer() => IdeaStatus::Asks,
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
                && (one.problem.is_some() || one.needs_answer() || one.draft_waits()),
            changed_at: one.changed_at,
            answered_at: answer.or(first).unwrap_or(0),
            problem: one.problem.clone().filter(|_| one.is_open()),
            questions: match one.is_open() {
                true => one
                    .open_questions
                    .saturating_sub(one.questions_with_architect),
                false => 0,
            },
            decisions: one.decisions,
            planned: drafted::tasks_of(one.id, plan).count(),
        }
    }
}

fn is_from_agent(message: &ChatMessage) -> bool {
    !matches!(message.speaker, Speaker::User | Speaker::Event)
}

/// The conversation about one idea at one moment. A copy costs little.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TalkNow {
    chat: Chat,
    questions: Arc<ToPage>,
    decisions: Arc<ToPage>,
    draft: Arc<ToPage>,
}

impl TalkNow {
    /// What a page does not have yet, if this is the last that it got.
    pub fn new_since(&self, last: Option<&Self>) -> impl Iterator<Item = ToPage> {
        let had = last.map(|last| &last.chat);
        let chat = (had != Some(&self.chat)).then(|| self.chat.new_since(had));
        let changed = |part: fn(&Self) -> &Arc<ToPage>| {
            let is_known = last.is_some_and(|last| part(last) == part(self));
            (!is_known).then(|| (**part(self)).clone())
        };
        // Before the messages, so that a question never looks as if it was over.
        [
            changed(|now| &now.questions),
            changed(|now| &now.decisions),
            changed(|now| &now.draft),
            chat,
        ]
        .into_iter()
        .flatten()
    }

    fn differs_only_in_text(&self, other: &Self) -> bool {
        self.questions == other.questions
            && self.decisions == other.decisions
            && self.draft == other.draft
            && self.chat.differs_only_in_text(&other.chat)
    }
}

enum Talk {
    /// The daemon has not answered yet. Its answer has everything from before.
    Asked,
    Failed(ToPage),
    Read(Box<Reading>),
}

struct Reading {
    id: IdeaId,
    is_open: bool,
    /// When the architect was asked what it has not answered yet.
    architect_since: Option<i64>,
    kept: chat::Kept,
    questions: Vec<Question>,
    decisions: Vec<Decision>,
    /// The connected agents that have answered questions.
    answered: BTreeMap<QuestionId, String>,
    draft: Vec<Edit>,
    now: TalkNow,
}

impl Reading {
    fn new(path: &Path, plan: &Plan, mut idea: Idea) -> Self {
        let kept = chat::Kept::of_idea(path, &mut idea);
        let nothing = Arc::new(ToPage::Done {});
        let now = TalkNow {
            chat: kept.now(),
            questions: nothing.clone(),
            decisions: nothing.clone(),
            draft: nothing,
        };
        let mut reading = Self {
            id: idea.summary.id,
            is_open: idea.summary.is_open(),
            architect_since: idea.summary.architect_since,
            kept,
            questions: idea.questions,
            decisions: idea.decisions,
            answered: BTreeMap::new(),
            draft: idea.draft.edits,
            now,
        };
        for message in &idea.messages {
            reading.remember_answer(message);
        }
        reading.show_questions();
        reading.show_decisions();
        reading.show_draft(plan);
        reading
    }

    /// Those that the user can answer.
    fn open_questions(&self) -> &[Question] {
        match self.is_open {
            true => &self.questions,
            false => &[],
        }
    }

    /// What the user can put into the plan. Empty if there is nothing.
    fn open_draft(&self) -> &[Edit] {
        match self.is_open {
            true => &self.draft,
            false => &[],
        }
    }

    fn show_questions(&mut self) {
        let open = self.open_questions().iter();
        let deciding = open.clone().filter_map(Question::with_architect_since);
        let stops_more = handed_over::stops_more(self.architect_since, deciding.count());
        let questions = open.map(|one| idea_question(one, stops_more)).collect();
        self.now.questions = Arc::new(ToPage::IdeaQuestions { questions });
    }

    fn show_decisions(&mut self) {
        let decisions = self.decisions.iter().map(|decision| {
            // What follows from the answer of a connected agent or the architect was not decided by
            // the user.
            let answer = decision.question.and_then(|id| self.answered.get(&id));
            IdeaDecision {
                text: markdown::parse(&decision.text),
                who: match (answer, decision.by) {
                    (Some(who), _) => who.clone(),
                    (None, Author::User) => "you".into(),
                    (None, Author::Planner | Author::Mcp) => "agent".into(),
                },
            }
        });
        let decisions = decisions.collect();
        self.now.decisions = Arc::new(ToPage::IdeaDecisions { decisions });
    }

    fn show_draft(&mut self, plan: &Plan) {
        self.now.draft = Arc::new(drafted::shown(self.id, self.open_draft(), plan));
    }

    /// Returns whether a connected agent or the architect has answered a question with it.
    fn remember_answer(&mut self, message: &ChatMessage) -> bool {
        let is_for_user = matches!(message.speaker, Speaker::Mcp | Speaker::Architect);
        let Some(question) = message.closes.filter(|_| is_for_user) else {
            return false;
        };
        let who = settled::connected(message.settled_by.as_ref());
        let who = who.unwrap_or("a connected agent".into());
        self.answered.insert(question, who);
        true
    }

    /// Returns whether a page may have to hear of it.
    fn apply(&mut self, event: &Event, plan: &Plan) -> bool {
        match event {
            Event::IdeaMessage { message, .. } => {
                self.kept.hear(message);
                if self.remember_answer(message) {
                    self.show_decisions();
                }
            }
            Event::IdeaNow { now, .. } => self.kept.does(now),
            Event::IdeaText { from, text, .. } => {
                if !self.kept.grows(*from, text) {
                    return false;
                }
            }
            Event::IdeaChanged { idea } => {
                self.kept.works(idea.is_working);
                self.kept.asks_architect(idea.architect_since);
                self.architect_since = idea.architect_since;
                if self.is_open != idea.is_open() {
                    self.is_open = idea.is_open();
                    self.show_draft(plan);
                }
                self.show_questions();
            }
            Event::IdeaQuestionsChanged { questions, .. } => {
                self.questions.clone_from(questions);
                self.show_questions();
            }
            Event::IdeaDecisionsChanged { decisions, .. } => {
                self.decisions.clone_from(decisions);
                self.show_decisions();
            }
            Event::IdeaDraftChanged { draft, .. } => {
                self.draft.clone_from(&draft.edits);
                self.show_draft(plan);
            }
            Event::PlanChanged { .. } => {
                let before = self.now.draft.clone();
                self.show_draft(plan);
                return self.now.draft != before;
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
    /// What the drafts have to fit.
    plan: Plan,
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
    pub fn begin(&self, sender: Sender, path: PathBuf, plan: Plan) {
        *self.state.lock().unwrap() = State {
            daemon: Some((sender, path)),
            plan,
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
        let State {
            daemon,
            plan,
            asked,
            all,
        } = &mut *state;
        let (Some(id), Some((_, path))) = (asked.remove(&request), daemon) else {
            return;
        };
        let talk = match reply {
            Reply::Idea(idea) => Talk::Read(Box::new(Reading::new(path, plan, *idea))),
            Reply::Error { message } => Talk::Failed(ToPage::Failed { message }),
            _ => Talk::Failed(daemon::unexpected()),
        };
        all.insert(id, talk);
        self.changed.notify_all();
    }

    pub fn apply(&self, event: &Event) {
        let id = match event {
            Event::PlanChanged { plan } => {
                let mut state = self.state.lock().unwrap();
                state.plan.clone_from(plan);
                let mut is_new = false;
                for talk in state.all.values_mut() {
                    if let Talk::Read(reading) = talk {
                        is_new |= reading.apply(event, plan);
                    }
                }
                if is_new {
                    self.changed.notify_all();
                }
                return;
            }
            Event::IdeaChanged { idea } => idea.id,
            Event::IdeaMessage { idea, .. }
            | Event::IdeaNow { idea, .. }
            | Event::IdeaText { idea, .. }
            | Event::IdeaQuestionsChanged { idea, .. }
            | Event::IdeaDecisionsChanged { idea, .. }
            | Event::IdeaDraftChanged { idea, .. } => *idea,
            _ => return,
        };
        let mut state = self.state.lock().unwrap();
        let State { plan, all, .. } = &mut *state;
        if let Some(Talk::Read(reading)) = all.get_mut(&id)
            && reading.apply(event, plan)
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

    /// Whether this question waits for the user in this idea.
    pub fn has_question(&self, idea: IdeaId, question: QuestionId) -> bool {
        self.question(idea, question).is_some()
    }

    /// Since when the architect decides about this question, if it does.
    pub fn with_architect(&self, idea: IdeaId, question: QuestionId) -> Option<i64> {
        self.question(idea, question)?.with_architect_since()
    }

    fn question(&self, idea: IdeaId, question: QuestionId) -> Option<Question> {
        let state = self.state.lock().unwrap();
        let Some(Talk::Read(reading)) = state.all.get(&idea) else {
            return None;
        };
        let mut open = reading.open_questions().iter();
        open.find(|one| one.id == question).cloned()
    }

    /// The draft that the pages have with this mark. Nothing if it is another one now.
    pub fn draft(&self, idea: IdeaId, mark: &str) -> Option<Vec<Edit>> {
        let state = self.state.lock().unwrap();
        let Some(Talk::Read(reading)) = state.all.get(&idea) else {
            return None;
        };
        let draft = reading.open_draft();
        (!draft.is_empty() && drafted::mark(draft) == mark).then(|| draft.to_vec())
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_idea_asks_only_as_long_as_the_architect_has_not_all_of_its_questions() {
        let listed = |with_architect: usize| {
            let idea = json!({
                "id": 6, "title": "Discount", "state": "open", "was_planned": false,
                "created_at": 1, "changed_at": 5, "open_questions": 2,
                "questions_with_architect": with_architect, "is_working": false,
            });
            let ideas = Ideas::new(vec![serde_json::from_value(idea).unwrap()]);
            match ideas.list(&Plan::default()) {
                ToPage::Ideas { ideas } => (ideas[0].status, ideas[0].waits, ideas[0].questions),
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(listed(1), (IdeaStatus::Asks, true, 1));
        assert_eq!(listed(2), (IdeaStatus::Open, false, 0));
    }
}
