//! The tasks that belong to the shown task, such as those that it needs. The user can go to them,
//! and back.

use super::{Action, App, Confirm, Selection, Shown, View};
use crate::panes::Pane;
use crate::view::state::{self, State};
use choreographer_core::graph::{Task, TaskId};
use choreographer_core::image::ImageId;
use choreographer_core::queue::Queue;
use std::cell::Cell;
use std::collections::BTreeSet;

/// How many tasks of a longer list are shown at first.
const SHORT: usize = 5;

/// Why these tasks belong to the shown one. In the order in which they are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum List {
    OnHold,
    Together,
    Needs,
    WaitsFor,
    NeededBy,
}

impl List {
    pub fn title(self) -> &'static str {
        match self {
            Self::OnHold => "Waits for what is on hold",
            Self::Together => "One worker, together with",
            Self::Needs => "Needs",
            Self::WaitsFor => "Waits for",
            Self::NeededBy => "Needed by",
        }
    }
}

/// A line of a list that does something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Task(List, TaskId),
    /// Shows the whole list, or only its short form again.
    Fold(List),
    /// Opens this image. Its button asks whether to remove it.
    Image(ImageId),
}

/// A list of tasks as it is shown now.
pub struct Related {
    pub list: List,
    /// A task has no state if only a proposal knows it.
    pub tasks: Vec<(TaskId, Option<State>)>,
    /// The states of those that are left out, if the list is long.
    pub hidden: Vec<Option<State>>,
    pub can_fold: bool,
}

impl Related {
    pub fn rows(&self) -> impl Iterator<Item = Row> {
        let tasks = self.tasks.iter().map(|(id, _)| Row::Task(self.list, *id));
        tasks.chain(self.can_fold.then_some(Row::Fold(self.list)))
    }
}

/// What the user left by going to a related task.
#[derive(Debug)]
struct Step {
    task: TaskId,
    chosen: Option<View>,
    as_graph: bool,
    /// What was visible, and where.
    shown: Shown,
    scroll: usize,
    row: Option<Row>,
    unfolded: BTreeSet<List>,
}

/// Where the user is in the lists, and how to go back.
#[derive(Debug, Default)]
pub struct Trail {
    steps: Vec<Step>,
    /// Where the last step led. Everywhere else there is no way back.
    end: Option<Selection>,
    /// The row that was selected with the keys.
    row: Option<Row>,
    /// The long lists that are shown completely.
    unfolded: BTreeSet<List>,
    /// The last drawing showed the lists of a task, or would have with more room.
    pub is_drawn: Cell<bool>,
    /// The selected row has to be moved into view with the next drawing.
    pub reveal: Cell<bool>,
}

impl Trail {
    /// Starts with the lists of another task.
    pub(super) fn start(&mut self) {
        self.row = None;
        self.unfolded.clear();
    }

    /// Forgets the way back when the user has selected something else.
    pub(super) fn check(&mut self, selection: Option<Selection>) {
        if self.end != selection {
            self.steps.clear();
        }
    }
}

impl App {
    /// The state in the plan that is valid now, also while a proposal is shown.
    pub fn state_of(&self, queue: &Queue, id: TaskId) -> Option<State> {
        let now = self.plan.states.iter().find(|state| state.task == id)?;
        let task = self.plan.graph.task(id)?;
        Some(state::of_task(self.known(), queue, task, now))
    }

    /// The other tasks that the worker of this one has or gets together with it.
    pub fn fellows(&self, task: TaskId) -> Vec<TaskId> {
        let work = self.work_on(task).filter(|work| !work.group.is_empty());
        let tasks: Vec<_> = match work {
            Some(work) => work.group.iter().map(|member| member.task).collect(),
            None => {
                let tasks = self.shown_graph().together(task).into_iter();
                tasks.map(|task| task.id).collect()
            }
        };
        tasks.into_iter().filter(|id| *id != task).collect()
    }

