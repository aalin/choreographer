//! What waits for the user, what the user has just decided, and what comes next.

use super::{Action, App, Connection, Decision, Kind, View};
use crate::mouse::Target;
use crate::panes::Pane;
use choreographer_core::assignment::AssignmentState;
use ratatui::crossterm::event::KeyCode;

/// What the user has decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decided {
    Accepted,
    Rejected,
    Answered,
    /// The approach of a worker.
    ApproachApproved,
    ApproachCommented,
    Dismissed,
    Approved,
    ChangesRequested,
    Retried,
    Cancelled,
    /// Finished work, with this many tasks of the plan.
    WorkRejected {
        tasks: usize,
    },
}

/// A decision that was sent. It is shown until the user goes on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct After {
    pub decided: Decided,
    /// What it was about.
    pub target: Target,
    /// The daemon has carried it out, so this does not wait for the user any more.
    is_done: bool,
}

impl App {
    /// The decision that the middle pane shows, also about paused work.
    pub fn deciding(&self) -> Option<Decision> {
        self.possible_decisions()
            .into_iter()
            .find(|one| one.is_open)
    }

    /// What `o` opens: the first decision that is not open yet, or else the open one, whose text
    /// box may be closed. Right after a decision, the open one comes first, because the message
    /// covers its buttons.
    pub fn next_decision(&self) -> Option<Decision> {
        let decided = self.after.as_ref().map(|after| after.target);
        let mut decisions = self.decisions();
        decisions.retain(|one| Some(one.target) != decided);
        let is_covered = decided.is_some();
        let next = decisions.iter().position(|one| one.is_open == is_covered);
        (!decisions.is_empty()).then(|| decisions.swap_remove(next.unwrap_or(0)))
    }

    /// Remembers what was decided, if it could be sent.
    pub(super) fn decided(
        &mut self,
        decided: Decided,
        target: Target,
        actions: Vec<Action>,
    ) -> Vec<Action> {
        if !actions.is_empty() {
            if matches!(
                decided,
                Decided::ApproachApproved | Decided::ApproachCommented
            ) {
                // What comes next opens by itself: the output, or the next version.
                self.chosen = None;
            }
            self.after = Some(After {
                decided,
                target,
                is_done: false,
            });
        }
        actions
    }

    /// Something can need the user again, for example after a conflict. Then it is a new decision.
    pub(super) fn check_after(&mut self) {
        let Some(target) = self.after.as_ref().map(|after| after.target) else {
            return;
        };
        let waits = self
            .possible_decisions()
            .iter()
            .any(|one| one.target == target);
        self.after.take_if(|after| after.is_done && waits);
        if let Some(after) = &mut self.after {
            after.is_done |= !waits;
        }
    }

    /// The daemon has refused something. If that was the decision, it still waits.
    pub(super) fn refused(&mut self) {
        self.after.take_if(|after| !after.is_done);
        if let Some(list) = &mut self.ready {
            list.is_promoting = false;
        }
    }

    /// The user goes on with this key. Returns whether the key has done its work with that,
    /// because it would decide about something whose buttons were not visible.
    pub(super) fn goes_on(&mut self, key: KeyCode) -> bool {
        let scrolls = match key {
            KeyCode::PageUp | KeyCode::PageDown => true,
            KeyCode::Up | KeyCode::Down | KeyCode::Char('j' | 'k') => {
                let pane = self.panes.focused();
                pane == Pane::Planner || pane == Pane::Details && self.view() != View::Graph
            }
            // It opens what the message offers.
            KeyCode::Char('o') => true,
            _ => false,
        };
        if scrolls {
            return false;
        }
        let Some(after) = self.after.take() else {
            return false;
        };
        let decides = matches!(key, KeyCode::Char('a' | 'x' | 'r' | 'c' | 'J'));
        decides
            && self
                .deciding()
                .is_some_and(|one| one.target != after.target)
    }

    /// Whether the middle pane has the changes that wait for a review.
    pub fn has_read_changes(&self) -> bool {
        self.work().is_some_and(|work| {
            work.state == AssignmentState::InReview && self.reviews.contains_key(&work.id)
        })
    }

    /// Whether a decision can be sent now.
    pub fn can_decide(&self) -> bool {
        self.connection == Connection::Connected
    }

    /// Whether this decision is about what the middle pane shows.
    pub(super) fn is_shown(&self, kind: Kind, target: Target) -> bool {
        if !self.shows_details() {
            return false;
        }
        let shown = if let Some(proposal) = self.shown_proposal() {
            (kind == Kind::Proposal).then_some(Target::Proposal(proposal.id))
        } else if let Some(question) = self.shown_question() {
            (kind == Kind::PlannerQuestion).then_some(Target::Question(question.id))
        } else {
            self.work().map(|work| Target::Decide(work.id))
        };
        shown == Some(target)
    }
}
