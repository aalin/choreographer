//! What the states of tasks and of other work are called. Everything that shows a state uses this.

use crate::app::{self, App, Selection, is_with_planner};
use crate::queue::Queue;
use crate::signs;
use crate::theme::{self, Color};
use choreographer_core::assignment::{Assignment, AssignmentState, Fit, Misfit, Pause};
use choreographer_core::graph::{Author, Progress, Readiness, Task, TaskId, on_hold};
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::TaskState;
use choreographer_core::usage::{Cost, RunKind};
use ratatui::style::Stylize;
use ratatui::text::Span;
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// Somebody put it on hold for this reason.
    OnHold(String),
    /// Somebody paused the work on it.
    WorkPaused(Box<Pause>),
    /// The same, but its process has not ended yet.
    WorkPausing,
    /// It waits for these tasks, which are on hold.
    BehindHold(Vec<TaskId>),
    /// These tasks have to be done first.
    Blocked(Vec<TaskId>),
    NeedsInstructions,
    /// The planner writes its instructions in this turn.
    PlannerPrepares,
    /// This task changes the same code.
    HeldBack(TaskId),
    WaitsForWorker,
    /// The whole project is paused.
    Paused,
    /// The project has a problem, or commands that the user has not allowed.
    CannotStart,
    Working,
    /// It only reads until the user has approved its approach.
    PreparesApproach,
    /// Its finished work has conflicts with other merged work.
    ResolvesConflicts,
    /// A check fails on its finished work together with other merged work.
    FixesChecksAfterMerge,
    /// A check fails on its finished work itself.
    FixesCheck,
    WaitsForReviewer,
    AgentReviews,
    AsksPlanner,
    NeedsAnswer,
    NeedsApproval,
    NeedsReview,
    WaitsForMerge,
    Merging,
    Done,
    Failed,
    Cancelled,
}

impl State {
    /// Tells apart what needs the user, what goes on by itself, and what is over.
    pub fn symbol(&self) -> &'static str {
        match self {
            Self::NeedsAnswer => "?",
            Self::NeedsApproval | Self::NeedsReview => "\u{25c6}",
            Self::Failed => "\u{2717}",
            Self::Working
            | Self::PreparesApproach
            | Self::ResolvesConflicts
            | Self::FixesChecksAfterMerge
            | Self::FixesCheck
            | Self::AgentReviews
            | Self::AsksPlanner
            | Self::Merging => "\u{25cf}",
            Self::OnHold(_) | Self::WorkPaused(_) | Self::WorkPausing => "\u{25a0}",
            Self::Blocked(_)
            | Self::BehindHold(_)
            | Self::NeedsInstructions
            | Self::PlannerPrepares
            | Self::HeldBack(_)
            | Self::WaitsForWorker
            | Self::Paused
            | Self::CannotStart
            | Self::WaitsForReviewer
            | Self::WaitsForMerge => "\u{25cb}",
            Self::Done => "\u{2713}",
            Self::Cancelled => "\u{2013}",
        }
    }

    pub fn words(&self) -> String {
        match self {
            Self::OnHold(reason) => return on_hold(reason),
            Self::WorkPaused(pause) => return paused(pause),
            Self::WorkPausing => "pausing",
            Self::BehindHold(tasks) => {
                let are = if tasks.len() == 1 { "is" } else { "are" };
                return format!("waits for {}, which {are} on hold", numbers(tasks));
            }
            Self::Blocked(tasks) => return format!("after {}", numbers(tasks)),
            Self::HeldBack(task) => return format!("same code as {}", task.0),
            Self::NeedsInstructions => "needs instructions",
            Self::PlannerPrepares => "the planner prepares it",
            Self::WaitsForWorker => "waits for a free worker",
            Self::Paused => "project is paused",
            Self::CannotStart => "cannot start, see NEEDS YOU",
            Self::Working => "working",
            Self::PreparesApproach => "prepares its approach, changes nothing yet",
            Self::ResolvesConflicts => "resolving conflicts",
            Self::FixesChecksAfterMerge => "fixing checks after merge",
            Self::FixesCheck => "fixing a failed check",
            Self::WaitsForReviewer => "waits for a free reviewer",
            Self::AgentReviews => "an agent reviews it",
            Self::AsksPlanner => "asks the planner",
            Self::NeedsAnswer => "needs your answer",
            Self::NeedsApproval => "shows you its approach",
            Self::NeedsReview => "needs your review",
            Self::WaitsForMerge => "waits its turn to merge",
            Self::Merging => "being merged",
            Self::Done => "done",
            Self::Failed => "failed: retry or cancel",
            Self::Cancelled => "cancelled",
        }
        .into()
    }

    pub fn color(&self) -> Color {
        match self.symbol() {
            "\u{25cf}" => theme::WORKING,
            "\u{2713}" => theme::DONE,
            "\u{2717}" => theme::FAILED,
            "?" | "\u{25c6}" => theme::NEEDS_YOU,
            "\u{25cb}" => theme::WAITING,
            "\u{25a0}" => theme::ON_HOLD,
            _ => theme::SECONDARY,
        }
    }

    /// The symbol with the words.
    pub fn text(&self) -> String {
        format!("{} {}", self.symbol(), self.words())
    }

    /// Whether a worker changes finished work because it does not fit or a check fails.
    pub fn is_adapting(&self) -> bool {
        matches!(
            self,
            Self::ResolvesConflicts | Self::FixesChecksAfterMerge | Self::FixesCheck
        )
    }

    pub fn is_over(&self) -> bool {
        matches!(self, Self::Done | Self::Cancelled)
    }
}

