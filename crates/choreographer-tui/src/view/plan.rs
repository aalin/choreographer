//! The plan, proposals to change it, and the conversation with the planner.

use super::{
    SELECTED, assignment_state, draw_from_top, draw_newest, first_visible, graph, usage, wrap,
};
use crate::app::App;
use crate::mouse::{Pane, Target};
use choreographer_core::graph::{Author, Kind, MilestoneId, Progress, Proposal, Readiness, Task};
use choreographer_core::protocol::{ChatMessage, Speaker, TaskState};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Stylize};
use ratatui::text::Line;
use ratatui::widgets::{Block, Paragraph};

/// A longer message, such as an imported document, is cut.
const MESSAGE_LINES: usize = 40;

pub fn draw_plan(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let proposal = app.shown_proposal();
    if app.as_graph && !app.shown_graph().tasks.is_empty() {
        // A proposal that does not fit has no graph, only a problem.
        if proposal.is_none_or(|proposal| proposal.result.is_ok()) {
            return draw_as_graph(frame, app, area);
        }
    }
    if let Some(proposal) = proposal {
        return draw_proposal(frame, app, proposal, area);
    }
    let details = app.selected_task();
    let lower = if details.is_some() { 50 } else { 0 };
    let [list, bottom] =
        Layout::vertical([Constraint::Fill(1), Constraint::Percentage(lower)]).areas(area);

    let mut lines = Vec::new();
    // The task of each line.
    let mut shown = Vec::new();
    let mut selected = 0;
    let milestones = app.plan.graph.milestones.iter();
    let headings = milestones.map(|m| (Some(m.id), m.title.as_str()));
    for (id, title) in headings.chain([(None, "Without a milestone")]) {
        let tasks: Vec<_> = tasks(app, id).collect();
        if id.is_none() && tasks.is_empty() {
            continue;
        }
        lines.push(Line::from(format!(" {title}").bold()));
        shown.push(None);
        for (task, state) in tasks {
            let is_selected = Some(task.id) == app.task;
            if is_selected {
                selected = lines.len();
            }
            lines.push(task_line(app, task, state, is_selected));
            shown.push(Some(task.id));
        }
    }
    if lines.is_empty() {
        let hint = " There is no plan yet. Press m and tell the planner what you want.";
        lines.push(hint.dark_gray().into());
    }
    let block = Block::bordered().title(format!(" Plan, revision {} ", app.plan.revision));
    let visible = block.inner(list).height as usize;
    let first = first_visible(app.tasks_top.get(), selected, lines.len(), visible);
    app.tasks_top.set(first);
    let mut hits = app.hits.borrow_mut();
    hits.add_pane(list, Pane::List);
    for (area, task) in block.inner(list).rows().zip(shown.into_iter().skip(first)) {
        if let Some(task) = task {
            hits.add(area, Target::Task(task));
        }
    }
    drop(hits);
    let lines = lines.split_off(first);
    frame.render_widget(Paragraph::new(lines).block(block), list);

    if let Some(task) = details {
        draw_task(frame, app, task, bottom);
    }
}

fn draw_as_graph(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let task = app.selected_task();
    let lower = if task.is_some() { 40 } else { 0 };
    let [top, bottom] =
        Layout::vertical([Constraint::Fill(1), Constraint::Percentage(lower)]).areas(area);
    graph::draw_graph(frame, app, top);
    if let Some(task) = task {
        draw_task(frame, app, task, bottom);
    }
}

fn tasks(app: &App, milestone: Option<MilestoneId>) -> impl Iterator<Item = (&Task, &TaskState)> {
    let tasks = app.plan.graph.tasks.iter().zip(&app.plan.states);
    tasks.filter(move |(task, _)| task.milestone == milestone)
}

fn task_line<'a>(app: &App, task: &'a Task, state: &TaskState, is_selected: bool) -> Line<'a> {
    let (label, color) = label(app, state);
    let mark = if is_selected { SELECTED } else { " " };
    let mut spans = vec![
        format!(" {mark} {label:<13}").fg(color),
        format!("{} {}", task.id.0, task.title).into(),
    ];
    let open = task.depends_on.iter().filter(|id| {
        let mut states = app.plan.states.iter();
        !states.any(|state| state.task == **id && state.progress == Progress::Satisfied)
    });
    let open: Vec<_> = open.map(|id| id.0.to_string()).collect();
    if state.readiness == Readiness::Blocked {
        spans.push(format!("  after {}", open.join(", ")).dark_gray());
    }
    let line = Line::from(spans);
    if is_selected { line.bold() } else { line }
}

pub fn label(app: &App, state: &TaskState) -> (&'static str, Color) {
    match (state.progress, state.readiness) {
        (Progress::Satisfied, _) => ("done", Color::Green),
        (Progress::Finished, _) => ("to be merged", Color::Magenta),
        (Progress::Assigned, _) => {
            let mut assignments = app.assignments.iter();
            let found = assignments.find(|a| Some(a.id) == state.assignment);
            found.map_or(("working", Color::Cyan), assignment_state)
        }
        (Progress::Open, Readiness::Ready) => ("ready", Color::Cyan),
        (Progress::Open, _) => ("open", Color::DarkGray),
    }
}

