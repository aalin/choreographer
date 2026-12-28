//! The middle pane: the selected task and its work, a proposal, the graph or the log.

use super::{
    assignment_state, cut, draw_form, draw_lines, form_height, from_newest, graph, help, plan,
    question_lines, review, usage, wrap,
};
use crate::app::{App, Selection, View};
use crate::form::Purpose;
use crate::mouse::Target;
use choreographer_core::assignment::Assignment;
use choreographer_core::graph::Author;
use choreographer_core::protocol::LogEntry;
use jiff::{Timestamp, tz::TimeZone};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

/// Below this height, the graph gets all the space.
const SPLIT: u16 = 12;

/// Returns how to see more, if not everything fits.
pub fn draw_details(frame: &mut Frame<'_>, app: &App, area: Rect) -> Option<&'static str> {
    let form = app.form.as_ref();
    let form = form.filter(|form| form.purpose != Purpose::Message);
    let form_height = form.map_or(0, |form| form_height(app, form, area));
    let [area, bottom] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(form_height)]).areas(area);
    if let Some(form) = form {
        draw_form(frame, app, form, bottom);
    }
    let heading = heading(
        app,
        area.width as usize,
        if area.height < 12 { 1 } else { 2 },
    );
    let [top, tabs, area] = Layout::vertical([
        Constraint::Length(heading.len() as u16),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(area);
    frame.render_widget(Paragraph::new(heading), top);
    draw_tabs(frame, app, tabs);
    match app.view() {
        View::Log => draw_log(frame, app, area),
        View::Output => {
            let work = app.work()?;
            draw_output(frame, app, work, area)
        }
        View::Instructions => {
            let task = app.selected_task()?;
            plan::draw_task(frame, app, task, area)
        }
        View::Changes => {
            let proposal = app.shown_proposal()?;
            plan::draw_proposal(frame, app, proposal, area)
        }
        View::Review => match app.reviewing() {
            Some(reviewing) => {
                review::draw_review(frame, app, reviewing, area);
                None
            }
            None => {
                let text = "Reading the changes... If this takes long, press enter to try again.";
                let lines = wrap(text, area.width as usize).into_iter();
                let lines: Vec<_> = lines.map(|line| Line::from(line.dark_gray())).collect();
                draw_lines(frame, lines, 0, area)
            }
        },
        View::Graph => draw_graph(frame, app, area),
    }
}

/// What the pane is about, in at most `rows` lines.
fn heading(app: &App, width: usize, rows: usize) -> Vec<Line<'static>> {
    let state = |label: &'static str, color, title: String| {
        let mut lines = wrap(&format!("{label}  {title}"), width);
        if lines.len() > rows {
            let last = lines.split_off(rows - 1).concat();
            lines.push(cut(&last, width));
        }
        let mut lines = lines.into_iter();
        let first = lines.next().unwrap_or_default();
        // A very narrow pane can break the state, too.
        let title = first.strip_prefix(label).map(ToOwned::to_owned);
        let first = match title {
            Some(title) => Line::from(vec![Span::from(label).fg(color), title.bold()]),
            None => first.bold().into(),
        };
        let mut result = vec![first];
        result.extend(lines.map(|line| Line::from(line.bold())));
        result
    };
    if let Some(proposal) = app.shown_proposal() {
        let who = match proposal.author {
            Author::User => "you",
            Author::Planner => "the planner",
            Author::Mcp => "a connected agent",
        };
        let more = match app.plan.proposals.len() {
            1 => String::new(),
            count => format!(" (1 of {count})"),
        };
        let title = format!("Proposal {} by {who}{more}", proposal.id.0);
        return vec![cut(&title, width).bold().into()];
    }
    if app.view() == View::Graph {
        let title = format!("Plan, revision {}", app.plan.revision);
        return vec![cut(&title, width).bold().into()];
    }
    match app.selection {
        Some(Selection::Task(id)) => {
            let title = app.selected_task().map_or("", |task| &task.title);
            let mut states = app.plan.states.iter();
            let label = states.find(|state| state.task == id);
            let (label, color) = label.map_or(("", Color::Reset), |state| plan::label(app, state));
            state(label, color, format!("{} {title}", id.0))
        }
        Some(Selection::Work(_)) => {
            let work = app.work();
            let (label, color) = work.map_or(("", Color::Reset), assignment_state);
            state(label, color, work.map_or("", |work| &work.title).into())
        }
        None => vec![cut("Activity of the project", width).bold().into()],
    }
}

