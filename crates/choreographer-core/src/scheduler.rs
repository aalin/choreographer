//! Decides which project gets the next free worker slot, and what it runs. Tasks of a project that
//! will probably change the same code do not run at the same time.
//!
//! Workers and reviewers need a slot. Planner turns and merges do not, and are not counted.

use crate::assignment::{Assignment, AssignmentId, AssignmentState};
use crate::graph::{Graph, Group, Progress, Readiness, Task, TaskId};
use crate::project::ProjectId;
use std::collections::{BTreeSet, HashMap};

/// How the slots of all projects are used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slots {
    pub max: usize,
    /// Includes the runs of projects that may not start new ones.
    pub used: usize,
}

/// A project that may want a slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub project: ProjectId,
    /// Whether the project's state and settings allow new runs.
    pub may_start: bool,
    pub runs: usize,
    pub max_workers: usize,
    /// The position of its last start in the order of all starts. A higher number is later.
    pub last_start: Option<u64>,
    /// The first finished work that waits for an agent's review.
    pub review: Option<AssignmentId>,
    pub queued: Option<AssignmentId>,
    /// The first of the tasks that are [`startable`].
    pub ready: Option<TaskId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    /// Reviews or continues an assignment that exists.
    Assignment(AssignmentId),
    /// Starts a task of the graph.
    Task(TaskId),
}

impl Candidate {
    /// Finishes what was started before starting something new.
    fn work(&self) -> Option<Work> {
        let assignment = self.review.or(self.queued).map(Work::Assignment);
        assignment.or(self.ready.map(Work::Task))
    }
}

/// Gives the next slot to work that has begun before any new task, in whichever project. Among
/// equals, the project with the fewest runs comes first, then the one whose last start is longest
/// ago.
pub fn next(slots: Slots, candidates: &[Candidate]) -> Option<(ProjectId, Work)> {
    if slots.used >= slots.max {
        return None;
    }
    candidates
        .iter()
        .filter(|c| c.may_start && c.runs < c.max_workers)
        .filter_map(|c| Some((c, c.work()?)))
        // `None` sorts first, so a project that never had a start comes before the others.
        .min_by_key(|(c, work)| {
            let is_new = matches!(work, Work::Task(_));
            (is_new, c.runs, c.last_start, c.project)
        })
        .map(|(c, work)| (c.project, work))
}

/// What the order of tasks depends on in an assignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkState {
    pub state: AssignmentState,
    pub is_paused: bool,
}

impl From<AssignmentState> for WorkState {
    fn from(state: AssignmentState) -> Self {
        Self {
            state,
            is_paused: false,
        }
    }
}

impl From<&Assignment> for WorkState {
    fn from(work: &Assignment) -> Self {
        Self {
            state: work.state,
            is_paused: work.pause.is_some(),
        }
    }
}

/// The newest assignment of each task that ever had one.
pub type WorkStates = HashMap<TaskId, WorkState>;

fn progress_of(work: &WorkStates, id: TaskId) -> Progress {
    Progress::of(work.get(&id).map(|work| work.state))
}

/// Whether the work goes on without a person. Anything else could take hours, so it does not
/// hold other tasks back, and a conflict is left to the merge. Paused work waits for a person, too.
fn goes_on(work: WorkState) -> bool {
    use AssignmentState::{Approved, Queued, Reviewing, Running};
    !work.is_paused && matches!(work.state, Queued | Running | Reviewing | Approved)
}

fn is_ready(graph: &Graph, task: &Task, work: &WorkStates) -> bool {
    let progress = |id: TaskId| progress_of(work, id);
    graph.readiness(task, &progress) == Readiness::Ready
}

