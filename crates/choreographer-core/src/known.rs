//! What clients know of a project. The rules about it only borrow this, wherever a client keeps it.

use crate::assignment::{Assignment, AssignmentId};
use crate::graph::{Graph, TaskId};
use crate::project::Project;
use crate::protocol::Plan;

#[derive(Debug, Clone, Copy)]
pub struct Known<'a> {
    /// Nothing until the daemon has sent it.
    pub project: Option<&'a Project>,
    pub plan: &'a Plan,
    pub assignments: &'a [Assignment],
}

impl<'a> Known<'a> {
    /// The work on a task, if it has started.
    pub fn work_on(&self, task: TaskId) -> Option<&'a Assignment> {
        let state = self.plan.states.iter().find(|state| state.task == task)?;
        let id = state.assignment?;
        self.assignments.iter().find(|a| a.id == id)
    }

    pub fn task_of(&self, id: AssignmentId) -> Option<TaskId> {
        let mut states = self.plan.states.iter();
        let state = states.find(|state| state.assignment == Some(id))?;
        Some(state.task)
    }

    /// Work that belongs to no task of the plan, such as bringing in new commits.
    pub fn other_work(self) -> impl Iterator<Item = &'a Assignment> {
        let assignments = self.assignments.iter();
        // A group of which nothing was done is over, and its tasks are open again.
        let assignments = assignments.filter(|work| work.group.is_empty());
        assignments.filter(move |assignment| self.task_of(assignment.id).is_none())
    }

    /// The other tasks of its group. `graph` can also be one that a proposal shows.
    pub fn fellows(&self, graph: &Graph, task: TaskId) -> Vec<TaskId> {
        let work = self.work_on(task).filter(|work| !work.group.is_empty());
        let tasks: Vec<_> = match work {
            Some(work) => work.group.iter().map(|member| member.task).collect(),
            None => {
                let tasks = graph.together(task).into_iter();
                tasks.map(|task| task.id).collect()
            }
        };
        tasks.into_iter().filter(|id| *id != task).collect()
    }

    /// Whether this work is paused.
    pub fn is_put_aside(&self, id: AssignmentId) -> bool {
        let mut works = self.assignments.iter();
        works.any(|work| work.id == id && work.pause.is_some())
    }
}

/// Removes the earlier work on tasks when the plan changes: a cancelled attempt is history when
/// the task gets new work.
pub fn forget_replaced(assignments: &mut Vec<Assignment>, before: &Plan, now: &Plan) {
    for old in &before.states {
        let mut states = now.states.iter();
        let new = states.find(|state| state.task == old.task);
        let mut states = now.states.iter();
        let is_used = states.any(|state| state.assignment == old.assignment);
        if new.is_some_and(|new| new.assignment != old.assignment) && !is_used {
            assignments.retain(|work| Some(work.id) != old.assignment);
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::assignment::AssignmentState;
    use crate::graph::{Progress, Readiness, Task};
    use crate::permission::Permissions;
    use crate::project::{ProjectId, ProjectState};
    use crate::protocol::TaskState;
    use crate::usage::{ProjectUsage, Usage};

    /// What a client keeps.
    pub struct Kept {
        pub project: Project,
        pub plan: Plan,
        pub assignments: Vec<Assignment>,
    }

    impl Kept {
        pub fn known(&self) -> Known<'_> {
            Known {
                project: Some(&self.project),
                plan: &self.plan,
                assignments: &self.assignments,
            }
        }
    }

    pub fn project(state: ProjectState) -> Project {
        Project {
            id: ProjectId(1),
            path: "/work/demo".into(),
            state,
            clients: 1,
            runs: 0,
            max_workers: 3,
            all_busy: false,
            planning: false,
            planner_model: None,
            planner_session: None,
            architect_since: None,
            usage: ProjectUsage::default(),
            problem: None,
            held_by_limits: Vec::new(),
            mistakes: Vec::new(),
            untrusted: Vec::new(),
            ready_for_main: None,
            lacks_instructions: false,
            permissions: Permissions::default(),
            theme: None,
            has_architect: None,
        }
    }

    pub fn assignment(id: i64, state: AssignmentState) -> Assignment {
        Assignment {
            group: Vec::new(),
            id: AssignmentId(id),
            title: format!("Task {id}"),
            state,
            state_since: None,
            outcome: None,
            summary: None,
            decision: None,
            suggestions: Vec::new(),
            problem: None,
            question: None,
            usage: Usage::default(),
            runs: Vec::new(),
            progress: Box::default(),
            fit: Box::default(),
            approach_first: false,
            approach: None,
            pause: None,
            messages: Vec::new(),
            answered: Vec::new(),
            work_advice: Vec::new(),
            work_decisions: Vec::new(),
        }
    }

    /// Tasks 1, 2 and so on without work. They are ready, except that those with needs wait.
    pub fn planned(needs: &[&[i64]]) -> Kept {
        let task = |(id, needs): (i64, &&[i64])| Task {
            id: TaskId(id),
            milestone: None,
            title: format!("Task {id}"),
            description: String::new(),
            specification: None,
            paths: Default::default(),
            agent_review: false,
            model: None,
            approach_first: None,
            depends_on: needs.iter().copied().map(TaskId).collect(),
            images: Vec::new(),
            idea: None,
            on_hold: None,
        };
        let tasks: Vec<_> = (1..).zip(needs).map(task).collect();
        let states = tasks.iter().map(|task| TaskState {
            task: task.id,
            progress: Progress::Open,
            readiness: match task.depends_on.len() {
                0 => Readiness::Ready,
                _ => Readiness::Blocked,
            },
            held_back_by: None,
            assignment: None,
        });
        Kept {
            project: project(ProjectState::Active),
            plan: Plan {
                revision: 1,
                states: states.collect(),
                graph: Graph {
                    tasks,
                    ..Graph::default()
                },
                proposals: Vec::new(),
                handed_over: Vec::new(),
            },
            assignments: Vec::new(),
        }
    }
}
