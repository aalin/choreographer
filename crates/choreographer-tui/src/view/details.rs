//! The middle pane: the selected task and its work, a proposal, the graph or the log.

use super::state::{self, State};
use super::{
    cut, draw_form, draw_growing, draw_lines, draw_notes, draw_rows, form_height, from_edge, graph,
    help, model, notes, plan, progress, question_lines, review, style, usage, with_bar, wrap,
};
use crate::app::{App, Selection, View};
use crate::mouse::Target;
use crate::queue::Queue;
use crate::theme;
use choreographer_core::assignment::{Assignment, AssignmentState, Fit};
use choreographer_core::graph::Author;
use choreographer_core::protocol::LogEntry;
use jiff::{Timestamp, tz::TimeZone};
use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Stylize;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

/// Below this height, the graph gets all the space.
const SPLIT: u16 = 12;

/// Returns how to see more, if not everything fits.
pub fn draw_details(frame: &mut Frame<'_>, app: &App, area: Rect) -> Option<&'static str> {
    let form = app.form.as_ref();
    let form = form.filter(|_| app.writes_beside_details());
    let notes = notes(app);
    let height = form.map_or(notes.len() as u16, |form| {
        form_height(app, form, true, area)
    });
    let [area, bottom] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(height)]).areas(area);
    match form {
        Some(form) => draw_form(frame, app, form, true, bottom),
        None => draw_notes(frame, app, notes, bottom),
    }
    let heading = heading(
        app,
        area.width as usize,
        if area.height < 12 { 1 } else { 2 },
    );
    let tabs = tabs(app, area.width, area.height < 12);
    // In a low pane the current text matters more than all switches.
    let rows = tabs.last().map_or(1, |(place, _, _)| place.y + 1);
    let rows = if area.height < 12 { 1 } else { rows };
    let [top, place, area] = Layout::vertical([
        Constraint::Length(heading.len() as u16),
        Constraint::Length(rows),
        Constraint::Fill(1),
    ])
    .areas(area);
    frame.render_widget(Paragraph::new(heading), top);
    draw_tabs(frame, app, tabs, place);
    match app.view() {
        View::Log => draw_log(frame, app, area),
        View::Output => {
            let work = app.work()?;
            let area = progress::draw_above(frame, app, work, area);
            draw_output(frame, app, work, area)
        }
        View::Progress => {
            let work = app.work()?;
            progress::draw_progress(frame, app, work, area)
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
                let lines: Vec<_> = lines
                    .map(|line| Line::from(line.fg(theme::SECONDARY)))
                    .collect();
                draw_lines(frame, lines, 0, area)
            }
        },
        View::Graph => draw_graph(frame, app, area),
    }
}

/// What the pane is about, in at most `rows` lines.
fn heading(app: &App, width: usize, rows: usize) -> Vec<Line<'static>> {
    let state = |state: Option<State>, title: String| {
        let label = state.as_ref().map_or(String::new(), State::text);
        let color = state.map_or(theme::TEXT, |state| state.color());
        let mut lines = wrap(&format!("{label}  {title}"), width);
        if lines.len() > rows {
            let last = lines.split_off(rows - 1).concat();
            lines.push(cut(&last, width));
        }
        let mut lines = lines.into_iter();
        let first = lines.next().unwrap_or_default();
        // A very narrow pane can break the state, too.
        let title = first.strip_prefix(&label).map(ToOwned::to_owned);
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
            let found = states.find(|state| state.task == id);
            // The plan has what the task depends on now, also while a proposal is shown.
            let found = found.zip(app.plan.graph.task(id));
            let queue = Queue::new(app);
            let found = found.map(|(state, task)| state::of_task(app, &queue, task, state));
            state(found, format!("{} {title}", id.0))
        }
        Some(Selection::Work(_)) => {
            let work = app.work();
            let found = work.map(|work| state::of_work(app, work));
            state(found, work.map_or("", |work| &work.title).into())
        }
        None if rows > 1 && !app.plan.graph.tasks.is_empty() => {
            let hint = "Select a task with \u{2191} \u{2193} or a click to see its details.";
            vec![
                cut("Activity of the project", width).bold().into(),
                cut(hint, width).fg(theme::SECONDARY).into(),
            ]
        }
        None => vec![cut("Activity of the project", width).bold().into()],
    }
}