/// Who paused work, and why.
fn paused(pause: &Pause) -> String {
    let who = match pause.by {
        Author::User => "you",
        Author::Planner => "the planner",
        Author::Mcp => "a connected agent",
    };
    match &pause.reason {
        Some(reason) => format!("paused by {who}: {reason}"),
        None => format!("paused by {who}"),
    }
}

fn numbers(tasks: &[TaskId]) -> String {
    let numbers: Vec<_> = tasks.iter().map(|task| task.0.to_string()).collect();
    numbers.join(", ")
}

/// The tasks of a group have the same state, also before they start.
pub fn of_task(app: &App, queue: &Queue, task: &Task, state: &TaskState) -> State {
    match (state.progress, state.readiness) {
        (Progress::Satisfied, _) => State::Done,
        // The daemon announces work before the plan that mentions it. Only if starting it fails
        // right after a worker was chosen have we not heard of it, and then it is in the queue.
        (Progress::Assigned, _) => app
            .work_on(state.task)
            .map_or_else(|| waiting(app), |work| of_work(app, work)),
        // This work was announced at the latest when it started, so it is always known. If it were
        // not, then this much would be true.
        (Progress::Finished, _) => app
            .work_on(state.task)
            .map_or(State::WaitsForMerge, |work| of_work(app, work)),
        (Progress::Open, Readiness::OnHold) => {
            let tasks = app.plan.graph.together(task.id).into_iter();
            let mut reasons = tasks.filter_map(|task| task.on_hold.clone());
            State::OnHold(reasons.next().unwrap_or_default())
        }
        (Progress::Open, Readiness::Blocked) => {
            let held = queue.held(app, task);
            if !held.is_empty() {
                return State::BehindHold(held.into_iter().collect());
            }
            let is_done = |id: &TaskId| {
                let mut states = app.plan.states.iter();
                states.any(|state| state.task == *id && state.progress == Progress::Satisfied)
            };
            let tasks = app.plan.graph.together(task.id);
            let is_inside = |id: &TaskId| tasks.iter().any(|task| task.id == *id);
            let needs = tasks.iter().flat_map(|task| &task.depends_on);
            let needs = needs.filter(|id| !is_done(id) && !is_inside(id));
            let needs: BTreeSet<_> = needs.copied().collect();
            State::Blocked(needs.into_iter().collect())
        }
        (Progress::Open, Readiness::NeedsSpecification) => {
            let is_planning = app.project.as_ref().is_some_and(|p| p.planning);
            let mut together = app.plan.graph.together(task.id).into_iter();
            if is_planning && together.any(|task| queue.wanted.contains(&task.id)) {
                State::PlannerPrepares
            } else {
                State::NeedsInstructions
            }
        }
        (Progress::Open, Readiness::Ready | Readiness::Taken) => state
            .held_back_by
            .or_else(|| queue.comes_after(app, task))
            .map_or_else(|| waiting(app), State::HeldBack),
    }
}