    /// All lists of a task that are not empty.
    pub fn related(&self, queue: &Queue, task: &Task) -> Vec<Related> {
        let tasks = &self.shown_graph().tasks;
        // The order of the plan.
        let ids = |filter: &dyn Fn(&Task) -> bool| -> Vec<TaskId> {
            let tasks = tasks.iter().filter(|other| filter(other));
            tasks.map(|other| other.id).collect()
        };
        let (held, before) = match self.state_of(queue, task.id) {
            Some(State::BehindHold(held)) => (held, None),
            Some(State::HeldBack(other)) => (Vec::new(), Some(other)),
            _ => (Vec::new(), None),
        };
        let lists = [
            (List::OnHold, held),
            (List::Together, self.fellows(task.id)),
            (
                List::Needs,
                ids(&|other| task.depends_on.contains(&other.id)),
            ),
            (List::WaitsFor, before.into_iter().collect()),
            (
                List::NeededBy,
                ids(&|other| other.depends_on.contains(&task.id)),
            ),
        ];
        let lists = lists.into_iter().filter(|(_, ids)| !ids.is_empty());
        let lists = lists.map(|(list, ids)| {
            let states = ids.into_iter().map(|id| (id, self.state_of(queue, id)));
            self.fold(list, states.collect())
        });
        lists.collect()
    }

    /// Shortens a long list. What is over matters least, so it is left out first.
    fn fold(&self, list: List, tasks: Vec<(TaskId, Option<State>)>) -> Related {
        // A line that stands for a single task would save nothing.
        let can_fold = tasks.len() > SHORT + 1;
        if !can_fold || self.trail.unfolded.contains(&list) {
            return Related {
                list,
                tasks,
                hidden: Vec::new(),
                can_fold,
            };
        }
        let is_over = |state: &Option<State>| state.as_ref().is_some_and(State::is_over);
        let open = tasks.iter().filter(|(_, state)| !is_over(state)).count();
        let (mut open, mut over) = (open.min(SHORT), SHORT.saturating_sub(open));
        let (shown, hidden): (Vec<_>, Vec<_>) = tasks.into_iter().partition(|(_, state)| {
            let left = if is_over(state) { &mut over } else { &mut open };
            let is_shown = *left > 0;
            *left = left.saturating_sub(1);
            is_shown
        });
        Related {
            list,
            tasks: shown,
            hidden: hidden.into_iter().map(|(_, state)| state).collect(),
            can_fold,
        }
    }

    fn related_rows(&self) -> Vec<Row> {
        let shows_task = matches!(self.view(), View::Instructions | View::Graph);
        let is_visible = shows_task && self.shows_details() && self.trail.is_drawn.get();
        let Some(task) = self.selected_task().filter(|_| is_visible) else {
            return Vec::new();
        };
        let lists = self.related(&Queue::new(self.known()), task);
        let images = task.images.iter().map(|image| Row::Image(image.id));
        // The graph has no place for them.
        let images = images.filter(|_| self.view() == View::Instructions);
        let tasks = lists.iter().flat_map(Related::rows);
        tasks.chain(images).collect()
    }

    /// Whether the user can go to a row with the keys now.
    pub fn has_related(&self) -> bool {
        !self.related_rows().is_empty()
    }

    /// The selected row. Only the pane with the focus has one.
    pub fn related_row(&self) -> Option<Row> {
        let row = self.trail.row?;
        let has_focus = self.panes.focused() == Pane::Details;
        (has_focus && self.related_rows().contains(&row)).then_some(row)
    }

    /// Selects the next row, or the one before. The first time it is the first one.
    pub(super) fn next_related(&mut self, step: isize) {
        let rows = self.related_rows();
        let Some(last) = rows.len().checked_sub(1) else {
            return;
        };
        let current = self.related_row();
        let current = rows.iter().position(|row| Some(*row) == current);
        let next = current.map_or(0, |index| index.saturating_add_signed(step).min(last));
        self.panes.focus(Pane::Details);
        self.trail.row = Some(rows[next]);
        self.trail.reveal.set(true);
    }

