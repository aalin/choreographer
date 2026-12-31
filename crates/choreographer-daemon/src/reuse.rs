//! Lets a worker go on with a related task, so that it keeps what it knows about the code. Decides
//! which session of finished work a new task takes over, and what the worker is told then.

use crate::agent::Agent;
use crate::approach::listed_files;
use choreographer_core::assignment::{AssignmentId, AssignmentState};
use choreographer_core::graph::{Graph, TaskId};
use serde_json::json;

/// How long after its last run a session is worth going on with, in milliseconds. Conflicts that a
/// worker has to resolve later than that start a new one, see `conflicts.rs`. The provider keeps
/// its cache for about an hour. After that, reading the context again costs more than a new worker.
/// The rest of the hour is for preparing the worktree, and for the checks after the last answer.
pub const CACHED_FOR: i64 = 50 * 60 * 1000;

/// A session with more tokens is not taken over. Every step reads the whole context again, so a
/// large one soon costs more than a new worker needs to read the code. It also needs room for
/// another task.
const MAX_CONTEXT: u64 = 150_000;

/// Work whose session could go on with another task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Earlier {
    pub assignment: AssignmentId,
    pub state: AssignmentState,
    pub tasks: Vec<TaskId>,
    pub session: String,
    /// When the last run of the session ended, in milliseconds since the Unix epoch.
    pub ended_at: Option<i64>,
    /// The largest context in that run, if the agent reported it.
    pub context: Option<u64>,
    /// The [`settings`] of that run, if they are known.
    pub settings: Option<String>,
}

/// What has to be the same so that the provider can use its cache.
pub fn settings(agent: &Agent) -> String {
    let effort = agent.effort.map(|effort| effort.as_str());
    json!([agent.provider.as_str(), agent.model, effort]).to_string()
}

/// The work whose session goes on with this task and the others of its group. `earlier` is of the
/// same project, and `settings` are those for the new task.
pub fn choose<'a>(
    graph: &Graph,
    task: TaskId,
    settings: &str,
    now: i64,
    earlier: &'a [Earlier],
) -> Option<&'a Earlier> {
    let fits = |work: &&Earlier| {
        work.state == AssignmentState::Done
            && work.ended_at.is_some_and(|at| now - at < CACHED_FOR)
            && work.context.is_some_and(|size| size <= MAX_CONTEXT)
            && work.settings.as_deref() == Some(settings)
            && is_related(graph, task, &work.tasks)
    };
    let fitting = earlier.iter().filter(fits);
    fitting.max_by_key(|work| (work.ended_at, work.assignment))
}

/// Whether a task or its group needs one of these tasks, or probably changes the same code.
fn is_related(graph: &Graph, task: TaskId, finished: &[TaskId]) -> bool {
    graph.together(task).into_iter().any(|task| {
        finished.iter().any(|id| {
            task.depends_on.contains(id)
                || graph.task(*id).is_some_and(|other| task.overlaps(other))
        })
    })
}

/// Begins the first message about the new task. `changed` are the files that other work has changed
/// since the worker saw them, if that is known.
pub fn introduction(changed: &[String]) -> String {
    let mut text = String::from(
        "Your earlier task is finished and its work is merged. Its instructions do not count any \
         more. You have a new task now, and only the instructions below count.\n\n\
         What you know about the code is still useful, but files can have changed. You work in a \
         fresh worktree with the newest merged state, perhaps in another directory. So read a file \
         again before you change it.",
    );
    if !changed.is_empty() {
        text += "\n\nOther work has changed these files since your last version:\n\n";
        text += &listed_files(changed);
    }
    text + "\n\nThe new task:"
}

#[cfg(test)]
mod tests {
    use super::*;
    use choreographer_core::graph::Group;

    const NOW: i64 = 1_800_000_000_000;

    /// Task 2 needs task 1, 3 and 4 change the same code, and 5 has nothing to do with the others.
    fn graph() -> Graph {
        let task = |id: i64, needs: &[i64], paths: &[&str]| {
            json!({
                "id": id, "title": "Task", "description": "", "depends_on": needs, "paths": paths,
            })
        };
        let tasks = [
            task(1, &[], &[]),
            task(2, &[1], &[]),
            task(3, &[], &["src"]),
            task(4, &[], &["src/new"]),
            task(5, &[], &[]),
        ];
        serde_json::from_value(json!({ "milestones": [], "tasks": tasks })).unwrap()
    }

    fn earlier(id: i64, task: i64) -> Earlier {
        Earlier {
            assignment: AssignmentId(id),
            state: AssignmentState::Done,
            tasks: vec![TaskId(task)],
            session: format!("s{id}"),
            ended_at: Some(NOW - CACHED_FOR + 1),
            context: Some(MAX_CONTEXT),
            settings: Some("same".into()),
        }
    }

    fn chosen(graph: &Graph, task: i64, earlier: &[Earlier]) -> Option<i64> {
        let found = choose(graph, TaskId(task), "same", NOW, earlier);
        found.map(|work| work.assignment.0)
    }

    #[test]
    fn a_related_task_takes_the_session_that_ended_last() {
        let mut graph = graph();
        assert_eq!(chosen(&graph, 2, &[earlier(1, 1)]), Some(1));
        assert_eq!(chosen(&graph, 4, &[earlier(1, 3)]), Some(1));
        let mut later = earlier(1, 1);
        later.ended_at = Some(NOW);
        assert_eq!(chosen(&graph, 2, &[later, earlier(2, 1)]), Some(1));

        // One related task is enough, on both sides.
        let mut both = earlier(1, 5);
        both.tasks.push(TaskId(3));
        assert_eq!(chosen(&graph, 4, &[both]), Some(1));
        graph.groups.push(Group {
            tasks: [TaskId(4), TaskId(5)].into(),
            text: String::new(),
        });
        assert_eq!(chosen(&graph, 5, &[earlier(1, 3)]), Some(1));
    }

    #[test]
    fn each_rule_prevents_it() {
        let graph = graph();
        let refused = |change: fn(&mut Earlier)| {
            let mut work = earlier(1, 1);
            change(&mut work);
            assert_eq!(chosen(&graph, 2, &[work.clone()]), None, "{work:?}");
        };
        refused(|work| work.state = AssignmentState::Cancelled);
        refused(|work| work.state = AssignmentState::InReview);
        refused(|work| work.tasks = vec![TaskId(5)]);
        refused(|work| work.ended_at = Some(NOW - CACHED_FOR));
        refused(|work| work.ended_at = None);
        refused(|work| work.context = Some(MAX_CONTEXT + 1));
        refused(|work| work.context = None);
        refused(|work| work.settings = Some("other".into()));
        refused(|work| work.settings = None);
    }
}
