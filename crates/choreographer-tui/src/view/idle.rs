//! Why agents do not work: nothing runs, or some workers are free. All rules about this are here.

use crate::app::{App, Kind, is_running, is_with_planner};
use choreographer_core::assignment::{Assignment, AssignmentState, is_with_architect};
use choreographer_core::graph::{Progress, Readiness, TaskId};
use choreographer_core::idea::IdeaSummary;
use choreographer_core::project::{Project, ProjectState};
use choreographer_core::protocol::TaskState;
use choreographer_core::queue::Queue;

/// More numbers would not help.
const NAMED: usize = 3;

#[derive(Debug, PartialEq, Eq)]
enum Why {
    Paused,
    /// A problem, or commands that the user has not allowed.
    NeedsUserFirst,
    /// Something can start, and the daemon will do it.
    Starts,
    /// Everything that could start waits for the limit of a provider.
    Limit,
    /// Something can start, but all projects together have no worker left.
    OtherProjects,
    /// These tasks need a decision of the user about those.
    Decision(Vec<TaskId>, Vec<TaskId>),
    /// The planner was asked about these tasks and has ended its turn.
    NoInstructions(Vec<TaskId>),
    PlannerPrepares(Vec<TaskId>),
    /// These tasks change the same code as that one.
    SameCode(Vec<TaskId>, TaskId),
    /// These tasks need the results of those.
    After(Vec<TaskId>, Vec<TaskId>),
    /// These tasks need the results of those, which are paused.
    AfterPaused(Vec<TaskId>, Vec<TaskId>),
    /// No other task is left.
    OnHold,
    /// Only paused work is left, and perhaps tasks on hold.
    WorkPaused {
        with_held: bool,
    },
}

/// The reason that the user can do most about. Nothing if no task is left that could start.
fn why(app: &App, project: &Project, queue: &Queue) -> Option<Why> {
    // Merges need no worker.
    let waits = |work: &Assignment| {
        matches!(
            work.state,
            AssignmentState::Queued | AssignmentState::Reviewing
        ) && work.pause.is_none()
            && !is_running(work)
    };
    let has_paused = app.assignments.iter().any(|work| work.pause.is_some());
    let limit = |work: &Assignment| project.limit_of_work(work.id).is_some();
    let can_start = !queue.startable.is_empty() || app.assignments.iter().any(waits);
    let is_open = |now: &&TaskState| now.progress == Progress::Open;
    let mut open = app.plan.states.iter().filter(is_open);
    if !can_start && !has_paused && open.clone().next().is_none() {
        return None;
    }
    if matches!(project.state, ProjectState::Paused | ProjectState::Stopped) {
        return Some(Why::Paused);
    }
    if project.problem.is_some() || !project.untrusted.is_empty() {
        return Some(Why::NeedsUserFirst);
    }
    let is_limited = queue
        .startable
        .iter()
        .all(|task| project.limit_of_task(*task).is_some())
        && app.assignments.iter().filter(|work| waits(work)).all(limit);
    if can_start && is_limited {
        return Some(Why::Limit);
    }
    if can_start {
        return Some(match project.all_busy {
            true => Why::OtherProjects,
            false => Why::Starts,
        });
    }
    if queue.order.is_empty() {
        let is_held = open.any(|now| now.readiness == Readiness::OnHold);
        return match has_paused {
            true => Some(Why::WorkPaused { with_held: is_held }),
            false => is_held.then_some(Why::OnHold),
        };
    }

    // What the coming tasks wait for. What waits for a task that has not started itself says
    // nothing about a free worker.
    let waiting: Vec<_> = queue
        .order
        .iter()
        .filter_map(|id| Some((*id, missing(app, *id)?)))
        .collect();
    let alike = |needs: &Vec<TaskId>| {
        let tasks = waiting.iter().filter(|(_, other)| other == needs);
        tasks.map(|(task, _)| *task).collect::<Vec<_>>()
    };
    let needs_user = |needs: &[TaskId]| needs.iter().all(|id| waits_for_user(app, *id));
    if let Some((_, needs)) = waiting.iter().find(|(_, needs)| needs_user(needs)) {
        return Some(Why::Decision(alike(needs), needs.clone()));
    }
    if !queue.wanted.is_empty() {
        let tasks = queue.wanted.clone();
        return Some(match project.planning {
            true => Why::PlannerPrepares(tasks),
            false => Why::NoInstructions(tasks),
        });
    }
    let held_back = |by: Option<TaskId>| {
        let states = app.plan.states.iter();
        let states = states.filter(move |now| now.held_back_by.is_some());
        states.filter(move |now| by.is_none() || now.held_back_by == by)
    };
    if let Some(by) = held_back(None).find_map(|now| now.held_back_by) {
        let tasks = held_back(Some(by)).map(|now| now.task).collect();
        return Some(Why::SameCode(tasks, by));
    }
    let is_paused = |id: &TaskId| app.work_on(*id).is_some_and(|work| work.pause.is_some());
    if let Some((_, needs)) = waiting
        .iter()
        .find(|(_, needs)| needs.iter().any(is_paused))
    {
        let paused = needs.iter().copied().filter(is_paused).collect();
        return Some(Why::AfterPaused(alike(needs), paused));
    }
    let (_, needs) = waiting.first()?;
    Some(Why::After(alike(needs), needs.clone()))
}

