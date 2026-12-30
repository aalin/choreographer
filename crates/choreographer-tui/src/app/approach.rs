//! Deciding about the approach of a worker, and choosing for a task whether its worker shows one.

use super::choosing::{Asked, answers};
use super::decision::Decided;
use super::{Action, App, Confirm, View};
use crate::choice::Writing;
use crate::form::Purpose;
use crate::mouse::Target;
use crate::panes::Pane;
use choreographer_core::approach::Approach;
use choreographer_core::assignment::{AssignmentId, Question};
use choreographer_core::graph::TaskId;
use choreographer_core::protocol::Command;
use choreographer_core::question::QuestionId;
use ratatui::crossterm::event::KeyCode;

const NEWER: &str = "There is a newer version of this approach";
const DECIDED: &str = "This approach does not wait for a decision any more";
const UNSENT: &str = "You have an unsent comment on this approach. Send it, or empty its box";

/// The questions of an approach, which are answered like all others.
pub fn question(approach: &Approach) -> Question {
    let id = QuestionId(approach.version.into());
    Question::new(id, approach.parts.clone())
}

impl App {
    /// This version, if the user can decide about it now.
    pub fn waiting_approach(&self, work: AssignmentId, version: u32) -> Option<&Approach> {
        let work = self.assignments.iter().find(|one| one.id == work)?;
        let approach = work.waiting_approach();
        approach.filter(|approach| approach.version == version)
    }

    /// Why nothing about this version can be sent any more.
    pub(super) fn approach_over(&self, work: AssignmentId, version: u32) -> Option<&'static str> {
        if self.waiting_approach(work, version).is_some() {
            return None;
        }
        let work = self.assignments.iter().find(|one| one.id == work);
        let newest = work.and_then(|work| work.approach.as_ref());
        let is_newer = newest.is_some_and(|newest| newest.version > version);
        Some(if is_newer { NEWER } else { DECIDED })
    }

    /// Handles the keys that decide about the approach of the shown work.
    pub(super) fn approach_key(&mut self, key: KeyCode) -> bool {
        let work = self.work();
        let waiting = work.and_then(|work| Some((work.id, work.waiting_approach()?)));
        let Some((work, approach)) = waiting else {
            return false;
        };
        let (version, has_questions) = (approach.version, !approach.parts.is_empty());
        match key {
            // The list says it at its last step, because the comment is sent with the answers.
            KeyCode::Char('a') if !has_questions && self.keeps_comment(work, version) => {}
            KeyCode::Char('a') => {
                // The user has to see what this is about.
                self.show_view(View::Approach);
                if has_questions {
                    self.answer(Asked::Approach(work, version));
                } else {
                    self.confirming = Some(Confirm::ApproveApproach(work, version));
                }
            }
            KeyCode::Char('r') => self.open_form(Purpose::Approach {
                assignment: work,
                version,
            }),
            KeyCode::Enter => {
                self.show_view(View::Approach);
                self.panes.focus(Pane::Details);
            }
            _ => return false,
        }
        true
    }

    /// Whether an approval would drop a comment. Says so.
    pub(super) fn keeps_comment(&mut self, assignment: AssignmentId, version: u32) -> bool {
        let purpose = Purpose::Approach {
            assignment,
            version,
        };
        let has_comment = self.draft(&purpose).is_some();
        if has_comment {
            self.notice = Some(UNSENT.into());
        }
        has_comment
    }

    pub(super) fn approve_approach(&mut self, work: AssignmentId, version: u32) -> Vec<Action> {
        if let Some(reason) = self.approach_over(work, version) {
            self.notice = Some(reason.into());
            return Vec::new();
        }
        let sent = self.send(|_| Command::ApproveApproach {
            assignment: work,
            version,
            answers: Vec::new(),
        });
        self.decided(Decided::ApproachApproved, Target::Decide(work), sent)
    }

    /// Why the comment cannot be sent now: something that belongs to it would be lost.
    pub(super) fn comment_problem(&self, work: AssignmentId, version: u32) -> Option<String> {
        let kept = self.kept(Asked::Approach(work, version))?;
        let count = kept.choice.topics().len();
        let place = |topic: usize| match count {
            1 => "the question".into(),
            _ => format!("question {}", topic + 1),
        };
        if let Some((topic, writing)) = self.unfinished(kept).first() {
            let what = match writing {
                Writing::Own => "answer",
                Writing::Comment => "comment",
            };
            let place = place(*topic);
            return Some(format!("First finish your {what} to {place}: esc, then a"));
        }
        // The worker could not tell what such a comment is about.
        let lonely = (0..count).find(|topic| {
            let has_comment = !kept.choice.text(*topic, Writing::Comment).is_empty();
            has_comment && kept.choice.chosen(*topic).is_none()
        })?;
        let place = place(lonely);
        Some(format!(
            "You commented on {place} without an answer. Choose one, or empty that comment: esc, \
             then a"
        ))
    }

    /// Sends the comment with the answers that the user has chosen so far.
    pub(super) fn comment_approach(
        &mut self,
        work: AssignmentId,
        version: u32,
        comment: String,
    ) -> Vec<Action> {
        if comment.is_empty() {
            self.notice = Some("Say what has to be different".into());
            return Vec::new();
        }
        let asked = Asked::Approach(work, version);
        let answers = self.kept(asked).map(|kept| answers(&kept.choice));
        let sent = self.send(|_| Command::CommentApproach {
            assignment: work,
            version,
            comment,
            answers: answers.unwrap_or_default(),
        });
        if !sent.is_empty() {
            self.choice_sent(asked);
        }
        self.decided(Decided::ApproachCommented, Target::Decide(work), sent)
    }

    /// Takes back the question whether to approve a version that is not the newest any more, or
    /// that was decided elsewhere.
    pub(super) fn check_approach(&mut self) {
        let Some(Confirm::ApproveApproach(work, version)) = self.confirming else {
            return;
        };
        if let Some(reason) = self.approach_over(work, version) {
            self.confirming = None;
            self.notice = Some(reason.into());
        }
    }

    /// Whether the worker of this task would show its approach first. One task of a group is
    /// enough for all of them.
    pub fn needs_approach(&self, task: TaskId) -> bool {
        let tasks = self.plan.graph.together(task);
        let tasks = tasks.iter().map(|task| &task.id);
        self.plan.graph.needs_approach(tasks, self.approach_setting)
    }

    /// Switches it for the selected task, as long as no worker has it.
    pub(super) fn toggle_approach(&mut self) -> Vec<Action> {
        let Some((task, _)) = self.holdable() else {
            let text = "Select a task that has not started, to choose whether its worker shows its \
                        approach first";
            self.notice = Some(text.into());
            return Vec::new();
        };
        let is_wanted = !self.needs_approach(task);
        let tasks = if is_wanted {
            vec![task]
        } else {
            // Each of a group that needs one keeps it on for the others.
            let tasks = self.plan.graph.together(task).into_iter();
            let needs = |mark| self.approach_setting.applies_to(mark);
            let tasks = tasks.filter(|task| needs(task.approach_first.as_ref()));
            tasks.map(|task| task.id).collect()
        };
        let mut actions = Vec::new();
        for task in tasks {
            actions.extend(self.send(|path| Command::SetApproachFirst {
                path,
                task,
                is_wanted,
            }));
        }
        actions
    }
}

#[cfg(test)]
pub mod tests;
