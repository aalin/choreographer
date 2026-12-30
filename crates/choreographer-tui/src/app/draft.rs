//! The draft of an idea: the milestones and tasks that it would add to the plan, what changed since
//! the user wrote last, and how it gets into the plan. `view/draft.rs` draws it.

use super::ideas::{Idea, Ideas};
use super::{Action, App, Confirm};
use choreographer_core::graph::{Author, Edit, Graph, MilestoneId, Numbers, Progress, TaskId};
use choreographer_core::idea::{IdeaId, IdeaState, check_draft};
use choreographer_core::image::{Image, ImageId};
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

/// What identifies a milestone or task. Both can have the same key.
fn name(edit: &Edit) -> Option<(bool, &str)> {
    match edit {
        Edit::AddMilestone { key, .. } => Some((true, key)),
        Edit::AddTask { key, .. } => Some((false, key)),
        _ => None,
    }
}

fn title(edit: &Edit) -> Option<&str> {
    match edit {
        Edit::AddMilestone { title, .. } | Edit::AddTask { title, .. } => Some(title),
        _ => None,
    }
}

/// Whether the user would see no difference. The order of the dependencies means nothing.
fn is_same(old: &Edit, new: &Edit) -> bool {
    let sorted = |edit: &Edit| {
        let mut edit = edit.clone();
        if let Edit::AddTask { depends_on, .. } = &mut edit {
            depends_on.sort_by_cached_key(|on| format!("{on:?}"));
        }
        edit
    };
    old == new || sorted(old) == sorted(new)
}

/// Numbers for a graph that nobody keeps.
struct Unused(i64);

impl Numbers for Unused {
    fn task(&mut self) -> TaskId {
        self.0 += 1;
        TaskId(self.0)
    }

    fn milestone(&mut self) -> MilestoneId {
        self.0 += 1;
        MilestoneId(self.0)
    }

    fn image(&mut self, _: ImageId) -> Option<Image> {
        None
    }
}

/// Why the draft does not fit the plan, in words that the user knows from the view.
fn misfit(edits: &[Edit], plan: &Plan) -> Option<String> {
    if edits.is_empty() {
        return None;
    }
    let graph = &plan.graph;
    let progress = |id: TaskId| {
        let state = plan.states.iter().find(|state| state.task == id);
        state.map_or(Progress::Open, |state| state.progress)
    };
    let problem = check_draft(edits, graph).and_then(|()| {
        let mut numbers = Unused(highest(graph));
        let result = graph.apply(edits, Author::Planner, &progress, &mut numbers);
        result.map(|_| ())
    });
    problem.err().map(|problem| readable(problem, edits))
}

fn highest(graph: &Graph) -> i64 {
    let tasks = graph.tasks.iter().map(|task| task.id.0);
    let milestones = graph.milestones.iter().map(|one| one.id.0);
    tasks.chain(milestones).max().unwrap_or(0)
}

/// The agent knows the parts of a draft by their keys, and the user by their numbers in the draft.
fn readable(problem: String, edits: &[Edit]) -> String {
    let mut text = problem.replace("depends on task ", "depends on #");
    let tasks = edits.iter().filter_map(|edit| match edit {
        Edit::AddTask { key, .. } => Some(key),
        _ => None,
    });
    for (number, key) in (1..).zip(tasks) {
        text = text.replace(
            &format!("task {key:?}"),
            &format!("task {number} of the draft"),
        );
    }
    text
}

impl Idea {
    /// The draft, if the user can still put it into the plan.
    pub fn has_draft(&self) -> bool {
        self.is_open() && !self.drafted.edits.is_empty()
    }

    /// Whether the agent has finished a draft, and the user has to decide about it. The draft
    /// itself may not have been read.
    pub fn draft_waits(&self) -> bool {
        let summary = &self.summary;
        self.is_open() && summary.has_draft && summary.open_questions == 0 && !summary.is_working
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