/// What a task still needs, if work on all of it has begun.
fn missing(app: &App, task: TaskId) -> Option<Vec<TaskId>> {
    let progress = |id: TaskId| {
        let mut states = app.plan.states.iter();
        states.find(|now| now.task == id).map(|now| now.progress)
    };
    let needs = app.plan.graph.task(task)?.depends_on.iter().copied();
    let needs: Vec<_> = needs
        .filter(|id| progress(*id) != Some(Progress::Satisfied))
        .collect();
    let has_begun = needs.iter().all(|id| progress(*id) != Some(Progress::Open));
    (!needs.is_empty() && has_begun).then_some(needs)
}

fn waits_for_user(app: &App, task: TaskId) -> bool {
    use AssignmentState::{Failed, InReview, NeedsInput};
    app.work_on(task).is_some_and(|work| match work.state {
        _ if work.pause.is_some() => false,
        NeedsInput => !is_with_planner(work) && !is_with_architect(work),
        state => matches!(state, InReview | Failed),
    })
}

/// Such as "tasks 1, 2 and 3".
fn names(tasks: &[TaskId]) -> String {
    let mut numbers: Vec<_> = tasks.iter().map(|task| task.0.to_string()).collect();
    if numbers.len() > NAMED {
        let more = numbers.len() - (NAMED - 1);
        numbers.truncate(NAMED - 1);
        numbers.push(format!("{more} more"));
    }
    match numbers.split_last() {
        Some((last, [])) => format!("task {last}"),
        Some((last, others)) => format!("tasks {} and {last}", others.join(", ")),
        None => String::new(),
    }
}

/// The verb that fits to so many tasks.
fn verb(tasks: &[TaskId], one: &str, several: &str) -> String {
    let verb = if tasks.len() == 1 { one } else { several };
    format!("{} {verb}", names(tasks))
}

/// Why nothing runs. What helps most comes first.
pub fn nothing_runs(app: &App) -> String {
    let text = why_nothing_runs(app);
    // The list NOW does not have the agents of ideas.
    let mut ideas = app.ideas.summaries();
    let works = |idea: &IdeaSummary| {
        idea.is_working || idea.architect_since.is_some() || idea.questions_with_architect > 0
    };
    match ideas.any(works) {
        true => text.replacen("Nothing runs", "No task runs", 1),
        false => text,
    }
}

