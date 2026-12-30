//! The graph of the tasks, arranged as in the TUI. A page reads it on request, and again when its
//! mark changes, so the live connection stays small for all others.

use crate::messages::{Arrangement, TaskBox, Way};
use choreographer_core::graph::{Progress, Task};
use choreographer_core::layout::{BOX_HEIGHT, BOX_WIDTH, Layout};
use choreographer_core::protocol::Plan;
use std::hash::{DefaultHasher, Hash, Hasher};

/// All tasks, and whether they are finished.
fn tasks(plan: &Plan) -> impl Iterator<Item = (&Task, bool)> {
    let tasks = plan.graph.tasks.iter().zip(&plan.states);
    tasks.map(|(task, state)| (task, state.progress == Progress::Satisfied))
}

pub fn arrange(plan: &Plan, finished: bool) -> Arrangement {
    let shown = tasks(plan).filter(|(_, is_finished)| finished || !is_finished);
    let shown: Vec<_> = shown.map(|(task, _)| task).collect();
    let Layout {
        nodes,
        lines,
        width,
        height,
    } = Layout::new(&shown);
    let boxes = nodes.into_iter().map(|node| TaskBox {
        task: node.task,
        column: node.column,
        x: node.x,
        y: node.y,
    });
    let ways = lines.into_iter().map(|line| Way {
        from: line.from,
        to: line.to,
        points: line.points,
        arrives: line.arrives,
    });
    Arrangement {
        width,
        height,
        box_width: BOX_WIDTH,
        box_height: BOX_HEIGHT,
        boxes: boxes.collect(),
        ways: ways.collect(),
    }
}

/// Changes with everything that [`arrange`] depends on, and with nothing else.
pub fn mark(plan: &Plan) -> u32 {
    let mut hasher = DefaultHasher::new();
    for (task, is_finished) in tasks(plan) {
        (task.id, &task.depends_on, is_finished).hash(&mut hasher);
    }
    // Every number of 32 bits is exact in JavaScript.
    hasher.finish() as u32
}

#[cfg(test)]
mod tests;