fn draw_tabs(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let mut line = Line::default();
    for view in app.views() {
        let is_shown = view == app.view();
        let name = if is_shown {
            format!("[{view:?}]")
        } else {
            format!(" {view:?} ")
        };
        let x = area.x.saturating_add(line.width() as u16);
        let tab = Rect::new(x, area.y, name.len() as u16, 1);
        let target = Target::View(view);
        app.hits.borrow_mut().add(tab.intersection(area), target);
        line.push_span(if is_shown { name.bold() } else { name.into() });
    }
    frame.render_widget(line, area);
}

fn draw_log(frame: &mut Frame<'_>, app: &App, area: Rect) -> Option<&'static str> {
    let area = help::draw_start(frame, app, area);
    let entries = app.log.iter();
    let lines: Vec<_> = entries
        .flat_map(|entry| log_lines(entry, area.width as usize))
        .collect();
    let first = from_newest(lines.len(), &app.details_scroll, area);
    draw_lines(frame, lines, first, area)
}

fn log_lines(entry: &LogEntry, width: usize) -> Vec<Line<'static>> {
    let time = Timestamp::from_millisecond(entry.at).unwrap_or_default();
    let time = time.to_zoned(TimeZone::system());
    let mut time = time.strftime("%b %d %H:%M ").to_string();
    let empty = " ".repeat(time.len());
    let text = wrap(&entry.message, width.saturating_sub(time.len()));
    let text = text.into_iter().map(|line| {
        let time = std::mem::replace(&mut time, empty.clone());
        Line::from(vec![time.dark_gray(), line.into()])
    });
    text.collect()
}

/// What the worker did, and below it what came of it.
fn draw_output(
    frame: &mut Frame<'_>,
    app: &App,
    assignment: &Assignment,
    area: Rect,
) -> Option<&'static str> {
    let width = area.width as usize;
    let mut result = Vec::new();
    if let Some(question) = &assignment.question {
        result.extend(question_lines(question, width));
    }
    if let Some(summary) = &assignment.summary {
        let (_, color) = assignment_state(assignment);
        let lines = wrap(summary, width).into_iter();
        result.extend(lines.map(|line| Line::from(line.fg(color))));
    }
    if let Some(problem) = &assignment.problem {
        let lines = wrap(problem, width).into_iter();
        result.extend(lines.map(|line| Line::from(line.red())));
    }
    let mut lines: Vec<Line<'_>> = Vec::new();
    for text in &app.activity {
        let color = if text.starts_with("> ") {
            Color::DarkGray
        } else {
            Color::Reset
        };
        let text = wrap(text, width).into_iter();
        lines.extend(text.map(|line| Line::from(line.fg(color))));
    }
    if !result.is_empty() && !lines.is_empty() {
        lines.push(Line::default());
    }
    lines.extend(result);
    if let Some(usage) = usage(assignment) {
        let usage = wrap(&format!("Usage: {usage}"), width).into_iter();
        lines.extend(usage.map(|line| Line::from(line.dark_gray())));
    }
    if lines.is_empty() {
        lines.push("There is no output.".dark_gray().into());
    }
    let first = from_newest(lines.len(), &app.details_scroll, area);
    draw_lines(frame, lines, first, area)
}

/// Shows the graph, and the selected task below it.
fn draw_graph(frame: &mut Frame<'_>, app: &App, area: Rect) -> Option<&'static str> {
    let task = app.selected_task().filter(|_| area.height >= SPLIT);
    let Some(task) = task else {
        return graph::draw_graph(frame, app, area);
    };
    let [top, line, bottom] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Percentage(40),
    ])
    .areas(area);
    let title = cut(
        &format!("{} {}", task.id.0, task.title),
        area.width as usize,
    );
    frame.render_widget(Line::from(title.bold()), line);
    let more = plan::draw_task(frame, app, task, bottom);
    graph::draw_graph(frame, app, top).or(more)
}
