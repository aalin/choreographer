//! Leaving a proposal or a question to the architect, and taking it back.

use super::choosing::Asked;
use super::{Action, App, Confirm, View};
use choreographer_core::asked::AskedId;
use choreographer_core::assignment::{AssignmentState, Question, Respondent};
use choreographer_core::graph::{HandedOverState, ProposalId};
use choreographer_core::protocol::Command;
use choreographer_texts::tui as texts;
use ratatui::crossterm::event::KeyCode;

/// Leaves what the user sees to the architect, or takes it back.
pub const KEY: KeyCode = KeyCode::Char('J');

const HAND_OVER: &str = texts::buttons::HAND_OVER;
const TAKE_BACK: &str = texts::buttons::TAKE_BACK;

/// What the architect can decide for the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handed {
    Proposal(ProposalId),
    /// Never an approach.
    Question(Asked),
}

impl App {
    /// What the architect does with it, or what came of it. Nothing if the user has not left it to
    /// the architect.
    pub fn handed_over(&self, what: Handed) -> Option<&HandedOverState> {
        match what {
            Handed::Proposal(id) => self.plan.with_architect(id),
            Handed::Question(asked) => self.asked_question(asked)?.handed_over.as_ref(),
        }
    }

    /// The text of the button, which both the place for decisions and the list of answers have.
    pub fn architect_button(&self, what: Handed) -> Option<&'static str> {
        if self.is_with_architect(what) {
            return Some(TAKE_BACK);
        }
        let waits = match what {
            Handed::Proposal(id) => self.plan.proposals.iter().any(|one| one.id == id),
            Handed::Question(asked) => {
                let question = self.asked_question(asked);
                question.is_some_and(|one| one.waits_for == Respondent::User)
            }
        };
        (waits && self.has_architect()).then_some(HAND_OVER)
    }

    /// Whether the architect decides something from the tasks or the conversation with the planner.
    pub fn architect_decides(&self) -> bool {
        self.handed_in_plan() > 0
    }

    fn is_with_architect(&self, what: Handed) -> bool {
        let state = self.handed_over(what);
        state.is_some_and(|state| state.deciding_since().is_some())
    }

    /// How much the architect has to decide outside of ideas.
    fn handed_in_plan(&self) -> usize {
        let proposals = self.plan.proposals.iter();
        let proposals = proposals.filter(|one| self.is_with_architect(Handed::Proposal(one.id)));
        let works = self.assignments.iter();
        let works = works.filter(|work| work.state == AssignmentState::NeedsInput);
        let questions = works.filter_map(|work| work.question.as_ref());
        let questions = questions.chain(&self.chat.questions);
        let is_deciding = |one: &&Question| one.with_architect_since().is_some();
        proposals.count() + questions.filter(is_deciding).count()
    }

    /// Whether the architect has more in the same conversation. It can only be stopped as a whole.
    fn stops_more(&self, what: Handed) -> bool {
        match what {
            Handed::Question(Asked::Idea(idea, _)) => self.ideas.find(idea).is_some_and(|idea| {
                let summary = &idea.summary;
                summary.architect_since.is_some() || summary.questions_with_architect > 1
            }),
            _ => {
                let mut project = self.project.iter();
                project.any(|one| one.architect_since.is_some()) || self.handed_in_plan() > 1
            }
        }
    }

    /// What the key is about: the proposal or the question whose buttons the user sees.
    fn at_hand(&self) -> Option<Handed> {
        if let Some(kept) = self.choosing() {
            return kept.over.is_none().then_some(Handed::Question(kept.asked));
        }
        if self.ideas.is_open() {
            let (idea, question) = self.idea_question()?;
            let is_visible = self.ideas.shows_talk()
                && (!self.ideas.has_switch.get() || self.ideas.shows_settled());
            return is_visible.then_some(Handed::Question(Asked::Idea(idea, question)));
        }
        if !self.shows_details() {
            return None;
        }
        if let Some(proposal) = self.shown_proposal() {
            return Some(Handed::Proposal(proposal.id));
        }
        if let Some(question) = self.shown_question() {
            return Some(Handed::Question(Asked::Planner(question.id)));
        }
        let work = self.work().filter(|_| self.view() != View::Graph)?;
        let question = work.question.as_ref()?.id;
        Some(Handed::Question(Asked::Worker(work.id, question)))
    }

    /// What the key does now, for the help.
    pub fn architect_hint(&self) -> Option<&'static str> {
        let what = self.at_hand()?;
        self.architect_button(what)?;
        Some(match self.is_with_architect(what) {
            true => texts::keys_now::TAKE_BACK,
            false => texts::keys_now::HAND_OVER,
        })
    }

    /// Does what the key does. Nothing if it is about nothing here.
    pub(super) fn hand_over(&mut self) -> Option<Vec<Action>> {
        let what = self.at_hand()?;
        self.architect_button(what)?;
        if self.is_with_architect(what) {
            if self.stops_more(what) {
                self.confirming = Some(Confirm::TakeBack(what));
                return Some(Vec::new());
            }
            return Some(self.take_back(what));
        }
        let actions = match what {
            Handed::Proposal(proposal) => {
                let mut all = self.plan.proposals.iter();
                let revision = all.find(|one| one.id == proposal)?.revision;
                self.send(|_| Command::HandOver { proposal, revision })
            }
            Handed::Question(asked) => {
                let question = match asked {
                    Asked::Worker(_, id) => AskedId::Worker(id),
                    Asked::Planner(id) => AskedId::Planner(id),
                    Asked::Idea(_, id) => AskedId::Idea(id),
                    Asked::Approach(..) => return None,
                };
                self.send(|path| Command::HandOverQuestion { path, question })
            }
        };
        Some(actions)
    }

    /// Stops the architect, if it still decides this.
    pub(super) fn take_back(&mut self, what: Handed) -> Vec<Action> {
        if !self.is_with_architect(what) {
            self.notice = Some(texts::notices::ARCHITECT_ENDED.into());
            return Vec::new();
        }
        let idea = match what {
            Handed::Question(Asked::Idea(idea, _)) => Some(idea),
            _ => None,
        };
        self.send(|path| Command::StopArchitect { path, idea })
    }
}

#[cfg(test)]
mod tests;
