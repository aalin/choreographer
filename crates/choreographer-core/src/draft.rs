//! The draft of an idea as the user sees it: which of its parts are the same after an update, and why
//! it does not fit the plan any more.

use crate::graph::{Author, Edit, Graph, MilestoneId, Numbers, Progress, Reference, TaskId};
use crate::idea::check_draft;
use crate::image::{Image, ImageId};
use crate::protocol::Plan;

/// What identifies a milestone or task. Both can have the same key.
pub fn name(edit: &Edit) -> Option<(bool, &str)> {
    match edit {
        Edit::AddMilestone { key, .. } => Some((true, key)),
        Edit::AddTask { key, .. } => Some((false, key)),
        _ => None,
    }
}

pub fn title(edit: &Edit) -> Option<&str> {
    match edit {
        Edit::AddMilestone { title, .. } | Edit::AddTask { title, .. } => Some(title),
        _ => None,
    }
}

/// The part without what the user would not see: the order of the dependencies means nothing.
pub fn as_seen(edit: &Edit) -> Edit {
    let mut edit = edit.clone();
    if let Edit::AddTask { depends_on, .. } = &mut edit {
        depends_on.sort_by_cached_key(|on| format!("{on:?}"));
    }
    edit
}

/// Whether the user would see no difference.
pub fn is_same(old: &Edit, new: &Edit) -> bool {
    old == new || as_seen(old) == as_seen(new)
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

/// Why the draft does not fit the plan, in words that the user knows from what they see.
pub fn misfit(edits: &[Edit], plan: &Plan) -> Option<String> {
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

/// The number of a task in its draft, by its key.
pub fn number_of(edits: &[Edit], name: &str) -> Option<usize> {
    let mut keys = edits.iter().filter_map(|edit| match edit {
        Edit::AddTask { key, .. } => Some(key),
        _ => None,
    });
    keys.position(|key| key == name).map(|index| index + 1)
}

/// The title of a milestone that a task of the draft belongs to.
pub fn milestone_title<'a>(
    edits: &'a [Edit],
    graph: &'a Graph,
    milestone: &Reference,
) -> Option<&'a str> {
    match milestone {
        Reference::Id(id) => {
            let mut all = graph.milestones.iter();
            all.find(|one| one.id.0 == *id).map(|one| &*one.title)
        }
        Reference::Key(name) => edits.iter().find_map(|edit| match edit {
            Edit::AddMilestone { key, title, .. } if key == name => Some(&**title),
            _ => None,
        }),
    }
}
