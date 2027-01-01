//! What the states of tasks and of other work are called. Everything that shows a state uses this.

use crate::assignment::{
    self, Assignment, AssignmentState, Fit, Misfit, Pause, is_with_architect, is_with_planner,
};
use crate::graph::{Author, Progress, Readiness, Task, TaskId, on_hold};
use crate::known::Known;
use crate::project::{Project, ProjectState};
use crate::protocol::TaskState;
use crate::queue::Queue;
use crate::usage::{Cost, RunKind};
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
    /// The provider reported that a limit is reached. The text says until when.
    LimitReached(String),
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
    /// The same as [`Self::LimitReached`] for finished work.
    ReviewLimitReached(String),
    AgentReviews,
    AsksPlanner,
    /// The user left its question to the architect.
    ArchitectDecides,
    NeedsAnswer,
    NeedsApproval,
    NeedsReview,
    WaitsForMerge,
    Merging,
    Done,
    Failed,
    Cancelled,
}

/// A part of the words of a state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Words {
    Text(String),
    /// The numbers of these tasks, with commas between them.
    Tasks(Vec<TaskId>),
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
            | Self::ArchitectDecides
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
            | Self::LimitReached(_)
            | Self::ReviewLimitReached(_)
            | Self::WaitsForReviewer
            | Self::WaitsForMerge => "\u{25cb}",
            Self::Done => "\u{2713}",
            Self::Cancelled => "\u{2013}",
        }
    }

    pub fn words(&self) -> String {
        let parts = self.parts().into_iter();
        let texts = parts.map(|part| match part {
            Words::Text(text) => text,
            Words::Tasks(tasks) => numbers(&tasks),
        });
        texts.collect()
    }

    /// The words, with the tasks that they name on their own.
    pub fn parts(&self) -> Vec<Words> {
        let text = |text: &str| Words::Text(text.into());
        let name = match self {
            Self::OnHold(reason) => return vec![Words::Text(on_hold(reason))],
            Self::WorkPaused(pause) => return vec![Words::Text(paused(pause))],
            Self::LimitReached(limit) | Self::ReviewLimitReached(limit) => {
                return vec![Words::Text(limit.clone())];
            }
            Self::WorkPausing => "pausing",
            Self::BehindHold(tasks) => {
                let are = if tasks.len() == 1 { "is" } else { "are" };
                let held = Words::Text(format!(", which {are} on hold"));
                return vec![text("waits for "), Words::Tasks(tasks.clone()), held];
            }
            Self::Blocked(tasks) => return vec![text("after "), Words::Tasks(tasks.clone())],
            Self::HeldBack(task) => {
                return vec![text("same code as "), Words::Tasks(vec![*task])];
            }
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
            Self::ArchitectDecides => "the architect decides",
            Self::NeedsAnswer => "needs your answer",
            Self::NeedsApproval => "shows you its approach",
            Self::NeedsReview => "needs your review",
            Self::WaitsForMerge => "waits its turn to merge",
            Self::Merging => "being merged",
            Self::Done => "done",
            Self::Failed => "failed: retry or cancel",
            Self::Cancelled => "cancelled",
        };
        vec![text(name)]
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
pub fn of_task(known: Known<'_>, queue: &Queue, task: &Task, state: &TaskState) -> State {
    match (state.progress, state.readiness) {
        (Progress::Satisfied, _) => State::Done,
        // The daemon announces work before the plan that mentions it. Only if starting it fails
        // right after a worker was chosen have we not heard of it, and then it is in the queue.
        (Progress::Assigned, _) => known
            .work_on(state.task)
            .map_or_else(|| waiting(known, None), |work| of_work(known, work)),
        // This work was announced at the latest when it started, so it is always known. If it were
        // not, then this much would be true.
        (Progress::Finished, _) => known
            .work_on(state.task)
            .map_or(State::WaitsForMerge, |work| of_work(known, work)),
        (Progress::Open, Readiness::OnHold) => {
            let tasks = known.plan.graph.together(task.id).into_iter();
            let mut reasons = tasks.filter_map(|task| task.on_hold.clone());
            State::OnHold(reasons.next().unwrap_or_default())
        }
        (Progress::Open, Readiness::Blocked) => {
            let held = queue.held(known, task);
            if !held.is_empty() {
                return State::BehindHold(held.into_iter().collect());
            }
            let is_done = |id: &TaskId| {
                let mut states = known.plan.states.iter();
                states.any(|state| state.task == *id && state.progress == Progress::Satisfied)
            };
            let tasks = known.plan.graph.together(task.id);
            let is_inside = |id: &TaskId| tasks.iter().any(|task| task.id == *id);
            let needs = tasks.iter().flat_map(|task| &task.depends_on);
            let needs = needs.filter(|id| !is_done(id) && !is_inside(id));
            let needs: BTreeSet<_> = needs.copied().collect();
            State::Blocked(needs.into_iter().collect())
        }
        (Progress::Open, Readiness::NeedsSpecification) => {
            let is_planning = known.project.is_some_and(|p| p.planning);
            let mut together = known.plan.graph.together(task.id).into_iter();
            if !together.any(|task| queue.wanted.contains(&task.id)) {
                return State::NeedsInstructions;
            }
            let limit = known.project.and_then(Project::limit_of_planner);
            match limit.filter(|_| !is_planning && !is_paused(known)) {
                _ if is_planning => State::PlannerPrepares,
                Some(limit) => State::LimitReached(limit.into()),
                None => State::NeedsInstructions,
            }
        }
        (Progress::Open, Readiness::Ready | Readiness::Taken) => state
            .held_back_by
            .or_else(|| queue.comes_after(known, task))
            .map_or_else(
                || {
                    let mut tasks = known.plan.graph.together(task.id).into_iter();
                    let limit = |project: &'_ Project| {
                        tasks.find_map(|task| project.limit_of_task(task.id).map(str::to_owned))
                    };
                    waiting(known, known.project.and_then(limit))
                },
                State::HeldBack,
            ),
    }
}