/// The tasks that the planner should specify now: only those that can start, and only for as many
/// workers as there are, so that specifications reflect the work that was done before them.
/// Specified tasks that still have to wait do not count, because they fill no slot. A group fills
/// one, and gets all its specifications at once.
pub fn wanted(graph: &Graph, work: &WorkStates, workers: usize) -> Vec<TaskId> {
    let progress = |id: TaskId| progress_of(work, id);
    let is_waiting =
        |task: &&Task| graph.readiness(task, &progress) == Readiness::NeedsSpecification;
    let mut room = workers.saturating_sub(startable(graph, work).len());
    let mut found: Vec<TaskId> = Vec::new();
    for task in graph.tasks.iter().filter(is_waiting) {
        let tasks = graph.together(task.id).into_iter();
        let tasks: Vec<_> = tasks.filter(|task| task.specification.is_none()).collect();
        if room == 0 || tasks.iter().any(|task| found.contains(&task.id)) {
            continue;
        }
        room -= 1;
        found.extend(tasks.iter().map(|task| task.id));
    }
    found
}

/// Whether two tasks, or the groups that they belong to, will probably change the same code.
pub fn overlap(graph: &Graph, one: &Task, other: &Task) -> bool {
    let others = graph.together(other.id);
    let mut tasks = graph.together(one.id).into_iter();
    tasks.any(|task| others.iter().any(|other| task.overlaps(other)))
}

/// The task that a ready task waits for, because its work goes on and changes the same code. The
/// tasks of a group wait together.
pub fn held_back_by(graph: &Graph, task: &Task, work: &WorkStates) -> Option<TaskId> {
    if !is_ready(graph, task, work) {
        return None;
    }
    let active = |other: &&Task| work.get(&other.id).copied().is_some_and(goes_on);
    let mut active = graph.tasks.iter().filter(active);
    let tasks = graph.together(task.id);
    let overlaps = |other: &&Task| tasks.iter().any(|task| task.overlaps(other));
    active.find(overlaps).map(|t| t.id)
}

/// The tasks that could all start now, in the order of the graph. None of them overlaps with work
/// that goes on, or with a task before it in the list. A group is there with its first task, and
/// all of it starts at once.
pub fn startable(graph: &Graph, work: &WorkStates) -> Vec<TaskId> {
    let mut found: Vec<&Task> = Vec::new();
    for task in &graph.tasks {
        let group = graph.group_of(task.id);
        let is_known = |group: &Group| found.iter().any(|t| group.tasks.contains(&t.id));
        if !group.is_some_and(is_known)
            && is_ready(graph, task, work)
            && held_back_by(graph, task, work).is_none()
            && !found.iter().any(|earlier| overlap(graph, task, earlier))
        {
            found.push(task);
        }
    }
    found.into_iter().map(|task| task.id).collect()
}

/// The tasks on hold that an open task waits for, directly, through other tasks or because one
/// worker gets them together.
pub fn waits_for_held(graph: &Graph, task: &Task, work: &WorkStates) -> BTreeSet<TaskId> {
    let is_open = |id: &TaskId| progress_of(work, *id) == Progress::Open;
    let mut held = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let others = |id: TaskId| {
        let tasks = graph.together(id).into_iter();
        tasks.flat_map(|task| task.depends_on.iter().copied().chain([task.id]))
    };
    let mut next: Vec<TaskId> = others(task.id).collect();
    seen.insert(task.id);
    while let Some(id) = next.pop() {
        // What a worker has or had does not wait for anything any more.
        if !is_open(&id) || !seen.insert(id) {
            continue;
        }
        let Some(needed) = graph.task(id) else {
            continue;
        };
        if needed.on_hold.is_some() {
            held.insert(id);
        }
        next.extend(others(id));
    }
    held
}

