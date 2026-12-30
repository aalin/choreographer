//! Pausing and resuming the work on a single task, and putting tasks on hold that have not started.

use super::{Action, App, View};
use crate::form::Purpose;
use crate::mouse::Target;
use choreographer_core::assignment::{Assignment, AssignmentId};
use choreographer_core::graph::{Progress, Readiness, TaskId};
use choreographer_core::protocol::Command;

impl App {
    /// Whether the user sees what is selected, so that a key can change it.
    fn sees_selection(&self) -> bool {
        let Some(selection) = self.selection else {
            return false;
        };
        let is_covered = self.shown_proposal().is_some() || self.shown_question().is_some();
        if self.shows_details() && is_covered {
            return false;
        }
        let views = [
            View::Output,
            View::SoFar,
            View::Progress,
            View::Approach,
            View::Instructions,
            View::Review,
        ];
        let has_details = self.shows_details() && views.contains(&self.view());
        has_details || self.hits.borrow().shows(Target::Select(selection))
    }

    /// The task that can be put on hold or released now, and whether it is on hold. The user has
    /// to see that it is selected.
    pub fn holdable(&self) -> Option<(TaskId, bool)> {
        let task = self.selected_id().filter(|_| self.sees_selection())?;
        let mut states = self.plan.states.iter();
        let now = states.find(|now| now.task == task && now.progress == Progress::Open)?;
        Some((task, now.readiness == Readiness::OnHold))
    }

    /// The selected work that has begun, under the same condition.
    pub(super) fn begun(&self) -> Option<&Assignment> {
        if self.holdable().is_some() || !self.sees_selection() {
            return None;
        }
        self.work()
    }

    /// The work that can be paused or resumed now, and whether it is paused.
    pub fn pausable(&self) -> Option<(AssignmentId, bool)> {
        let work = self.begun()?;
        let is_paused = work.pause.is_some();
        (is_paused || work.state.may_be_paused().is_ok()).then_some((work.id, is_paused))
    }

    /// Puts the selected task on hold or releases it. If its work has begun, pauses or resumes it.
    pub(super) fn toggle_hold(&mut self) -> Vec<Action> {
        match self.holdable() {
            Some((task, true)) => {
                // Each of a group can be on hold, and keeps the others from starting.
                let tasks = self.plan.graph.together(task).into_iter();
                let tasks = tasks
                    .filter(|task| task.on_hold.is_some())
                    .map(|task| task.id);
                let mut actions = Vec::new();
                for task in tasks.collect::<Vec<_>>() {
                    actions.extend(self.send(|path| Command::ReleaseTask { path, task }));
                }
                return actions;
            }
            Some((task, false)) => {
                self.open_form(Purpose::Hold { task });
                return Vec::new();
            }
            None => {}
        }
        match self.pausable() {
            Some((assignment, true)) => {
                return self.send(|_| Command::ResumeWork { assignment });
            }
            Some((assignment, false)) => self.open_form(Purpose::Pause { assignment }),
            None => {
                let why = self
                    .begun()
                    .and_then(|work| work.state.may_be_paused().err());
                self.notice = Some(match why {
                    Some(why) => format!("This cannot be paused: {why}"),
                    None => "Select a task to put it on hold, or to pause its work".into(),
                });
            }
        }
        Vec::new()
    }

    /// Why a reason for a pause cannot be sent any more.
    pub(super) fn pause_over(&self, id: AssignmentId) -> Option<&'static str> {
        match self.assignments.iter().find(|work| work.id == id) {
            Some(work) if work.pause.is_some() => Some("This work is paused already"),
            Some(work) if work.state.may_be_paused().is_ok() => None,
            _ => Some("This work cannot be paused any more"),
        }
    }

    /// Whether this is about paused work.
    pub fn is_put_aside(&self, target: Target) -> bool {
        let mut works = self.assignments.iter();
        works.any(|work| target == Target::Decide(work.id) && work.pause.is_some())
    }
}

#[cfg(test)]
mod tests;