pub fn of_work(known: Known<'_>, work: &Assignment) -> State {
    if let Some(pause) = &work.pause {
        return match assignment::is_running(work) {
            true => State::WorkPausing,
            false => State::WorkPaused(pause.clone()),
        };
    }
    let limit = known
        .project
        .and_then(|project| project.limit_of_work(work.id));
    match work.state {
        AssignmentState::Queued => waiting(known, limit.map(str::to_owned)),
        AssignmentState::Running if work.is_before_approval() => State::PreparesApproach,
        AssignmentState::Running => match &*work.fit {
            Fit::Misfit(Misfit::Conflicts(_)) => State::ResolvesConflicts,
            Fit::Misfit(misfit) if misfit.is_alone() => State::FixesCheck,
            Fit::Misfit(_) => State::FixesChecksAfterMerge,
            Fit::Fits | Fit::Unknown | Fit::Unchecked(_) => State::Working,
        },
        AssignmentState::NeedsInput if is_with_planner(work) => State::AsksPlanner,
        AssignmentState::NeedsInput if work.waiting_approach().is_some() => State::NeedsApproval,
        AssignmentState::NeedsInput if is_with_architect(work) => State::ArchitectDecides,
        AssignmentState::NeedsInput => State::NeedsAnswer,
        AssignmentState::Reviewing if is_running(work, RunKind::Review) => State::AgentReviews,
        AssignmentState::Reviewing => match limit.filter(|_| !is_paused(known)) {
            Some(limit) => State::ReviewLimitReached(limit.into()),
            None => State::WaitsForReviewer,
        },
        AssignmentState::InReview => State::NeedsReview,
        AssignmentState::Approved if is_running(work, RunKind::Merge) => State::Merging,
        AssignmentState::Approved => State::WaitsForMerge,
        AssignmentState::Done => State::Done,
        AssignmentState::Failed => State::Failed,
        AssignmentState::Cancelled => State::Cancelled,
    }
}

/// Whether the whole project is paused.
fn is_paused(known: Known<'_>) -> bool {
    let project = known.project;
    project.is_some_and(|p| matches!(p.state, ProjectState::Paused | ProjectState::Stopped))
}