/// All open tasks in the order in which they will probably start, without those that are on hold
/// or wait for one that is.
///
/// First come the tasks that can start now. After them it is always the first one in the order of
/// the graph that needs only tasks which are done, being worked on, or in the list already. That
/// is what the scheduler would do if all work took the same time. Nobody knows how long work
/// takes, so this is an estimate. The tasks of a group follow each other.
pub fn expected_order(graph: &Graph, work: &WorkStates) -> Vec<TaskId> {
    let is_open = |id: TaskId| progress_of(work, id) == Progress::Open;
    let whole = |id: TaskId| graph.together(id).into_iter().map(|task| task.id);
    let first = startable(graph, work).into_iter();
    let mut order: Vec<_> = first.flat_map(whole).collect();
    let mut rest: Vec<&Task> = graph
        .tasks
        .iter()
        .filter(|task| is_open(task.id) && task.on_hold.is_none() && !order.contains(&task.id))
        .filter(|task| waits_for_held(graph, task, work).is_empty())
        .collect();
    loop {
        let next = rest.iter().position(|task| {
            let tasks = graph.together(task.id);
            let is_there = |id: &TaskId| {
                !is_open(*id) || order.contains(id) || tasks.iter().any(|task| task.id == *id)
            };
            let mut needed = tasks.iter().flat_map(|task| &task.depends_on);
            needed.all(is_there)
        });
        let Some(index) = next else {
            return order;
        };
        order.extend(whole(rest[index].id));
        rest.retain(|task| !order.contains(&task.id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FREE: Slots = Slots { max: 4, used: 0 };

    /// A project with a ready task that has the same number as the project.
    fn candidate(id: i64) -> Candidate {
        Candidate {
            project: ProjectId(id),
            may_start: true,
            runs: 0,
            max_workers: 3,
            last_start: None,
            review: None,
            queued: None,
            ready: Some(TaskId(id)),
        }
    }

    fn chosen(candidates: &[Candidate]) -> Option<i64> {
        next(FREE, candidates).map(|(project, _)| project.0)
    }

    #[test]
    fn the_global_limit_holds_for_all_projects() {
        let candidates = [candidate(1)];
        assert!(next(Slots { max: 2, used: 1 }, &candidates).is_some());
        assert_eq!(next(Slots { max: 2, used: 2 }, &candidates), None);
        // The limit was lowered while more runs were active.
        assert_eq!(next(Slots { max: 2, used: 3 }, &candidates), None);
    }

    #[test]
    fn a_project_at_its_own_limit_leaves_the_slot_to_others() {
        let mut full = candidate(1);
        (full.runs, full.max_workers) = (1, 1);
        let mut busier = candidate(2);
        busier.runs = 2;
        assert_eq!(chosen(std::slice::from_ref(&full)), None);
        assert_eq!(chosen(&[full, busier]), Some(2));
    }

    #[test]
    fn the_project_with_the_fewest_runs_comes_first() {
        let mut busy = candidate(1);
        busy.runs = 2;
        let mut less_busy = candidate(2);
        (less_busy.runs, less_busy.last_start) = (1, Some(9));
        assert_eq!(chosen(&[busy, less_busy]), Some(2));
    }

    #[test]
    fn work_that_has_begun_comes_before_new_tasks_of_other_projects() {
        let mut begun = candidate(1);
        begun.runs = 2;
        begun.queued = Some(AssignmentId(1));
        let new = candidate(2);
        assert_eq!(chosen(&[new.clone(), begun.clone()]), Some(1));
        begun.max_workers = 2;
        assert_eq!(chosen(&[new, begun]), Some(2));
    }

    #[test]
    fn on_a_tie_the_longest_wait_wins() {
        let started = |id, last_start| Candidate {
            last_start,
            ..candidate(id)
        };
        assert_eq!(chosen(&[started(1, Some(5)), started(2, Some(3))]), Some(2));
        assert_eq!(chosen(&[started(1, Some(0)), started(2, None)]), Some(2));
        assert_eq!(chosen(&[started(2, None), started(1, None)]), Some(1));
    }

    #[test]
    fn a_project_without_work_does_not_block_others() {
        let mut idle = candidate(1);
        idle.ready = None;
        let mut busy = candidate(2);
        busy.runs = 1;
        assert_eq!(chosen(&[idle, busy]), Some(2));
    }

    #[test]
    fn projects_that_may_not_start_are_skipped() {
        let mut paused = candidate(1);
        paused.may_start = false;
        assert_eq!(chosen(std::slice::from_ref(&paused)), None);
        assert_eq!(chosen(&[paused, candidate(2)]), Some(2));
    }

    #[test]
    fn reviews_come_before_queued_work_and_new_tasks() {
        let mut project = candidate(1);
        project.review = Some(AssignmentId(8));
        project.queued = Some(AssignmentId(7));
        let work = |project: &Candidate| next(FREE, std::slice::from_ref(project)).unwrap().1;
        assert_eq!(work(&project), Work::Assignment(AssignmentId(8)));
        project.review = None;
        assert_eq!(work(&project), Work::Assignment(AssignmentId(7)));
        project.queued = None;
        assert_eq!(work(&project), Work::Task(TaskId(1)));
    }

    /// Tasks 1, 2 and so on, which have a specification and these paths.
    fn graph(paths: &[&[&str]]) -> Graph {
        let task = |(index, paths): (usize, &&[&str])| Task {
            id: TaskId(index as i64 + 1),
            milestone: None,
            title: "Task".into(),
            description: String::new(),
            specification: Some("Do it".into()),
            paths: paths.iter().map(|&path| path.into()).collect(),
            agent_review: false,
            model: None,
            approach_first: None,
            depends_on: Default::default(),
            on_hold: None,
            images: Vec::new(),
            idea: None,
        };
        Graph {
            milestones: Vec::new(),
            tasks: paths.iter().enumerate().map(task).collect(),
            groups: Vec::new(),
        }
    }

    fn startable_ids(graph: &Graph, work: &WorkStates) -> Vec<i64> {
        startable(graph, work).iter().map(|id| id.0).collect()
    }

    #[test]
    fn an_overlap_with_active_work_skips_to_the_next_task() {
        let graph = graph(&[&["src"], &["src/app.rs"], &["docs"], &[]]);
        for state in [
            AssignmentState::Queued,
            AssignmentState::Running,
            AssignmentState::Reviewing,
            AssignmentState::Approved,
        ] {
            let work = WorkStates::from([(TaskId(1), state.into())]);
            assert_eq!(startable_ids(&graph, &work), [3, 4], "{state:?}");
            let waits_for = |index: usize| held_back_by(&graph, &graph.tasks[index], &work);
            assert_eq!(waits_for(1), Some(TaskId(1)));
            assert_eq!([waits_for(0), waits_for(2), waits_for(3)], [None; 3]);
        }
    }

    #[test]
    fn work_that_waits_for_a_person_or_has_ended_holds_nothing_back() {
        let graph = graph(&[&["src"], &["src"]]);
        for (state, expected) in [
            (AssignmentState::NeedsInput, &[2][..]),
            (AssignmentState::InReview, &[2]),
            (AssignmentState::Failed, &[2]),
            (AssignmentState::Done, &[2]),
            // The first task is open again, and comes before the second.
            (AssignmentState::Cancelled, &[1]),
        ] {
            let work = WorkStates::from([(TaskId(1), state.into())]);
            assert_eq!(startable_ids(&graph, &work), expected, "{state:?}");
            assert_eq!(held_back_by(&graph, &graph.tasks[1], &work), None);
        }
    }

    #[test]
    fn paused_work_holds_nothing_back() {
        let graph = graph(&[&["src"], &["src"]]);
        for state in [
            AssignmentState::Queued,
            AssignmentState::Running,
            AssignmentState::Reviewing,
        ] {
            let paused = WorkState {
                state,
                is_paused: true,
            };
            let work = WorkStates::from([(TaskId(1), paused)]);
            assert_eq!(startable_ids(&graph, &work), [2], "{state:?}");
            assert_eq!(expected(&graph, &work), [2], "{state:?}");
        }
    }

    #[test]
    fn of_several_ready_tasks_that_overlap_only_the_first_can_start() {
        let graph = graph(&[&["src"], &["src/a", "docs"], &["docs"]]);
        // The second one does not start, so it does not hold the third one back.
        assert_eq!(startable_ids(&graph, &WorkStates::new()), [1, 3]);
    }

    #[test]
    fn only_tasks_that_are_ready_can_start() {
        let mut graph = graph(&[&["src"], &["src"], &["docs"]]);
        graph.tasks[0].specification = None;
        graph.tasks[2].depends_on.insert(TaskId(1));
        assert_eq!(startable_ids(&graph, &WorkStates::new()), [2]);
    }

    #[test]
    fn a_task_that_was_moved_up_starts_first_unless_something_holds_it_back() {
        let move_to_front = |graph: &mut Graph, index: usize| {
            let task = graph.tasks.remove(index);
            graph.tasks.insert(0, task);
        };
        let mut plan = graph(&[&["src"], &["docs"], &["src/app"]]);
        move_to_front(&mut plan, 2);
        // It now comes before the first task, which changes the same code.
        assert_eq!(startable_ids(&plan, &WorkStates::new()), [3, 2]);
        let work = WorkStates::from([(TaskId(1), AssignmentState::Running.into())]);
        assert_eq!(startable_ids(&plan, &work), [2]);

        let mut plan = graph(&[&[], &[], &[]]);
        plan.tasks[2].depends_on.insert(TaskId(1));
        move_to_front(&mut plan, 2);
        assert_eq!(startable_ids(&plan, &WorkStates::new()), [1, 2]);
        let work = WorkStates::from([(TaskId(1), AssignmentState::Done.into())]);
        assert_eq!(startable_ids(&plan, &work), [3, 2]);
    }

    fn expected(graph: &Graph, work: &WorkStates) -> Vec<i64> {
        let order = expected_order(graph, work).into_iter();
        order.map(|id| id.0).collect()
    }

    /// Lets a task depend on others.
    fn needs(graph: &mut Graph, task: usize, others: &[i64]) {
        graph.tasks[task - 1].depends_on = others.iter().copied().map(TaskId).collect();
    }

    #[test]
    fn a_task_on_hold_does_not_start_and_holds_nothing_back() {
        let mut graph = graph(&[&["src"], &["src"]]);
        graph.tasks[0].on_hold = Some("later".into());
        assert_eq!(startable_ids(&graph, &WorkStates::new()), [2]);
        graph.tasks[0].on_hold = None;
        assert_eq!(startable_ids(&graph, &WorkStates::new()), [1]);
    }

    #[test]
    fn coming_tasks_are_listed_in_the_order_in_which_they_can_start() {
        // 2 has no specification, 3 changes the same code as 1, and 4 comes after 5.
        let mut graph = graph(&[&["src"], &[], &["src"], &[], &["docs"], &[]]);
        graph.tasks[1].specification = None;
        needs(&mut graph, 4, &[5]);
        assert_eq!(expected(&graph, &WorkStates::new()), [1, 5, 6, 2, 3, 4]);

        // What is being worked on or done is not coming any more.
        let work = WorkStates::from([
            (TaskId(1), AssignmentState::Running.into()),
            (TaskId(5), AssignmentState::InReview.into()),
            (TaskId(6), AssignmentState::Done.into()),
        ]);
        assert_eq!(expected(&graph, &work), [2, 3, 4]);
        // A cancelled task is open again.
        let work = WorkStates::from([(TaskId(1), AssignmentState::Cancelled.into())]);
        assert_eq!(expected(&graph, &work), [1, 5, 6, 2, 3, 4]);
    }

    #[test]
    fn a_task_comes_after_everything_that_it_needs() {
        // 1 needs 2 and 3, and 2 needs 4.
        let mut graph = graph(&[&[], &[], &[], &[]]);
        needs(&mut graph, 1, &[2, 3]);
        needs(&mut graph, 2, &[4]);
        assert_eq!(expected(&graph, &WorkStates::new()), [3, 4, 2, 1]);
        let work = WorkStates::from([(TaskId(4), AssignmentState::Running.into())]);
        assert_eq!(expected(&graph, &work), [3, 2, 1]);
    }

    #[test]
    fn tasks_on_hold_and_those_behind_them_are_not_coming() {
        // 2 needs 1, 3 needs 2, and 4 needs nothing. 5 needs 4 and 6.
        let mut graph = graph(&[&[], &[], &[], &[], &[], &[]]);
        needs(&mut graph, 2, &[1]);
        needs(&mut graph, 3, &[2]);
        needs(&mut graph, 5, &[4, 6]);
        graph.tasks[0].on_hold = Some(String::new());
        graph.tasks[5].on_hold = Some("later".into());
        let work = WorkStates::new();
        assert_eq!(expected(&graph, &work), [4]);
        let held = |task: usize| -> Vec<i64> {
            let held = waits_for_held(&graph, &graph.tasks[task - 1], &work);
            held.into_iter().map(|id| id.0).collect()
        };
        assert_eq!([held(2), held(3), held(5)], [vec![1], vec![1], vec![6]]);
        assert!(held(1).is_empty() && held(4).is_empty());
        graph.tasks[0].on_hold = None;
        assert_eq!(expected(&graph, &work), [1, 4, 2, 3]);
    }

    #[test]
    fn an_assignment_is_never_held_back() {
        let graph = graph(&[&["src"], &["src"], &["src"]]);
        let work = WorkStates::from([
            (TaskId(1), AssignmentState::Running.into()),
            (TaskId(2), AssignmentState::Queued.into()),
        ]);
        let mut project = candidate(1);
        project.runs = 1;
        project.queued = Some(AssignmentId(2));
        project.ready = startable(&graph, &work).first().copied();
        assert_eq!(project.ready, None);
        let continued = Work::Assignment(AssignmentId(2));
        assert_eq!(next(FREE, &[project]), Some((ProjectId(1), continued)));
    }

    #[test]
    fn nothing_starts_without_projects_or_work() {
        let mut idle = candidate(1);
        idle.ready = None;
        assert_eq!(chosen(&[]), None);
        assert_eq!(chosen(&[idle]), None);
    }

    fn group(graph: &mut Graph, tasks: &[i64]) {
        graph.groups.push(Group {
            tasks: tasks.iter().copied().map(TaskId).collect(),
            text: String::new(),
        });
    }

    #[test]
    fn a_group_starts_when_all_of_it_can() {
        // 1 and 2 are the group. What can start, and what is coming, in order.
        type Case = (
            &'static str,
            fn(&mut Graph, &mut WorkStates),
            &'static [i64],
            &'static [i64],
        );
        let cases: [Case; 7] = [
            ("nothing in the way", |_, _| {}, &[1, 3], &[1, 2, 3]),
            (
                "2 comes first, because 1 needs it",
                |graph, _| needs(graph, 1, &[2]),
                &[1, 3],
                &[2, 1, 3],
            ),
            (
                "2 needs 3",
                |graph, _| needs(graph, 2, &[3]),
                &[3],
                &[3, 1, 2],
            ),
            (
                "3 is done",
                |graph, work| {
                    needs(graph, 2, &[3]);
                    work.insert(TaskId(3), AssignmentState::Done.into());
                },
                &[1],
                &[1, 2],
            ),
            (
                "2 is on hold",
                |graph, _| graph.tasks[1].on_hold = Some(String::new()),
                &[3],
                &[3],
            ),
            (
                "2 has no specification",
                |graph, _| graph.tasks[1].specification = None,
                &[3],
                &[3, 1, 2],
            ),
            (
                "3 is being worked on and overlaps with 2",
                |graph, work| {
                    graph.tasks[2].paths = graph.tasks[1].paths.clone();
                    work.insert(TaskId(3), AssignmentState::Running.into());
                },
                &[],
                &[1, 2],
            ),
        ];
        for (name, change, can_start, coming) in cases {
            let mut graph = graph(&[&["a"], &["b"], &["c"]]);
            group(&mut graph, &[1, 2]);
            let mut work = WorkStates::new();
            change(&mut graph, &mut work);
            assert_eq!(startable_ids(&graph, &work), can_start, "{name}");
            assert_eq!(expected(&graph, &work), coming, "{name}");
        }
    }

    #[test]
    fn a_group_fills_one_slot_and_gets_all_specifications_at_once() {
        let mut graph = graph(&[&[], &[], &[], &[]]);
        group(&mut graph, &[1, 2, 3]);
        for index in [0, 2, 3] {
            graph.tasks[index].specification = None;
        }
        let wanted = |workers| wanted(&graph, &WorkStates::new(), workers);
        assert_eq!(wanted(1), [TaskId(1), TaskId(3)]);
        assert_eq!(wanted(2), [TaskId(1), TaskId(3), TaskId(4)]);
    }
}