fn draw_task(frame: &mut Frame<'_>, app: &App, task: &Task, area: Rect) {
    let width = area.width.saturating_sub(2) as usize;
    let mut lines: Vec<Line<'_>> = Vec::new();
    let work = app.work_on(task.id);
    let work = app.assignments.iter().find(|a| Some(a.id) == work);
    if let Some(usage) = work.and_then(usage) {
        let usage = wrap(&format!("Usage: {usage}"), width).into_iter();
        lines.extend(usage.map(|line| line.dark_gray().into()));
        lines.push(Line::default());
    }
    let mut add = |heading: &'static str, text: &str| {
        lines.push(heading.bold().into());
        lines.extend(wrap(text, width).into_iter().map(Line::from));
        lines.push(Line::default());
    };
    if !task.description.is_empty() {
        add("Description", &task.description);
    }
    if !task.depends_on.is_empty() {
        let needs = task.depends_on.iter().map(|id| {
            let title = app.shown_graph().task(*id).map_or("", |task| &task.title);
            format!("{} {title}", id.0)
        });
        add("Needs", &needs.collect::<Vec<_>>().join("\n"));
    }
    let mut states = app.plan.states.iter();
    let state = states.find(|state| state.task == task.id);
    if let Some(other) = state.and_then(|state| state.held_back_by) {
        let title = app.shown_graph().task(other).map_or("", |task| &task.title);
        let text = format!("{} {title}\nBoth change the same code.", other.0);
        add("Waits for", &text);
    }
    if !task.paths.is_empty() {
        let paths: Vec<_> = task.paths.iter().map(String::as_str).collect();
        add("Likely changes", &paths.join("\n"));
    }
    match &task.specification {
        Some(specification) => add("Specification", specification),
        None => add(
            "Specification",
            "The planner writes it shortly before the task starts.",
        ),
    }
    if task.agent_review {
        lines.push("An agent reviews the work.".into());
    }
    let title = format!(" {} {} ", task.id.0, task.title);
    draw_from_top(frame, app, title, lines, area);
}

fn draw_proposal(frame: &mut Frame<'_>, app: &App, proposal: &Proposal, area: Rect) {
    let width = area.width.saturating_sub(2) as usize;
    let who = match proposal.author {
        Author::User => "you",
        Author::Planner => "the planner",
        Author::Mcp => "a connected agent",
    };
    let mut lines: Vec<Line<'_>> = Vec::new();
    lines.extend(wrap(&proposal.reason, width).into_iter().map(Line::from));
    lines.push(Line::default());
    match &proposal.result {
        Err(problem) => {
            let text = format!("It does not fit the plan any more: {problem}");
            lines.extend(wrap(&text, width).into_iter().map(|line| line.red().into()));
        }
        Ok(next) => {
            for difference in app.plan.graph.differences(next) {
                let (mark, color) = match difference.kind {
                    Kind::Added => ("+", Color::Green),
                    Kind::Changed => ("~", Color::Yellow),
                    Kind::Removed => ("-", Color::Red),
                };
                let title = format!("{mark} {}", difference.title);
                lines.extend(
                    wrap(&title, width)
                        .into_iter()
                        .map(|line| line.fg(color).into()),
                );
                for detail in &difference.details {
                    // The heading already shows the title.
                    if difference.kind == Kind::Added && detail.starts_with("Title: ") {
                        continue;
                    }
                    let detail = wrap(detail, width.saturating_sub(4)).into_iter();
                    lines.extend(detail.map(|line| Line::from(format!("    {line}"))));
                }
            }
        }
    }
    let count = app.plan.proposals.len();
    let more = if count > 1 {
        format!("(1 of {count}) ")
    } else {
        String::new()
    };
    let title = format!(" Proposal {} by {who} {more}", proposal.id.0);
    draw_from_top(frame, app, title, lines, area);
}

pub fn draw_chat(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let width = area.width.saturating_sub(2) as usize;
    let mut lines = Vec::new();
    for message in &app.chat {
        lines.extend(message_lines(message, width));
        lines.push(Line::default());
    }
    if app.chat.is_empty() {
        lines.push(
            "Press m and tell the planner what you want to build."
                .dark_gray()
                .into(),
        );
    } else if app.project.as_ref().is_some_and(|project| project.planning) {
        lines.push("The planner is working...".cyan().into());
    } else {
        lines.pop();
    }
    draw_newest(frame, app, " Planner ".into(), lines, area);
}

fn message_lines(message: &ChatMessage, width: usize) -> Vec<Line<'static>> {
    let (name, color) = match message.speaker {
        Speaker::User => ("You", Color::Green),
        Speaker::Planner => ("Planner", Color::Cyan),
        Speaker::Mcp => ("Connected agent", Color::Magenta),
        Speaker::Event => {
            // The work itself shows the whole report.
            let mut text = wrap(&format!("* {}", message.text), width);
            text.truncate(1);
            return text
                .into_iter()
                .map(|line| line.dark_gray().into())
                .collect();
        }
    };
    let mut text = wrap(&message.text, width);
    let excess = text.len().saturating_sub(MESSAGE_LINES);
    if excess > 0 {
        text.truncate(MESSAGE_LINES);
        text.push(format!("... {excess} more lines"));
    }
    let name = Line::from(name.fg(color).bold());
    [name]
        .into_iter()
        .chain(text.into_iter().map(Line::from))
        .collect()
}