pub fn of_work(app: &App, work: &Assignment) -> State {
    if let Some(pause) = &work.pause {
        return match app::is_running(work) {
            true => State::WorkPausing,
            false => State::WorkPaused(pause.clone()),
        };
    }
    match work.state {
        AssignmentState::Queued => waiting(app),
        AssignmentState::Running if work.is_before_approval() => State::PreparesApproach,
        AssignmentState::Running => match &*work.fit {
            Fit::Misfit(Misfit::Conflicts(_)) => State::ResolvesConflicts,
            Fit::Misfit(misfit) if misfit.is_alone() => State::FixesCheck,
            Fit::Misfit(_) => State::FixesChecksAfterMerge,
            Fit::Fits | Fit::Unknown | Fit::Unchecked(_) => State::Working,
        },
        AssignmentState::NeedsInput if is_with_planner(work) => State::AsksPlanner,
        AssignmentState::NeedsInput if work.waiting_approach().is_some() => State::NeedsApproval,
        AssignmentState::NeedsInput => State::NeedsAnswer,
        AssignmentState::Reviewing if is_running(work, RunKind::Review) => State::AgentReviews,
        AssignmentState::Reviewing => State::WaitsForReviewer,
        AssignmentState::InReview => State::NeedsReview,
        AssignmentState::Approved if is_running(work, RunKind::Merge) => State::Merging,
        AssignmentState::Approved => State::WaitsForMerge,
        AssignmentState::Done => State::Done,
        AssignmentState::Failed => State::Failed,
        AssignmentState::Cancelled => State::Cancelled,
    }
}

/// The symbol of a state in its color. It moves while an agent works.
pub fn sign(app: &App, selection: Selection, state: &State) -> Span<'static> {
    let symbol = state.symbol().fg(state.color());
    match app.work_of(selection) {
        Some(work) if signs::works(app, work) => signs::moving(symbol),
        _ => symbol,
    }
}

/// Why work that could start has not started.
fn waiting(app: &App) -> State {
    let project = app.project.as_ref();
    if project.is_some_and(|p| matches!(p.state, ProjectState::Paused | ProjectState::Stopped)) {
        State::Paused
    } else if project.is_some_and(|p| p.problem.is_some() || !p.untrusted.is_empty()) {
        State::CannotStart
    } else {
        State::WaitsForWorker
    }
}

