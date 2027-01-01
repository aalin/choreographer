//! Where a project stands, in one short answer. The rules and the words are those of the core.

use super::short;
use crate::Result;
use crate::planner::date;
use crate::server::State;
use crate::store::StoredProject;
use choreographer_core::assignment::{Assignment, Question, numbers_of, step_of};
use choreographer_core::graph::{Progress, Task, TaskId};
use choreographer_core::idea::IdeaSummary;
use choreographer_core::known::Known;
use choreographer_core::needs::{self, About, Kind, Note};
use choreographer_core::project::{Project, ProjectState};
use choreographer_core::protocol::LogEntry;
use choreographer_core::queue::Queue;
use choreographer_core::state::{self, State as Shown};
use std::collections::BTreeSet;

/// How many characters the whole answer has at most.
const ANSWER: usize = 6_000;
/// How many characters a title or a reason has at most.
const TEXT: usize = 90;
/// How many characters a line has at most.
const LINE: usize = 240;
/// How many entries of the log are shown.
const EVENTS: usize = 10;

struct Section {
    title: &'static str,
    lines: Vec<String>,
    /// How many of them are shown.
    shown: usize,
    /// Which tool has the rest.
    more: &'static str,
}

/// What an entry waits for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    WorkedOn,
    /// The user has to decide, and [`needs`] knows it.
    User,
    Planner,
    Other,
    Stuck,
    Over,
}

impl State {
    pub(super) fn overview(&mut self, project: &StoredProject) -> Result<String> {
        let id = project.id;
        let view = self.view(project)?;
        let plan = self.plan(id)?;
        let assignments = self.store.assignments(id)?.into_iter();
        let assignments: Vec<_> = assignments.map(|work| work.shown).collect();
        let known = Known {
            project: Some(&view),
            plan: &plan,
            assignments: &assignments,
        };
        let questions = self.store.open_questions(id)?;
        let ideas = self.store.ideas(id)?;
        let log = self.store.history(id, EVENTS)?;
        Ok(overview(known, &view, &questions, &ideas, &log))
    }
}

pub(super) fn overview(
    known: Known<'_>,
    project: &Project,
    questions: &[Question],
    ideas: &[IdeaSummary],
    log: &[LogEntry],
) -> String {
    let entries = entries(known);
    let of = |group: Group| {
        let lines = entries.iter().filter(|(one, _)| *one == group);
        lines.map(|(_, line)| line.clone()).collect::<Vec<_>>()
    };
    let section = |title, lines: Vec<String>, more| Section {
        title,
        shown: lines.len(),
        lines,
        more,
    };
    let events = log.iter().rev().map(|entry| event(known, entry));
    let sections = [
        section(
            "Milestones that are not finished",
            milestones(known),
            "read_plan",
        ),
        section("Worked on now", of(Group::WorkedOn), "read_plan"),
        section(
            "Waits for the user",
            for_user(known, project, questions, ideas),
            "read_plan",
        ),
        section("Waits for the planner", of(Group::Planner), "read_plan"),
        section(
            "Waits for other work or a free worker",
            of(Group::Other),
            "read_plan",
        ),
        section("Blocked or failed", of(Group::Stuck), "read_plan"),
        section(
            "What happened last, the newest first",
            events.collect(),
            "search",
        ),
    ];
    fit(&head(project), sections.into())
}

/// Puts everything together, and leaves out the last entries of the longest sections until it is
/// short enough.
fn fit(head: &str, mut sections: Vec<Section>) -> String {
    loop {
        let parts = sections.iter().map(Section::text);
        let text = [head.to_owned()].into_iter().chain(parts);
        let text = text.collect::<Vec<_>>().join("\n\n");
        if text.chars().count() <= ANSWER {
            return text;
        }
        let longest = sections.iter_mut().max_by_key(|section| section.size());
        match longest.filter(|section| section.shown > 0) {
            Some(section) => section.shown -= 1,
            None => return text,
        }
    }
}

impl Section {
    fn size(&self) -> usize {
        let lines = self.lines[..self.shown].iter();
        lines.map(|line| line.chars().count()).sum()
    }