    /// Leaves the rows. Returns whether one was selected.
    pub(super) fn leave_related(&mut self) -> bool {
        let had_row = self.related_row().is_some();
        self.trail.row = None;
        had_row
    }

    /// Does what the selected row is for.
    pub(super) fn open_related(&mut self) -> Vec<Action> {
        let Some(row) = self.related_row().filter(|row| self.shows_row(*row)) else {
            return Vec::new();
        };
        if let Row::Image(id) = row {
            let mut images = self
                .selected_task()
                .into_iter()
                .flat_map(|task| &task.images);
            let image = images.find(|image| image.id == id).cloned();
            return image.map_or(Vec::new(), |image| self.open_image(&image));
        }
        self.follow_related(row);
        Vec::new()
    }

    /// Asks whether to remove the selected image. Returns whether one is selected.
    pub(super) fn remove_related(&mut self) -> bool {
        let row = self.related_row();
        let Some(row) = row.filter(|row| matches!(row, Row::Image(_))) else {
            return false;
        };
        if self.shows_row(row) {
            self.follow_related(row);
        }
        true
    }

    /// Whether the user sees the row. If not, because of scrolling, the next drawing shows it.
    fn shows_row(&self, row: Row) -> bool {
        let is_visible = self.hits.borrow().shows(crate::mouse::Target::Related(row));
        self.trail.reveal.set(!is_visible);
        is_visible
    }

    pub(super) fn follow_related(&mut self, row: Row) {
        let id = match row {
            Row::Task(_, id) => id,
            Row::Fold(list) => return self.toggle_fold(list),
            Row::Image(image) => {
                let task = self.selected_id();
                self.confirming = task.map(|task| Confirm::RemoveImage(task, image));
                return;
            }
        };
        let Some(task) = self.selected_id().filter(|task| *task != id) else {
            return;
        };
        let step = Step {
            task,
            chosen: self.chosen,
            as_graph: self.as_graph,
            shown: self.showing(),
            scroll: self.details_scroll.get(),
            row: self.trail.row,
            unfolded: std::mem::take(&mut self.trail.unfolded),
        };
        self.trail.steps.push(step);
        self.trail.end = Some(Selection::Task(id));
        // A proposal stays open, because only it may know the task.
        self.select(Selection::Task(id));
        self.panes.focus(Pane::Details);
    }

    fn toggle_fold(&mut self, list: List) {
        let before = self.related_rows();
        if !self.trail.unfolded.remove(&list) {
            self.trail.unfolded.insert(list);
        }
        // Goes on with what is new, or stays at the end of the short list.
        let rows = self.related_rows();
        let new = rows.into_iter().find(|row| !before.contains(row));
        self.trail.row = Some(new.unwrap_or(Row::Fold(list)));
        self.trail.reveal.set(true);
    }

    /// The task that the user came from. Tasks that do not exist any more are left out.
    pub fn way_back(&self) -> Option<TaskId> {
        let is_task = !matches!(self.view(), View::Changes | View::Question | View::Log);
        let graph = self.shown_graph();
        let mut steps = self.trail.steps.iter().rev().map(|step| step.task);
        let last =
            steps.find(|task| Some(*task) != self.selected_id() && graph.task(*task).is_some());
        last.filter(|_| is_task && self.shows_details())
    }

    pub(super) fn go_back(&mut self) {
        let Some(task) = self.way_back() else {
            return;
        };
        while let Some(step) = self.trail.steps.pop() {
            if step.task != task {
                continue;
            }
            let selection = Selection::Task(task);
            self.select(selection);
            self.panes.focus(Pane::Details);
            self.trail.end = Some(selection);
            self.chosen = step.chosen;
            // Without the graph, a proposal would cover the task. A question is put aside.
            self.open_question = None;
            if self.shown_proposal().is_none() {
                self.as_graph = step.as_graph;
            }
            if self.showing() == step.shown {
                self.shown = step.shown;
                self.details_scroll.set(step.scroll);
                self.trail.row = step.row;
                self.trail.unfolded = step.unfolded;
            }
            return;
        }
    }
}
