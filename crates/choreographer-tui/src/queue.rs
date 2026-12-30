//! Which tasks start next, and what the daemon does about them. Nothing here draws.

use crate::app::App;
use choreographer_core::assignment::AssignmentState;
use choreographer_core::graph::{Graph, Progress, Task, TaskId};
use choreographer_core::scheduler::{self, WorkState, WorkStates};
use std::collections::BTreeSet;

pub struct Queue {
    /// All coming tasks, in the order in which they will probably start.
    pub order: Vec<TaskId>,
    /// Those that could start now. A group is there with its first task.
    pub startable: Vec<TaskId>,
    /// The tasks without instructions that the planner is asked about.
    pub wanted: Vec<TaskId>,
    work: WorkStates,
}

impl Queue {
    pub fn new(app: &App) -> Self {
        let graph = &app.plan.graph;
        let states = app.plan.states.iter();
        let work: WorkStates = states
            .filter_map(|now| {
                let known = app.work_on(now.task).map(WorkState::from);
                // Starting it failed before its work was announced.
                let unknown =
                    (now.progress != Progress::Open).then_some(AssignmentState::Queued.into());
                Some((now.task, known.or(unknown)?))
            })
            .collect();
        let startable = scheduler::startable(graph, &work);
        // The daemon asks for as many as there are workers.
        let workers = app.project.as_ref().map_or(0, |p| p.max_workers);
        Self {
            order: scheduler::expected_order(graph, &work),
            wanted: scheduler::wanted(graph, &work, workers),
            startable,
            work,
        }
    }

    /// The same as `order`, if the plan were this one. The same tasks have work.
    pub fn order_in(&self, graph: &Graph) -> Vec<TaskId> {
        scheduler::expected_order(graph, &self.work)
    }

    /// 1 is the next task to start.
    pub fn place(&self, task: TaskId) -> Option<usize> {
        let index = self.order.iter().position(|id| *id == task)?;
        Some(index + 1)
    }

    /// The tasks on hold that a task waits for.
    pub fn held(&self, app: &App, task: &Task) -> BTreeSet<TaskId> {
        scheduler::waits_for_held(&app.plan.graph, task, &self.work)
    }

    /// The task that starts before this one, because both change the same code. Neither of them
    /// is being worked on.
    pub fn comes_after(&self, app: &App, task: &Task) -> Option<TaskId> {
        let graph = &app.plan.graph;
        let mut together = graph.together(task.id).into_iter();
        if together.any(|task| self.startable.contains(&task.id)) {
            return None;
        }
        let tasks = self.startable.iter();
        let mut tasks = tasks.filter_map(|id| graph.task(*id));
        tasks
            .find(|other| scheduler::overlap(graph, task, other))
            .map(|t| t.id)
    }
}

/// A place in words. A plain number would look like the number of a task.
pub fn ordinal(place: usize) -> String {
    let ending = match (place % 10, place % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{place}{ending}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_have_the_right_ending() {
        let places = [1, 2, 3, 4, 11, 12, 13, 21, 102, 111];
        let expected = [
            "1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "102nd", "111th",
        ];
        assert_eq!(places.map(ordinal), expected);
    }
}
