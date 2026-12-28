//! Decides which project gets the next free worker slot, and what it runs.
//!
//! Workers and reviewers need a slot. Planner turns and merges do not, and are not counted.

use crate::assignment::AssignmentId;
use crate::graph::TaskId;
use crate::project::ProjectId;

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
    /// The first task that is ready and has no assignment yet.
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

    #[test]
    fn nothing_starts_without_projects_or_work() {
        let mut idle = candidate(1);
        idle.ready = None;
        assert_eq!(chosen(&[]), None);
        assert_eq!(chosen(&[idle]), None);
    }
}