fn why_nothing_runs(app: &App) -> String {
    let Some(project) = &app.project else {
        return String::new();
    };
    let tasks = &app.plan.states;
    let mut open = tasks.iter().filter(|s| s.progress != Progress::Satisfied);
    let mut other = app.other_work().filter(|work| !work.state.is_finished());
    let has_work = open.next().is_some() || other.next().is_some();
    let waits_for_merge = |work: &Assignment| work.state == AssignmentState::Approved;
    let why = why(app, project, &Queue::new(app.known()));
    match why {
        // Also without any work.
        _ if matches!(project.state, ProjectState::Paused | ProjectState::Stopped) => {
            // The line below the header says why.
            "Nothing runs."
        }
        _ if project.problem.is_some() || !project.untrusted.is_empty() => {
            "Nothing runs: everything waits for you."
        }
        Some(Why::OtherProjects) => "Nothing runs: other projects use all workers.",
        Some(Why::Limit) => "Nothing runs: a usage limit is reached. Press R to try now.",
        Some(Why::Starts) => "Nothing runs yet. The next work waits for a free worker.",
        _ if app.assignments.iter().any(waits_for_merge) => {
            "Nothing runs yet. Approved work is merged next."
        }
        // No task waits for an idea.
        _ if (app.decisions().iter())
            .any(|one| !matches!(one.kind, Kind::IdeaQuestion | Kind::IdeaDraft)) =>
        {
            "Nothing runs: everything waits for you. Press o."
        }
        Some(Why::NoInstructions(_)) => {
            "Nothing runs: no task has instructions yet. Press m and ask the planner."
        }
        Some(Why::OnHold) => {
            "Nothing runs: all open tasks are on hold. Select one and press H to release it."
        }
        Some(Why::WorkPaused { with_held: false }) => {
            "Nothing runs: all open work is paused. Select one and press H to resume it."
        }
        Some(Why::WorkPaused { with_held: true }) => {
            "Nothing runs: all open work is paused or on hold. Select one and press H."
        }
        Some(Why::AfterPaused(_, needs)) => {
            let paused = verb(&needs, "is", "are");
            return format!(
                "Nothing runs: {paused} paused, and other tasks wait for that. Select one and \
                 press H to resume it."
            );
        }
        _ if has_work => "Nothing runs. Press m and ask the planner how to go on.",
        _ if tasks.is_empty() => {
            "Nothing runs: there is no work yet. Press m and say what you want."
        }
        _ => "Nothing runs: all tasks are done. Press m to plan more.",
    }
    .into()
}