/// Finished work keeps its state while a run reviews or merges it.
fn is_running(work: &Assignment, kind: RunKind) -> bool {
    let last = work.runs.last();
    last.is_some_and(|run| run.kind == kind && run.cost == Cost::Running)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{assignment, opened, planned_work, project};
    use crate::view::tests::sized;
    use choreographer_core::assignment::{Question, Respondent};
    use choreographer_core::question::{Part, QuestionId};
    use choreographer_core::usage::RunUsage;

    fn running(mut work: Assignment, kind: RunKind) -> Assignment {
        let cost = Cost::Running;
        work.runs.push(RunUsage {
            kind,
            cost,
            model: None,
        });
        work
    }

    fn asking(waits_for: Respondent) -> Assignment {
        let mut work = assignment(11, AssignmentState::NeedsInput);
        work.question = Some(Question {
            waits_for,
            ..Question::new(QuestionId(1), vec![Part::new("Which?", &[])])
        });
        work
    }

    #[test]
    fn work_has_the_same_state_in_and_outside_of_the_plan() {
        use AssignmentState::{
            Approved, Cancelled, Done, Failed, InReview, Queued, Reviewing, Running,
        };
        let work = |state| assignment(11, state);
        let adapting = |misfit| {
            let mut work = work(Running);
            *work.fit = Fit::Misfit(misfit);
            work
        };
        let check = |alone| Misfit::Check {
            command: "make test".into(),
            output: String::new(),
            alone,
        };
        let conflicts = Misfit::Conflicts(vec!["src/a.rs".into()]);
        for (work, expected) in [
            (work(Queued), "\u{25cb} waits for a free worker"),
            (work(Running), "\u{25cf} working"),
            (adapting(conflicts), "\u{25cf} resolving conflicts"),
            (adapting(check(false)), "\u{25cf} fixing checks after merge"),
            (adapting(check(true)), "\u{25cf} fixing a failed check"),
            (
                running(work(Reviewing), RunKind::Review),
                "\u{25cf} an agent reviews it",
            ),
            (work(Reviewing), "\u{25cb} waits for a free reviewer"),
            (asking(Respondent::Planner), "\u{25cf} asks the planner"),
            (asking(Respondent::User), "? needs your answer"),
            (work(InReview), "\u{25c6} needs your review"),
            (
                running(work(Approved), RunKind::Merge),
                "\u{25cf} being merged",
            ),
            (work(Approved), "\u{25cb} waits its turn to merge"),
            (work(Done), "\u{2713} done"),
            (work(Failed), "\u{2717} failed: retry or cancel"),
            (work(Cancelled), "\u{2013} cancelled"),
        ] {
            let mut app = planned_work(&[work.state]);
            app.assignments = vec![work.clone()];
            let (task, state) = (&app.plan.graph.tasks[0], &app.plan.states[0]);
            let queue = Queue::new(&app);
            assert_eq!(of_task(&app, &queue, task, state).text(), expected);
            let mut other = opened(ProjectState::Active, &[]);
            other.assignments = vec![work.clone()];
            assert_eq!(of_work(&other, &work).text(), expected);
        }
    }

    #[test]
    fn paused_work_says_who_paused_it_and_why() {
        let words = |by, reason: Option<&str>, state| {
            let mut work = assignment(11, state);
            let reason = reason.map(ToOwned::to_owned);
            work.pause = Some(Box::new(Pause { by, reason }));
            // It comes before what the project would say.
            of_work(&opened(ProjectState::Paused, &[]), &work).text()
        };
        use AssignmentState::{NeedsInput, Queued, Running};
        for (by, reason, state, expected) in [
            (Author::User, None, Queued, "paused by you"),
            (Author::User, Some("later"), Queued, "paused by you: later"),
            (Author::Planner, None, NeedsInput, "paused by the planner"),
            (
                Author::Planner,
                Some("later"),
                Queued,
                "paused by the planner: later",
            ),
            // Its process has not ended yet.
            (Author::User, Some("later"), Running, "pausing"),
        ] {
            assert_eq!(words(by, reason, state), format!("\u{25a0} {expected}"));
        }
    }

    /// Three tasks, of which the last one needs the others.
    fn planned() -> App {
        let mut app = planned_work(&[AssignmentState::Queued; 3]);
        app.assignments.clear();
        app.plan.graph.tasks[2].depends_on = [TaskId(1), TaskId(2)].into();
        for state in &mut app.plan.states {
            state.progress = Progress::Open;
            state.assignment = None;
        }
        app
    }

    fn state(app: &App, index: usize) -> String {
        let (task, state) = (&app.plan.graph.tasks[index], &app.plan.states[index]);
        of_task(app, &Queue::new(app), task, state).text()
    }

    #[test]
    fn a_task_says_what_it_waits_for() {
        let mut app = planned();
        app.plan.states[2].readiness = Readiness::Blocked;
        assert_eq!(state(&app, 2), "\u{25cb} after 1, 2");
        app.plan.states[0].progress = Progress::Satisfied;
        assert_eq!(state(&app, 2), "\u{25cb} after 2");
        app.plan.states[1].readiness = Readiness::NeedsSpecification;
        assert_eq!(state(&app, 1), "\u{25cb} needs instructions");
        app.plan.states[1].readiness = Readiness::Ready;
        assert_eq!(state(&app, 1), "\u{25cb} waits for a free worker");
        let mut now = project(ProjectState::Paused);
        app.project = Some(now.clone());
        assert_eq!(state(&app, 1), "\u{25cb} project is paused");
        (now.state, now.untrusted) = (ProjectState::Active, vec!["setup: a".into()]);
        app.project = Some(now);
        assert_eq!(state(&app, 1), "\u{25cb} cannot start, see NEEDS YOU");
        app.plan.states[1].held_back_by = Some(TaskId(4));
        assert_eq!(state(&app, 1), "\u{25cb} same code as 4");
        app.plan.states[1].held_back_by = None;
        app.project = Some(project(ProjectState::Active));
        // The planner is asked for as many as there are workers.
        for index in [0, 1] {
            app.plan.states[index].progress = Progress::Open;
            app.plan.states[index].readiness = Readiness::NeedsSpecification;
        }
        assert_eq!(state(&app, 1), "\u{25cb} needs instructions");
        let project = app.project.as_mut().unwrap();
        project.planning = true;
        assert_eq!(state(&app, 1), "\u{25cb} the planner prepares it");
        app.project.as_mut().unwrap().max_workers = 1;
        assert_eq!(state(&app, 1), "\u{25cb} needs instructions");
        // Neither has started, but the first one comes first.
        for index in [0, 1] {
            app.plan.states[index].readiness = Readiness::Ready;
            app.plan.graph.tasks[index].specification = Some("Do it".into());
            app.plan.graph.tasks[index].paths = ["src".to_owned()].into();
        }
        assert_eq!(state(&app, 0), "\u{25cb} waits for a free worker");
        assert_eq!(state(&app, 1), "\u{25cb} same code as 1");
        // Starting it failed before its work was announced.
        app.plan.states[1].progress = Progress::Assigned;
        app.plan.states[1].assignment = Some(choreographer_core::assignment::AssignmentId(99));
        assert_eq!(state(&app, 1), "\u{25cb} waits for a free worker");
    }

    #[test]
    fn a_task_says_that_it_or_what_it_needs_is_on_hold() {
        use crate::board::tests::{hold, planned};
        // 2 needs 1, and 3 needs 2 and 4.
        let mut app = planned(&[&[], &[1], &[2, 4], &[]]);
        hold(&mut app, 1, "until Monday");
        assert_eq!(state(&app, 0), "\u{25a0} on hold: until Monday");
        let behind = "\u{25cb} waits for 1, which is on hold";
        assert_eq!([state(&app, 1), state(&app, 2)], [behind, behind]);
        hold(&mut app, 4, "");
        assert_eq!(state(&app, 3), "\u{25a0} on hold");
        assert_eq!(state(&app, 2), "\u{25cb} waits for 1, 4, which are on hold");
    }

    #[test]
    fn symbols_that_need_the_user_are_used_for_nothing_else() {
        let needs_user = [State::NeedsAnswer, State::NeedsReview, State::Failed];
        let others = [
            State::Working,
            State::AsksPlanner,
            State::AgentReviews,
            State::Merging,
            State::Paused,
            State::WaitsForWorker,
            State::Done,
            State::Cancelled,
            State::OnHold(String::new()),
        ];
        for state in &needs_user {
            assert!(others.iter().all(|other| other.symbol() != state.symbol()));
        }
    }

    #[test]
    fn the_list_the_heading_and_the_graph_agree() {
        use crate::app::tests::press;
        let mut app = planned_work(&[AssignmentState::InReview]);
        press(&mut app, 'j');
        let shown = sized(&app, 120, 30);
        assert!(shown.contains("\u{25c6} 1 InReview"), "{shown}");
        assert!(
            shown.contains("\u{25b8}\u{25c6} Review: InReview"),
            "{shown}"
        );
        assert_eq!(shown.matches("needs your review").count(), 1, "{shown}");
        press(&mut app, 'g');
        let shown = sized(&app, 120, 30);
        assert!(shown.contains("1 \u{25c6} needs your review"), "{shown}");
    }
}
