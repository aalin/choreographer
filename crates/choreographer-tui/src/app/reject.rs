//! Rejecting finished work: it is cancelled, and its tasks are on hold until the user releases them.

use super::decision::Decided;
use super::related::Row;
use super::{Action, App, View};
use crate::form::{Form, Purpose};
use crate::mouse::Target;
use choreographer_core::assignment::{AssignmentId, AssignmentState};
use choreographer_core::protocol::Command;
use choreographer_texts::tui as texts;
use ratatui::crossterm::event::KeyCode;

impl App {
    /// The finished work that the middle pane shows, in any view but the graph.
    fn rejectable(&self) -> Option<AssignmentId> {
        let shows_work = matches!(
            self.view(),
            View::Output
                | View::SoFar
                | View::Progress
                | View::Approach
                | View::Instructions
                | View::Review
        );
        let work = self.work().filter(|_| shows_work)?;
        (work.state == AssignmentState::InReview).then_some(work.id)
    }

    /// Whether the key means something for rejecting finished work.
    pub(super) fn reject_key(&mut self, key: KeyCode) -> bool {
        if self.rejectable().is_none() {
            return false;
        }
        match key {
            // The key removes a selected image instead.
            KeyCode::Char('x') if !matches!(self.related_row(), Some(Row::Image(_))) => {
                self.reject();
            }
            // It was the key for this before. In the review, it writes a comment.
            KeyCode::Char('c') if self.view() != View::Review => {
                self.notice = Some(texts::notices::WORK_FINISHED.into());
            }
            _ => return false,
        }
        true
    }

    /// Asks why the user rejects the shown work. The review stays open beside the text box.
    pub(super) fn reject(&mut self) {
        let Some(assignment) = self.rejectable() else {
            return;
        };
        if !self.was_led_here() {
            self.open_form(Purpose::RejectWork { assignment });
        }
    }

    pub(super) fn send_rejection(
        &mut self,
        assignment: AssignmentId,
        reason: String,
    ) -> Vec<Action> {
        let mut works = self.assignments.iter();
        let group = works.find(|work| work.id == assignment);
        let group = group.map_or(0, |work| work.group.len());
        let tasks = group.max(usize::from(self.task_of(assignment).is_some()));
        let sent = self.send(|_| Command::RejectWork { assignment, reason });
        let decided = Decided::WorkRejected { tasks };
        self.decided(decided, Target::Decide(assignment), sent)
    }

    /// The reason that the user has written for the shown work, but not sent.
    pub fn unsent_rejection(&self) -> Option<&Form> {
        let assignment = self.rejectable()?;
        self.draft(&Purpose::RejectWork { assignment })
    }

    /// The unsent texts that an approval of this work would drop. The reason for a rejection is
    /// none of them, because the user has decided against it then.
    pub fn unsent_before_approval(&self, work: AssignmentId) -> impl Iterator<Item = &Form> {
        let unsent = self.unsent_about(work);
        unsent.filter(|form| !matches!(form.purpose, Purpose::RejectWork { .. }))
    }
}

#[cfg(test)]
mod tests;