/// How many workers are free, and why, while others work. Nothing if there is no work for them.
pub fn free_workers(app: &App) -> Option<(String, String)> {
    let project = app.project.as_ref()?;
    let free = project.max_workers.checked_sub(project.runs)?;
    if free == 0 {
        return None;
    }
    let reason = match why(app, project, &Queue::new(app.known()))? {
        // It takes a moment, and is not worth a line. The others have a place of their own.
        Why::Starts | Why::Limit | Why::Paused => return None,
        Why::NeedsUserFirst => "new work waits for you, see NEEDS YOU".into(),
        Why::OtherProjects => "other projects use all other workers".into(),
        Why::Decision(tasks, needs) => {
            let waits = verb(&tasks, "waits", "wait");
            format!("{waits} for your decision about {}. Press o", names(&needs))
        }
        Why::NoInstructions(tasks) => {
            let has = verb(&tasks, "has", "have");
            format!("{has} no instructions. Press m and ask the planner")
        }
        Why::PlannerPrepares(tasks) => format!("the planner prepares {}", names(&tasks)),
        Why::SameCode(tasks, by) => {
            let changes = verb(&tasks, "changes", "change");
            format!("{changes} the same code as {}", names(&[by]))
        }
        Why::After(tasks, needs) => {
            format!("{} for {}", verb(&tasks, "waits", "wait"), names(&needs))
        }
        Why::AfterPaused(tasks, needs) => {
            let waits = verb(&tasks, "waits", "wait");
            format!(
                "{waits} for paused {}. Select it and press H",
                names(&needs)
            )
        }
        Why::WorkPaused { with_held: false } => {
            "all other work is paused. Select one and press H".into()
        }
        Why::WorkPaused { with_held: true } => {
            "all other work is paused or on hold. Select one and press H".into()
        }
        Why::OnHold => "all other tasks are on hold. Select one and press H".into(),
    };
    let count = match free {
        1 => "1 worker free:".into(),
        _ => format!("{free} workers free:"),
    };
    Some((count, reason))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Connection;
    use crate::app::tests::{assignment, opened, planned_work};
    use crate::board::tests::{hold, planned, work};
    use crate::view::tests::sized;
    use choreographer_core::assignment::Pause;
    use choreographer_core::graph::Author;

    #[test]
    fn the_most_useful_reason_comes_first() {
        use AssignmentState::{Approved, Done, InReview, Queued};
        let mut app = planned_work(&[InReview, Queued]);
        app.project.as_mut().unwrap().state = ProjectState::Paused;
        assert_eq!(nothing_runs(&app), "Nothing runs.");
        app.project.as_mut().unwrap().state = ProjectState::Active;
        assert!(nothing_runs(&app).contains("free worker"));
        app.project.as_mut().unwrap().all_busy = true;
        assert!(nothing_runs(&app).contains("other projects"));
        app.project.as_mut().unwrap().all_busy = false;
        app.assignments.pop();
        app.plan.states[1].progress = Progress::Open;
        app.plan.states[1].readiness = Readiness::NeedsSpecification;
        app.plan.states[1].assignment = None;
        assert!(nothing_runs(&app).contains("waits for you"));
        app.assignments[0] = assignment(11, Approved);
        assert!(nothing_runs(&app).contains("merged next"));
        app.assignments[0] = assignment(11, Done);
        app.plan.states[0].progress = Progress::Satisfied;
        assert!(nothing_runs(&app).contains("no task has instructions"));
        for state in &mut app.plan.states {
            state.progress = Progress::Satisfied;
            state.readiness = Readiness::Taken;
        }
        assert!(nothing_runs(&app).contains("all tasks are done"));
        let empty = |untrusted: &[&str]| nothing_runs(&opened(ProjectState::Active, untrusted));
        assert!(empty(&[]).contains("no work yet"));
        assert!(empty(&["setup: a"]).contains("waits for you"));
        app.connection = Connection::Reconnecting;
        assert!(sized(&app, 80, 24).contains("NOW Unknown"));
    }

    #[test]
    fn nothing_runs_because_of_tasks_on_hold() {
        // 2 needs 1.
        let mut app = planned(&[&[], &[1]]);
        hold(&mut app, 1, "later");
        assert!(nothing_runs(&app).contains("all open tasks are on hold"));
        // Without one that is on hold, this would be wrong.
        app.plan.states.remove(0);
        app.plan.graph.tasks.remove(0);
        assert!(!nothing_runs(&app).contains("on hold"));
    }

    #[test]
    fn paused_work_is_a_reason_of_its_own() {
        let pause = |app: &mut App| {
            for work in &mut app.assignments {
                work.pause = Some(Box::new(Pause {
                    by: Author::User,
                    reason: None,
                    since: None,
                }));
            }
        };
        let mut app = planned(&[&[]]);
        work(&mut app, 1, AssignmentState::Queued);
        pause(&mut app);
        assert!(nothing_runs(&app).contains("all open work is paused."));
        // A question does not wait for the user either.
        let mut app = planned(&[&[], &[]]);
        work(&mut app, 1, AssignmentState::NeedsInput);
        hold(&mut app, 2, "");
        pause(&mut app);
        assert!(nothing_runs(&app).contains("paused or on hold"));
        let mut app = planned(&[&[], &[1]]);
        work(&mut app, 1, AssignmentState::NeedsInput);
        pause(&mut app);
        assert!(nothing_runs(&app).contains("task 1 is paused"));
        // Another task runs.
        work(&mut app, 1, AssignmentState::Queued);
        pause(&mut app);
        assert_eq!(
            reason(&app),
            "task 2 waits for paused task 1. Select it and press H"
        );
    }

    /// Task 1 is being worked on, and one of two workers is free.
    fn busy(needs: &[&[i64]]) -> App {
        let mut app = planned(needs);
        work(&mut app, 1, AssignmentState::Running);
        let project = app.project.as_mut().unwrap();
        (project.runs, project.max_workers) = (1, 2);
        app
    }

    fn reason(app: &App) -> String {
        free_workers(app).map_or(String::new(), |(_, reason)| reason)
    }

    #[test]
    fn a_free_worker_has_a_reason() {
        let mut app = busy(&[&[], &[1], &[1], &[3]]);
        let expected = (
            "1 worker free:".into(),
            "tasks 2 and 3 wait for task 1".into(),
        );
        assert_eq!(free_workers(&app), Some(expected));
        app.project.as_mut().unwrap().runs = 2;
        assert_eq!(free_workers(&app), None);

        // 2 and 3 change the same code as 1.
        let mut app = busy(&[&[], &[], &[]]);
        for index in [0, 1, 2] {
            app.plan.graph.tasks[index].paths = ["src".to_owned()].into();
            app.plan.states[index].held_back_by = (index > 0).then_some(TaskId(1));
        }
        assert_eq!(reason(&app), "tasks 2 and 3 change the same code as task 1");
        app.plan.states[2].readiness = Readiness::NeedsSpecification;
        app.plan.states[2].held_back_by = None;
        app.plan.graph.tasks[2].specification = None;
        let ask = "task 3 has no instructions. Press m and ask the planner";
        assert_eq!(reason(&app), ask);
        app.project.as_mut().unwrap().planning = true;
        assert_eq!(reason(&app), "the planner prepares task 3");
        app.project.as_mut().unwrap().state = ProjectState::Paused;
        assert_eq!(free_workers(&app), None, "a line of its own says it");
    }

    #[test]
    fn a_reason_that_the_user_can_change_comes_first() {
        use AssignmentState::{Failed, InReview};
        // 3 needs 1 and 2, 4 needs 1, 5 needs 2, and 6 has no instructions.
        let mut app = busy(&[&[], &[], &[1, 2], &[1], &[2], &[]]);
        app.plan.states[5].readiness = Readiness::NeedsSpecification;
        app.plan.graph.tasks[5].specification = None;
        app.project.as_mut().unwrap().planning = true;
        for state in [InReview, Failed] {
            work(&mut app, 2, state);
            let expected = "task 5 waits for your decision about task 2. Press o";
            assert_eq!(reason(&app), expected);
        }
        // Then it goes on without the user.
        work(&mut app, 2, AssignmentState::Reviewing);
        app.assignments.last_mut().unwrap().runs = vec![choreographer_core::usage::RunUsage {
            kind: choreographer_core::usage::RunKind::Review,
            cost: choreographer_core::usage::Cost::Running,
            model: None,
            started_at: None,
            ended_at: None,
        }];
        assert_eq!(reason(&app), "the planner prepares task 6");
        app.project.as_mut().unwrap().untrusted = vec!["setup: a".into()];
        assert!(reason(&app).contains("NEEDS YOU"));
    }

    #[test]
    fn nothing_is_said_if_nothing_could_start_or_it_starts_right_now() {
        assert_eq!(free_workers(&busy(&[&[]])), None);
        let mut app = busy(&[&[], &[]]);
        assert_eq!(free_workers(&app), None);
        app.project.as_mut().unwrap().all_busy = true;
        assert!(reason(&app).contains("other projects"));
        // Only tasks on hold are left.
        let mut app = busy(&[&[], &[], &[2]]);
        hold(&mut app, 2, "");
        assert!(reason(&app).contains("all other tasks are on hold"));
        // The user did that on purpose, so another reason says more.
        let mut app = busy(&[&[], &[], &[1]]);
        hold(&mut app, 2, "");
        assert_eq!(reason(&app), "task 3 waits for task 1");
    }

    #[test]
    fn many_tasks_are_counted() {
        let tasks: Vec<_> = (1..=5).map(TaskId).collect();
        assert_eq!(names(&tasks[..3]), "tasks 1, 2 and 3");
        assert_eq!(names(&tasks), "tasks 1, 2 and 3 more");
    }

    #[test]
    fn the_reason_is_visible_at_every_size() {
        let app = busy(&[&[], &[1]]);
        for (width, height) in [(200, 60), (120, 40), (80, 24), (60, 20)] {
            let shown = sized(&app, width, height);
            let text = "1 worker free: task 2 waits for task 1";
            // Below 24 lines, the panes need the room.
            assert_eq!(shown.contains(text), height >= 24, "{shown}");
            assert!(shown.contains("Task 1 worker"), "{shown}");
        }
    }
}
