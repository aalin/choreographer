//! Which tasks start next, and what the daemon does about them. Nothing here draws.

use crate::app::App;
use choreographer_core::assignment::AssignmentState;
use choreographer_core::graph::{Graph, Progress, Readiness, Task, TaskId};
use choreographer_core::scheduler::{self, WorkStates};
use std::collections::BTreeSet;

pub struct Queue {
    /// All coming tasks, in the order in which they will probably start.
    pub order: Vec<TaskId>,
    /// Those that could start now.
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
            .clone()
            .filter_map(|now| {
                let known = app.work_on(now.task).map(|work| work.state);
                // Starting it failed before its work was announced.
                let unknown = (now.progress != Progress::Open).then_some(AssignmentState::Queued);
                Some((now.task, known.or(unknown)?))
            })
            .collect();
        let startable = scheduler::startable(graph, &work);
        // The daemon asks for as many as there are workers.
        let workers = app.project.as_ref().map_or(0, |p| p.max_workers);
        let wanted = states.filter(|now| now.readiness == Readiness::NeedsSpecification);
        let wanted = wanted.map(|now| now.task);
        Self {
            order: scheduler::expected_order(graph, &work),
            wanted: wanted
                .take(workers.saturating_sub(startable.len()))
                .collect(),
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
        if self.startable.contains(&task.id) {
            return None;
        }
        let tasks = self.startable.iter();
        let mut tasks = tasks.filter_map(|id| app.plan.graph.task(*id));
        tasks.find(|other| task.overlaps(other)).map(|t| t.id)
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