/// Why work that could start has not started. `limit` is what it waits for if a limit is reached.
fn waiting(known: Known<'_>, limit: Option<String>) -> State {
    let project = known.project;
    if is_paused(known) {
        State::Paused
    } else if project.is_some_and(|p| p.problem.is_some() || !p.untrusted.is_empty()) {
        State::CannotStart
    } else if let Some(limit) = limit {
        State::LimitReached(limit)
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
    use crate::assignment::{AssignmentId, Question, Respondent};
    use crate::graph::HandedOverState;
    use crate::known::tests::{Kept, assignment, planned, project};
    use crate::question::{Part, QuestionId};
    use crate::usage::RunUsage;

    fn running(mut work: Assignment, kind: RunKind) -> Assignment {
        let cost = Cost::Running;
        work.runs.push(RunUsage {
            kind,
            cost,
            model: None,
            started_at: None,
            ended_at: None,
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
        let mut with_architect = asking(Respondent::User);
        with_architect.question.as_mut().unwrap().handed_over =
            Some(HandedOverState::Deciding { since: 5 });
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
            (with_architect, "\u{25cf} the architect decides"),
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
            let mut kept = planned(&[&[]]);
            kept.assignments = vec![work.clone()];
            assert_eq!(of_work(kept.known(), &work).text(), expected);
            kept.plan.states[0].progress = Progress::Assigned;
            kept.plan.states[0].assignment = Some(work.id);
            assert_eq!(state(&kept, 0), expected);
        }
    }

    #[test]
    fn paused_work_says_who_paused_it_and_why() {
        let words = |by, reason: Option<&str>, state| {
            let mut work = assignment(11, state);
            let reason = reason.map(ToOwned::to_owned);
            work.pause = Some(Box::new(Pause {
                by,
                reason,
                since: None,
            }));
            // It comes before what the project would say.
            let mut kept = planned(&[]);
            kept.project.state = ProjectState::Paused;
            of_work(kept.known(), &work).text()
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

    fn state(kept: &Kept, index: usize) -> String {
        let (task, state) = (&kept.plan.graph.tasks[index], &kept.plan.states[index]);
        of_task(kept.known(), &Queue::new(kept.known()), task, state).text()
    }

    #[test]
    fn a_task_says_what_it_waits_for() {
        let mut kept = planned(&[&[], &[], &[1, 2]]);
        assert_eq!(state(&kept, 2), "\u{25cb} after 1, 2");
        kept.plan.states[0].progress = Progress::Satisfied;
        assert_eq!(state(&kept, 2), "\u{25cb} after 2");
        kept.plan.states[1].readiness = Readiness::NeedsSpecification;
        assert_eq!(state(&kept, 1), "\u{25cb} needs instructions");
        kept.plan.states[1].readiness = Readiness::Ready;
        assert_eq!(state(&kept, 1), "\u{25cb} waits for a free worker");
        let mut now = project(ProjectState::Paused);
        kept.project = now.clone();
        assert_eq!(state(&kept, 1), "\u{25cb} project is paused");
        (now.state, now.untrusted) = (ProjectState::Active, vec!["setup: a".into()]);
        kept.project = now;
        assert_eq!(state(&kept, 1), "\u{25cb} cannot start, see NEEDS YOU");
        kept.plan.states[1].held_back_by = Some(TaskId(4));
        assert_eq!(state(&kept, 1), "\u{25cb} same code as 4");
        kept.plan.states[1].held_back_by = None;
        kept.project = project(ProjectState::Active);
        // The planner is asked for as many as there are workers.
        for index in [0, 1] {
            kept.plan.states[index].progress = Progress::Open;
            kept.plan.states[index].readiness = Readiness::NeedsSpecification;
        }
        assert_eq!(state(&kept, 1), "\u{25cb} needs instructions");
        kept.project.planning = true;
        assert_eq!(state(&kept, 1), "\u{25cb} the planner prepares it");
        kept.project.max_workers = 1;
        assert_eq!(state(&kept, 1), "\u{25cb} needs instructions");
        // Neither has started, but the first one comes first.
        for index in [0, 1] {
            kept.plan.states[index].readiness = Readiness::Ready;
            kept.plan.graph.tasks[index].specification = Some("Do it".into());
            kept.plan.graph.tasks[index].paths = ["src".to_owned()].into();
        }
        assert_eq!(state(&kept, 0), "\u{25cb} waits for a free worker");
        assert_eq!(state(&kept, 1), "\u{25cb} same code as 1");
        // Starting it failed before its work was announced.
        kept.plan.states[1].progress = Progress::Assigned;
        kept.plan.states[1].assignment = Some(AssignmentId(99));
        assert_eq!(state(&kept, 1), "\u{25cb} waits for a free worker");
    }

    #[test]
    fn a_task_says_that_it_or_what_it_needs_is_on_hold() {
        let hold = |kept: &mut Kept, task: usize, reason: &str| {
            kept.plan.graph.tasks[task - 1].on_hold = Some(reason.into());
            kept.plan.states[task - 1].readiness = Readiness::OnHold;
        };
        // 2 needs 1, and 3 needs 2 and 4.
        let mut kept = planned(&[&[], &[1], &[2, 4], &[]]);
        hold(&mut kept, 1, "until Monday");
        assert_eq!(state(&kept, 0), "\u{25a0} on hold: until Monday");
        let behind = "\u{25cb} waits for 1, which is on hold";
        assert_eq!([state(&kept, 1), state(&kept, 2)], [behind, behind]);
        hold(&mut kept, 4, "");
        assert_eq!(state(&kept, 3), "\u{25a0} on hold");
        assert_eq!(
            state(&kept, 2),
            "\u{25cb} waits for 1, 4, which are on hold"
        );
    }

    #[test]
    fn the_parts_of_a_state_name_its_tasks() {
        let text = |text: &str| Words::Text(text.into());
        let tasks = |tasks: &[i64]| tasks.iter().copied().map(TaskId).collect::<Vec<_>>();
        let numbers = |ids: &[i64]| Words::Tasks(tasks(ids));
        for (state, parts, words) in [
            (
                State::Blocked(tasks(&[183, 190])),
                vec![text("after "), numbers(&[183, 190])],
                "after 183, 190",
            ),
            (
                State::BehindHold(tasks(&[183])),
                vec![
                    text("waits for "),
                    numbers(&[183]),
                    text(", which is on hold"),
                ],
                "waits for 183, which is on hold",
            ),
            (
                State::HeldBack(TaskId(5)),
                vec![text("same code as "), numbers(&[5])],
                "same code as 5",
            ),
            // Numbers in a reason are only text.
            (
                State::OnHold("after 7".into()),
                vec![text("on hold: after 7")],
                "on hold: after 7",
            ),
        ] {
            assert_eq!(state.parts(), parts);
            assert_eq!(state.words(), words);
        }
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
}
