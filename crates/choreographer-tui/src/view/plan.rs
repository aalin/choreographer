//! The plan, proposals to change it, and the conversation with the planner.

use super::{
    SELECTED, assignment_state, cut, draw_lines, draw_message, form_height, from_newest, from_top,
    usage, wrap,
};
use crate::app::{App, Selection};
use crate::form::Purpose;
use crate::mouse::Target;
use crate::panes::Columns;
use choreographer_core::graph::{Kind, MilestoneId, Progress, Proposal, Readiness, Task};
use choreographer_core::protocol::{ChatMessage, Speaker, TaskState};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

/// A longer message, such as an imported document, is cut.
const MESSAGE_LINES: usize = 40;
/// Reports are cut much sooner, so that they do not hide what was said.
const EVENT_LENGTH: usize = 90;

/// A line of the list of tasks, with what a click on it selects.
type Row = (Line<'static>, Option<Selection>);

pub fn draw_tasks(frame: &mut Frame<'_>, app: &App, area: Rect) -> Option<&'static str> {
    let width = area.width as usize;
    let mut rows: Vec<Row> = Vec::new();
    let milestones = app.plan.graph.milestones.iter();
    let headings = milestones.map(|m| (Some(m.id), m.title.as_str()));
    let has_milestones = !app.plan.graph.milestones.is_empty();
    let rest = if has_milestones {
        "Without a milestone"
    } else {
        "Tasks"
    };
    for (id, title) in headings.chain([(None, rest)]) {
        let tasks: Vec<_> = tasks(app, id).collect();
        if id.is_none() && tasks.is_empty() {
            continue;
        }
        add_heading(&mut rows, title, width);
        for (task, state) in tasks {
            let (label, color) = label(app, state);
            let title = format!("{} {}", task.id.0, task.title);
            let selection = Selection::Task(task.id);
            let state = (label, color, open_needs(app, task, state));
            add_item(&mut rows, app, selection, &title, state, width);
        }
    }
    let mut other = app.other_work().peekable();
    if other.peek().is_some() {
        add_heading(&mut rows, "Other work", width);
    }
    for work in other {
        let (label, color) = assignment_state(work);
        let state = (label, color, String::new());
        let selection = Selection::Work(work.id);
        add_item(&mut rows, app, selection, &work.title, state, width);
    }
    if rows.is_empty() {
        let hint = "There is no plan yet. Press m and tell the planner what you want.";
        let hint = wrap(hint, width).into_iter();
        rows.extend(hint.map(|line| (line.dark_gray().into(), None)));
    }

    let is_selected = |row: &Row| row.1.is_some() && row.1 == app.selection;
    let start = rows.iter().position(is_selected);
    // The heading above the first task is worth more than a gap below the last one.
    let start = start.map_or(0, |start| if start == 1 { 0 } else { start });
    let end = rows.iter().rposition(is_selected).unwrap_or(start);
    let visible = area.height as usize;
    let first = first_visible(app.tasks_top.get(), start, end, rows.len(), visible);
    app.tasks_top.set(first);
    let rows = rows.split_off(first);
    for (area, (_, selection)) in area.rows().zip(&rows) {
        if let Some(selection) = selection {
            app.hits.borrow_mut().add(area, Target::Select(*selection));
        }
    }
    let lines = rows.into_iter().map(|(line, _)| line).collect::<Vec<_>>();
    let has_more = first > 0 || lines.len() > visible;
    frame.render_widget(Paragraph::new(lines), area);
    has_more.then_some(" more: \u{2191}\u{2193} ")
}

fn add_heading(rows: &mut Vec<Row>, title: &str, width: usize) {
    if !rows.is_empty() {
        rows.push((Line::default(), None));
    }
    rows.push((cut(title, width).bold().into(), None));
}

/// Adds a title, and below it the state with what it waits for. What is over takes one line.
fn add_item(
    rows: &mut Vec<Row>,
    app: &App,
    selection: Selection,
    title: &str,
    (label, color, needs): (&'static str, Color, String),
    width: usize,
) {
    let is_selected = app.selection == Some(selection);
    let mark = if is_selected { SELECTED } else { " " };
    let is_over = matches!(label, "done" | "cancelled");
    let room = width.saturating_sub(if is_over { label.len() + 3 } else { 2 });
    let title = cut(title, room);
    let missing = room.saturating_sub(Span::raw(&title).width());
    let mut line = Line::from(vec![format!("{mark} ").into(), title.into()]);
    let mut add = |line: Line<'static>| {
        let line = if is_selected { line.bold() } else { line };
        rows.push((line, Some(selection)));
    };
    if is_over {
        line.push_span(" ".repeat(missing + 1));
        line.push_span(label.fg(color));
        return add(line);
    }
    add(line);
    let needs = cut(&needs, width.saturating_sub(label.len() + 4));
    add(vec![format!("    {label}").fg(color), needs.dark_gray()].into());
}

/// The first visible line of a list. It only changes when the selection would be hidden, so that
/// lines do not move away under the mouse.
fn first_visible(first: usize, start: usize, end: usize, count: usize, visible: usize) -> usize {
    let first = first.max((end + 1).saturating_sub(visible));
    first.min(start).min(count.saturating_sub(visible))
}

fn tasks(app: &App, milestone: Option<MilestoneId>) -> impl Iterator<Item = (&Task, &TaskState)> {
    let tasks = app.plan.graph.tasks.iter().zip(&app.plan.states);
    tasks.filter(move |(task, _)| task.milestone == milestone)
}

/// The tasks that a task still waits for.
fn open_needs(app: &App, task: &Task, state: &TaskState) -> String {
    if state.readiness != Readiness::Blocked {
        return String::new();
    }
    let open = task.depends_on.iter().filter(|id| {
        let mut states = app.plan.states.iter();
        !states.any(|state| state.task == **id && state.progress == Progress::Satisfied)
    });
    let open: Vec<_> = open.map(|id| id.0.to_string()).collect();
    format!("  after {}", open.join(", "))
}

pub fn label(app: &App, state: &TaskState) -> (&'static str, Color) {
    match (state.progress, state.readiness) {
        (Progress::Satisfied, _) => ("done", Color::Green),
        (Progress::Finished, _) => {
            let work = app.work_on(state.task);
            work.map_or(("to be merged", Color::Magenta), assignment_state)
        }
        (Progress::Assigned, _) => {
            let work = app.work_on(state.task);
            work.map_or(("working", Color::Cyan), assignment_state)
        }
        (Progress::Open, Readiness::Ready) => ("ready", Color::Cyan),
        (Progress::Open, _) => ("open", Color::DarkGray),
    }
}

pub fn draw_task(
    frame: &mut Frame<'_>,
    app: &App,
    task: &Task,
    area: Rect,
) -> Option<&'static str> {
    let width = area.width as usize;
    let mut lines: Vec<Line<'_>> = Vec::new();
    if let Some(usage) = app.work_on(task.id).and_then(usage) {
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
    let first = from_top(lines.len(), &app.details_scroll, area);
    draw_lines(frame, lines, first, area)
}

pub fn draw_proposal(
    frame: &mut Frame<'_>,
    app: &App,
    proposal: &Proposal,
    area: Rect,
) -> Option<&'static str> {
    let width = area.width as usize;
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
    let first = from_top(lines.len(), &app.details_scroll, area);
    draw_lines(frame, lines, first, area)
}

/// The conversation. With three panes, the box for messages is below it.
pub fn draw_planner(frame: &mut Frame<'_>, app: &App, area: Rect) -> Option<&'static str> {
    let height = match &app.form {
        _ if app.panes.columns.get() != Columns::Three => 0,
        Some(form) if form.purpose == Purpose::Message => form_height(app, form, area),
        _ if area.height < 8 => 1,
        _ => 3,
    };
    let [area, bottom] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(height)]).areas(area);
    if height > 0 {
        draw_message(frame, app, bottom);
    }
    let width = area.width as usize;
    let mut lines = Vec::new();
    for message in &app.chat {
        lines.extend(message_lines(message, width));
        lines.push(Line::default());
    }
    if app.chat.is_empty() {
        let hint = "Press m and tell the planner what you want to build.";
        let hint = wrap(hint, width).into_iter();
        lines.extend(hint.map(|line| Line::from(line.dark_gray())));
    } else if app.project.as_ref().is_some_and(|project| project.planning) {
        lines.push("The planner is working...".cyan().into());
    } else {
        lines.pop();
    }
    let first = from_newest(lines.len(), &app.chat_scroll, area);
    draw_lines(frame, lines, first, area)
}

fn message_lines(message: &ChatMessage, width: usize) -> Vec<Line<'static>> {
    let (name, color) = match message.speaker {
        Speaker::User => ("You", Color::Green),
        Speaker::Planner => ("Planner", Color::Cyan),
        Speaker::Mcp => ("Connected agent", Color::Magenta),
        Speaker::Event => {
            // The work itself shows the whole report.
            let first = message.text.lines().next().unwrap_or_default();
            let text = wrap(&cut(&format!("* {first}"), EVENT_LENGTH), width);
            let lines = text.into_iter();
            return lines.map(|line| line.dark_gray().into()).collect();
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
