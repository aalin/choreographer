//! The draft of an idea: the milestones and tasks that it would add to the plan, what changed since
//! the user wrote last, and how it gets into the plan. `view/draft.rs` draws it.

use super::ideas::{Idea, Ideas};
use super::{Action, App, Confirm};
use choreographer_core::draft::{is_same, misfit, name, title};
use choreographer_core::graph::{Edit, TaskId};
use choreographer_core::idea::{IdeaId, IdeaState};
use choreographer_core::protocol::{Command, Plan};
use ratatui::crossterm::event::KeyCode;

/// Puts the draft into the plan, after a question.
pub const ACCEPT: KeyCode = KeyCode::Char('A');

/// What an update has done with a milestone or task of the draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    New,
    Changed,
}

/// The draft of an idea, and the tasks that came from an earlier one.
#[derive(Debug, Default)]
pub struct Drafted {
    /// Only milestones and tasks that are added.
    pub edits: Vec<Edit>,
    /// The draft when the user wrote last. Nothing if that is not known.
    before: Option<Vec<Edit>>,
    /// Why the draft does not fit the plan that is known here.
    pub misfit: Option<String>,
    /// The tasks of the plan that come from this idea.
    pub planned: Vec<TaskId>,
}

impl Drafted {
    pub(super) fn arrived(&mut self, edits: Vec<Edit>) {
        self.edits = edits;
    }

    /// The whole idea was read. What the user has not seen changing has no marks.
    pub(super) fn read(&mut self, edits: Vec<Edit>) {
        self.before.get_or_insert_with(|| edits.clone());
        self.edits = edits;
    }

    /// The user writes, so what comes next is compared with what is there now.
    pub(super) fn compare_from_now(&mut self) {
        // An idea that was not read yet begins with what is read.
        if self.before.is_some() {
            self.before = Some(self.edits.clone());
        }
    }

    /// The next draft is a first one again.
    pub(super) fn begins_again(&mut self) {
        self.before = Some(Vec::new());
    }

    pub fn tasks(&self) -> usize {
        let edits = self.edits.iter();
        edits.filter(|e| matches!(e, Edit::AddTask { .. })).count()
    }

    /// What changed about a part of the draft. A first draft has no changes.
    pub fn change(&self, edit: &Edit) -> Option<Change> {
        let before = self.before.as_deref().filter(|edits| !edits.is_empty())?;
        match before.iter().find(|old| name(old) == name(edit)) {
            None => Some(Change::New),
            Some(old) => (!is_same(old, edit)).then_some(Change::Changed),
        }
    }

    /// The titles of what is not in the draft any more.
    pub fn removed(&self) -> Vec<&str> {
        let before = self.before.iter().flatten();
        let is_gone = |old: &&Edit| !self.edits.iter().any(|edit| name(edit) == name(old));
        before.filter(is_gone).filter_map(title).collect()
    }

    fn fit(&mut self, idea: IdeaId, plan: &Plan) {
        self.misfit = misfit(&self.edits, plan);
        let tasks = plan.graph.tasks.iter();
        let own = tasks.filter(|task| task.idea == Some(idea));
        self.planned = own.map(|task| task.id).collect();
    }
}

impl Idea {
    /// The draft, if the user can still put it into the plan.
    pub fn has_draft(&self) -> bool {
        self.is_open() && !self.drafted.edits.is_empty()
    }

    /// Whether the button for it is there.
    pub fn can_be_planned(&self) -> bool {
        self.has_draft() && self.drafted.misfit.is_none()
    }
}

impl Ideas {
    /// Looks once more which drafts fit the plan, and which tasks came from an idea.
    pub(super) fn fit(&mut self, plan: &Plan) {
        for idea in self.all_mut() {
            idea.drafted.fit(idea.summary.id, plan);
        }
    }
}

impl App {
    /// Asks whether the draft on the screen shall become tasks, or says why it cannot.
    pub(super) fn ask_to_plan(&mut self) {
        let Some(idea) = self.ideas.chosen() else {
            return;
        };
        let problem = match (idea.summary.state, &idea.drafted.misfit) {
            (IdeaState::Planned, _) => "The tasks of this idea are in the plan already".into(),
            (IdeaState::Closed, _) => "This idea is closed. Press r to open it again".into(),
            _ if !idea.has_draft() => "This idea has no draft yet".into(),
            (_, Some(misfit)) => format!(
                "The draft does not fit the plan any more: {misfit}. Ask the agent for a new one"
            ),
            (_, None) => {
                let confirm = Confirm::PlanIdea(idea.summary.id, idea.drafted.edits.clone());
                self.confirming = Some(confirm);
                String::new()
            }
        };
        if !problem.is_empty() {
            self.notice = Some(problem);
        }
        // The user decides about what they can read.
        self.show_draft();
    }

    pub(super) fn plan_idea(&mut self, idea: IdeaId, draft: Vec<Edit>) -> Vec<Action> {
        self.send(|path| Command::PlanIdea { path, idea, draft })
    }

    /// Takes the question back if it is about something that the user has not seen.
    pub(super) fn check_draft(&mut self) {
        let Some(Confirm::PlanIdea(id, asked)) = &self.confirming else {
            return;
        };
        let idea = self.ideas.find(*id);
        let problem = match idea {
            Some(idea) if idea.is_open() && idea.drafted.edits != *asked => {
                "The draft has changed. Read it again before you put it into the plan"
            }
            Some(idea) if idea.can_be_planned() => return,
            Some(idea) if idea.is_open() => "The draft does not fit the plan any more",
            _ => "This idea is not open any more",
        };
        self.confirming = None;
        self.notice = Some(problem.into());
    }
}

#[cfg(test)]
mod tests;