    fn text(&self) -> String {
        let mut lines = vec![format!("{}:", self.title)];
        if self.lines.is_empty() {
            lines[0] += " nothing";
        }
        let shown = self.lines[..self.shown].iter();
        lines.extend(shown.map(|line| format!("- {line}")));
        let left_out = self.lines.len() - self.shown;
        if left_out > 0 {
            lines.push(format!("- {left_out} more are left out, see {}", self.more));
        }
        lines.join("\n")
    }
}

/// Why nothing new starts in this state, also after an answer. Nothing if it does.
pub(crate) fn cannot_start(state: ProjectState) -> Option<&'static str> {
    match state {
        ProjectState::Active => None,
        ProjectState::Paused | ProjectState::Stopped => Some(
            "New work cannot start now, only after the project is resumed and while it is open \
             in the TUI or the web app.",
        ),
        ProjectState::Draining | ProjectState::Idle => Some(
            "New work cannot start now, only while the project is open in the TUI or the web app.",
        ),
    }
}

fn head(project: &Project) -> String {
    let notes = needs::notes(Some(project));
    let hinders = notes.iter().any(|note| !matches!(note, Note::Mistake(_)));
    let start = match project.state {
        ProjectState::Active if hinders => {
            "New work cannot start now, see what waits for the user."
        }
        ProjectState::Active if project.all_busy || project.runs >= project.max_workers => {
            "New work starts when a worker is free."
        }
        ProjectState::Active => "New work can start now.",
        state => cannot_start(state).unwrap_or_default(),
    };
    let planning = match project.planning {
        true => " The planner is working.",
        false => "",
    };
    format!(
        "Project: {}\nState: {}. {start}\nBusy workers: {} of {}.{planning}",
        short(&project.path.to_string_lossy(), LINE),
        project.state,
        project.runs,
        project.max_workers
    )
}

fn milestones(known: Known<'_>) -> Vec<String> {
    let states = known.plan.states.iter();
    let done: BTreeSet<TaskId> = states
        .filter(|state| state.progress == Progress::Satisfied)
        .map(|state| state.task)
        .collect();
    let graph = &known.plan.graph;
    let milestones = graph.milestones.iter().filter_map(|milestone| {
        let tasks = graph.tasks.iter();
        let tasks: Vec<_> = tasks
            .filter(|task| task.milestone == Some(milestone.id))
            .collect();
        let finished = tasks.iter().filter(|task| done.contains(&task.id)).count();
        (tasks.is_empty() || finished < tasks.len()).then(|| {
            format!(
                "Milestone {} \"{}\": {finished} of {} tasks finished",
                milestone.id.0,
                short(&milestone.title, TEXT),
                tasks.len()
            )
        })
    });
    milestones.collect()
}

/// All tasks and other work that are not over, each group once, in the order in which they start.
fn entries(known: Known<'_>) -> Vec<(Group, String)> {
    let queue = Queue::new(known);
    let graph = &known.plan.graph;
    let mut seen = BTreeSet::new();
    let mut entries = Vec::new();
    for task in &graph.tasks {
        if !seen.insert(task.id) {
            continue;
        }
        let Some(now) = known.plan.states.iter().find(|now| now.task == task.id) else {
            continue;
        };
        let shown = state::of_task(known, &queue, task, now);
        let work = known
            .work_on(task.id)
            .filter(|_| now.progress != Progress::Open);
        if work.is_some() || now.progress == Progress::Open {
            seen.extend(known.fellows(graph, task.id));
        }
        let name = match work {
            Some(work) => name_of(known, work),
            None => name_of_task(known, task),
        };
        let place = queue.place(task.id).unwrap_or(0);
        entries.push((place, group(&shown), line(&name, &shown, work)));
    }
    for work in known.other_work() {
        let shown = state::of_work(known, work);
        entries.push((
            0,
            group(&shown),
            line(&name_of(known, work), &shown, Some(work)),
        ));
    }
    entries.sort_by_key(|(place, ..)| *place);
    let entries = entries.into_iter();
    entries.map(|(_, group, line)| (group, line)).collect()
}

