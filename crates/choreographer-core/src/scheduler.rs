//! Decides which project gets the next free worker slot, and what it runs. Tasks of a project that
//! will probably change the same code do not run at the same time.
//!
//! Workers and reviewers need a slot. Planner turns and merges do not, and are not counted.

use crate::assignment::{AssignmentId, AssignmentState};
use crate::graph::{Graph, Progress, Readiness, Task, TaskId};
use crate::project::ProjectId;
use std::collections::HashMap;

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

/// Gives the next slot to the project with the fewest runs, then to the one whose last start is
/// longest ago.
pub fn next(slots: Slots, candidates: &[Candidate]) -> Option<(ProjectId, Work)> {
    if slots.used >= slots.max {
        return None;
    }
    candidates
        .iter()
        .filter(|c| c.may_start && c.runs < c.max_workers)
        .filter_map(|c| Some((c, c.work()?)))
        // `None` sorts first, so a project that never had a start comes before the others.
        .min_by_key(|(c, _)| (c.runs, c.last_start, c.project))
        .map(|(c, work)| (c.project, work))
}

/// The state of the newest assignment of each task that ever had one.
pub type WorkStates = HashMap<TaskId, AssignmentState>;

/// Whether the work goes on without a person. Anything else could take hours, so it does not
/// hold other tasks back, and a conflict is left to the merge.
fn goes_on(state: AssignmentState) -> bool {
    use AssignmentState::{Approved, Queued, Reviewing, Running};
    matches!(state, Queued | Running | Reviewing | Approved)
}

fn is_ready(graph: &Graph, task: &Task, work: &WorkStates) -> bool {
    let progress = |id: TaskId| Progress::of(work.get(&id).copied());
    graph.readiness(task, &progress) == Readiness::Ready
}

/// The task that a ready task waits for, because its work goes on and changes the same code.
pub fn held_back_by(graph: &Graph, task: &Task, work: &WorkStates) -> Option<TaskId> {
    if !is_ready(graph, task, work) {
        return None;
    }
    let active = |other: &&Task| work.get(&other.id).copied().is_some_and(goes_on);
    let mut active = graph.tasks.iter().filter(active);
    active.find(|other| task.overlaps(other)).map(|t| t.id)
}

/// The tasks that could all start now, in the order of the graph. None of them overlaps with work
/// that goes on, or with a task before it in the list.
pub fn startable(graph: &Graph, work: &WorkStates) -> Vec<TaskId> {
    let mut found: Vec<&Task> = Vec::new();
    for task in &graph.tasks {
        if is_ready(graph, task, work)
            && held_back_by(graph, task, work).is_none()
            && !found.iter().any(|earlier| task.overlaps(earlier))
        {
            found.push(task);
        }
    }
    found.into_iter().map(|task| task.id).collect()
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
            depends_on: Default::default(),
        };
        Graph {
            milestones: Vec::new(),
            tasks: paths.iter().enumerate().map(task).collect(),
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
            let work = WorkStates::from([(TaskId(1), state)]);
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
            let work = WorkStates::from([(TaskId(1), state)]);
            assert_eq!(startable_ids(&graph, &work), expected, "{state:?}");
            assert_eq!(held_back_by(&graph, &graph.tasks[1], &work), None);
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
        let work = WorkStates::from([(TaskId(1), AssignmentState::Running)]);
        assert_eq!(startable_ids(&plan, &work), [2]);

        let mut plan = graph(&[&[], &[], &[]]);
        plan.tasks[2].depends_on.insert(TaskId(1));
        move_to_front(&mut plan, 2);
        assert_eq!(startable_ids(&plan, &WorkStates::new()), [1, 2]);
        let work = WorkStates::from([(TaskId(1), AssignmentState::Done)]);
        assert_eq!(startable_ids(&plan, &work), [3, 2]);
    }

    #[test]
    fn an_assignment_is_never_held_back() {
        let graph = graph(&[&["src"], &["src"], &["src"]]);
        let work = WorkStates::from([
            (TaskId(1), AssignmentState::Running),
            (TaskId(2), AssignmentState::Queued),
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
}