type Tab = (Rect, Target, Vec<Span<'static>>);

/// The switches between the views and the button that leads back, where they are in the pane. They
/// take a second line if they need it.
fn tabs(app: &App, width: u16, is_low: bool) -> Vec<Tab> {
    let mut tabs: Vec<Tab> = Vec::new();
    let (mut x, mut y) = (0, 0);
    let mut buttons = Vec::new();
    for view in app.views() {
        let key = (view == View::Graph).then_some("g");
        let button = style::switch(key, &format!("{view:?}"), view == app.view());
        buttons.push((Target::View(view), button));
    }
    if let Some(task) = app.way_back() {
        let button = style::action("backspace", &format!("Back to {}", task.0));
        // A low pane shows only the first line.
        let index = if is_low { 0 } else { buttons.len() };
        buttons.insert(index, (Target::Key(KeyCode::Backspace.into()), button));
    }
    for (target, button) in buttons {
        let size = style::width(&button);
        if x > 0 && x + size > width {
            (x, y) = (0, y + 1);
        }
        tabs.push((Rect::new(x, y, size, 1), target, button));
        x += size + 1;
    }
    tabs
}

fn draw_tabs(frame: &mut Frame<'_>, app: &App, tabs: Vec<Tab>, area: Rect) {
    for (place, target, button) in tabs {
        let place = place.offset(ratatui::layout::Offset {
            x: area.x.into(),
            y: area.y.into(),
        });
        let place = place.intersection(area);
        if !place.is_empty() {
            app.hits.borrow_mut().add(place, target);
            frame.render_widget(Line::from(button), place);
        }
    }
}

fn draw_log(frame: &mut Frame<'_>, app: &App, area: Rect) -> Option<&'static str> {
    let area = help::draw_start(frame, app, area);
    let entries = app.log.iter();
    let entries = entries.map(|entry| (entry.id, log_lines(entry, area.width as usize)));
    draw_growing(frame, entries.collect(), &app.details_follow, area)
}

fn log_lines(entry: &LogEntry, width: usize) -> Vec<Line<'static>> {
    let time = Timestamp::from_millisecond(entry.at).unwrap_or_default();
    let time = time.to_zoned(TimeZone::system());
    let mut time = time.strftime("%b %d %H:%M ").to_string();
    let empty = " ".repeat(time.len());
    let text = wrap(&entry.message, width.saturating_sub(time.len()));
    let text = text.into_iter().map(|line| {
        let time = std::mem::replace(&mut time, empty.clone());
        Line::from(vec![time.fg(theme::QUIET), line.into()])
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
        result.extend(question_lines(app, question, width));
    }
    if let Some(summary) = &assignment.summary {
        let color = state::of_work(app, assignment).color();
        let lines = app.markdown.format(summary, width.saturating_sub(2));
        result.extend(with_bar(lines.to_vec(), color));
    }
    if let Some(problem) = &assignment.problem {
        let lines = wrap(problem, width).into_iter();
        result.extend(lines.map(|line| Line::from(line.fg(theme::FAILED))));
    }
    let waits_for_user = assignment.state == AssignmentState::InReview;
    if let Fit::Misfit(misfit) = &*assignment.fit
        && !waits_for_user
    {
        let text = format!("It does not fit the merged work: {misfit}. Its worker adapts it.");
        let lines = wrap(&text, width).into_iter();
        result.extend(lines.map(|line| Line::from(line.fg(theme::SECONDARY))));
    }
    let start = app.activity_dropped as i64;
    let activity = (start..).zip(&app.activity).map(|(number, text)| {
        // Tools, commands and what the system says about a turn are no Markdown.
        let color = if text.starts_with("> ") {
            theme::QUIET
        } else if ["$ ", "Turn ended", "Turn failed"]
            .iter()
            .any(|start| text.starts_with(start))
        {
            theme::TEXT
        } else {
            return (number, app.markdown.format(text, width).to_vec());
        };
        let text = wrap(text, width).into_iter();
        (
            number,
            text.map(|line| Line::from(line.fg(color))).collect(),
        )
    });
    let mut entries: Vec<(i64, Vec<Line<'_>>)> = activity.collect();
    if !result.is_empty() && !entries.is_empty() {
        result.insert(0, Line::default());
    }
    if let Some(usage) = usage(app, assignment) {
        let usage = wrap(&format!("Usage: {usage}"), width).into_iter();
        result.extend(usage.map(|line| Line::from(line.fg(theme::SECONDARY))));
    }
    let model = model::of_work(assignment).map_or(Vec::new(), |model| {
        let lines = wrap(&model, width).into_iter();
        lines.map(|line| line.fg(theme::SECONDARY).into()).collect()
    });
    if entries.is_empty() && result.is_empty() {
        let mut hint = String::from(match assignment.state {
            AssignmentState::Queued => "There is no output yet, because no worker has started.",
            state if state.is_finished() => "There is no output.",
            _ => "There is no output yet. It appears here as soon as the agent does something.",
        });
        if app.views().contains(&View::Instructions) {
            hint += " Press v to read the instructions.";
        }
        let hint = wrap(&hint, width).into_iter();
        let hint = hint
            .map(|line| Line::from(line.fg(theme::SECONDARY)))
            .chain(model)
            .collect();
        return draw_lines(frame, hint, 0, area);
    }
    result.extend(model);
    entries.push((i64::MAX, result));
    draw_growing(frame, entries, &app.details_follow, area)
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
    let title = Line::from(vec![" ".into(), title.fg(theme::HEADING).bold()]);
    let title = title.bg(theme::SECTION);
    draw_rows(frame, vec![title], from_edge(line));
    let more = plan::draw_task(frame, app, task, bottom);
    graph::draw_graph(frame, app, top).or(more)
}