fn group(shown: &Shown) -> Group {
    match shown {
        Shown::Working
        | Shown::PreparesApproach
        | Shown::ResolvesConflicts
        | Shown::FixesChecksAfterMerge
        | Shown::FixesCheck
        | Shown::AgentReviews
        | Shown::ArchitectDecides
        | Shown::Merging
        | Shown::WorkPausing => Group::WorkedOn,
        Shown::NeedsAnswer | Shown::NeedsApproval | Shown::NeedsReview => Group::User,
        Shown::AsksPlanner | Shown::NeedsInstructions | Shown::PlannerPrepares => Group::Planner,
        Shown::Blocked(_)
        | Shown::HeldBack(_)
        | Shown::WaitsForWorker
        | Shown::WaitsForReviewer
        | Shown::WaitsForMerge => Group::Other,
        Shown::OnHold(_)
        | Shown::WorkPaused(_)
        | Shown::BehindHold(_)
        | Shown::Paused
        | Shown::CannotStart
        | Shown::LimitReached(_)
        | Shown::ReviewLimitReached(_)
        | Shown::Failed => Group::Stuck,
        Shown::Done | Shown::Cancelled => Group::Over,
    }
}

fn line(name: &str, shown: &Shown, work: Option<&Assignment>) -> String {
    let mut line = format!("{name}: {}", short(&shown.words(), TEXT));
    let reason = work.filter(|_| *shown == Shown::Failed);
    let reason = reason.and_then(|work| work.summary.as_deref().or(work.problem.as_deref()));
    if let Some(reason) = reason {
        line += &format!(", because: {}", short(reason, TEXT));
    }
    if let Some((number, step)) = work.and_then(step_of) {
        line += &format!(", step {number}: {}", short(step, TEXT));
    }
    short(&line, LINE)
}

/// The tasks, the title and the assignment.
fn name_of(known: Known<'_>, work: &Assignment) -> String {
    let title = short(&work.title, TEXT);
    let id = work.id.0;
    if !work.group.is_empty() {
        let tasks = short(&numbers_of(work), TEXT);
        return format!("Tasks {tasks} \"{title}\" (assignment {id})");
    }
    match known.task_of(work.id) {
        Some(task) => format!("Task {} \"{title}\" (assignment {id})", task.0),
        None => format!("\"{title}\" (assignment {id})"),
    }
}

fn name_of_task(known: Known<'_>, task: &Task) -> String {
    let title = short(&task.title, TEXT);
    let mut tasks = known.fellows(&known.plan.graph, task.id);
    if tasks.is_empty() {
        return format!("Task {} \"{title}\"", task.id.0);
    }
    tasks.insert(0, task.id);
    let tasks = short(&choreographer_core::graph::listed(&tasks), TEXT);
    format!("Tasks {tasks}, first \"{title}\"")
}

/// The same as in NEEDS YOU, but failures are with what is blocked.
fn for_user(
    known: Known<'_>,
    project: &Project,
    questions: &[Question],
    ideas: &[IdeaSummary],
) -> Vec<String> {
    let notes = needs::notes(Some(project)).into_iter();
    let notes = notes.map(|note| match note {
        Note::Commands => "Commands in choreographer.toml that the user has not allowed".into(),
        Note::Mistake(text) => format!("Mistake in the settings: {text}"),
        Note::Problem(text) => format!("Problem: {text}"),
    });
    let needs = needs::decisions(known, questions, ideas).into_iter();
    let needs = needs.filter(|need| need.kind != Kind::Failure);
    let needs = needs.map(|need| {
        let title = short(&need.title, TEXT);
        let about = match need.about {
            About::Proposal(id) => format!("\"{title}\" (proposal {})", id.0),
            About::Question(id) => format!("\"{title}\" (question {})", id.0),
            About::Idea(id) => format!("\"{title}\" (idea {})", id.0),
            About::Work(id) => {
                let work = known.assignments.iter().find(|work| work.id == id);
                work.map_or(title, |work| name_of(known, work))
            }
        };
        format!("{}: {about}", need.kind.words())
    });
    notes.chain(needs).map(|line| short(&line, LINE)).collect()
}

fn event(known: Known<'_>, entry: &LogEntry) -> String {
    let message = short(&entry.message, 2 * TEXT);
    // Such as "Task 5: Approved".
    let task = message.strip_prefix("Task ").and_then(|rest| {
        let number = rest.split(|c: char| !c.is_ascii_digit()).next()?;
        number.parse().ok().map(TaskId)
    });
    let work = task.and_then(|task| known.work_on(task));
    let work = work.map_or(String::new(), |work| {
        format!(" (now assignment {})", work.id.0)
    });
    format!("{} {message}{work}", date(entry.at))
}
