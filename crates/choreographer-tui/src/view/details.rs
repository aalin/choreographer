//! The middle pane: the selected task and its work, a proposal, the graph or the log.

use super::state::{self, State};
use super::{
    approach, cut, decision, draw_form, draw_growing, draw_notes, draw_rows, draw_selectable,
    find::age, form_height, from_edge, from_top, graph, help, mark, mark_place, model, notes,
    output, plan, progress, question, question_lines, review, sentence, so_far, steer, style,
    usage, with_bar, wrap, wrap_lines,
};
use crate::app::choosing::Asked;
use crate::app::{App, Selection, View};
use crate::mouse::Target;
use crate::queue::Queue;
use crate::selection::{Region, decoration};
use crate::theme;
use choreographer_core::assignment::{Assignment, AssignmentState, Fit};
use choreographer_core::protocol::LogEntry;
use choreographer_core::search::Kind;
use jiff::{Timestamp, tz::TimeZone};
use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

/// Below this height, the graph gets all the space.
const SPLIT: u16 = 12;

/// Returns how to see more, if not everything fits.
pub fn draw_details(frame: &mut Frame<'_>, app: &App, area: Rect) -> Option<&'static str> {
    let form = app.form.as_ref();
    let form = form.filter(|_| app.writes_beside_details());
    let notes = notes(app);
    let whole = area.height;
    let area = if let Some(kept) = app.choosing() {
        question::draw_answering(frame, app, kept, form, area)
    } else {
        let height = form.map_or(notes.len() as u16, |form| {
            form_height(app, form, true, area)
        });
        let [area, bottom] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(height)]).areas(area);
        match form {
            Some(form) => draw_form(frame, app, form, true, bottom),
            None => draw_notes(frame, app, notes, bottom),
        }
        area
    };
    // The list has all of the question.
    if area.is_empty() || app.view() == View::Question && app.choosing().is_some() {
        return None;
    }
    let is_low = area.height < 12;
    let tabs = tabs(app, area.width, is_low);
    // In a low pane the current text matters more than all switches.
    let rows = tabs.last().map_or(1, |(place, _, _)| place.y + 1);
    let rows = if is_low { 1 } else { rows };
    // At least half of the pane, with its edges, is for the text.
    let text = (whole + 2).div_ceil(2);
    let most = area.height.saturating_sub(text + rows).max(3);
    let place = decision::place(app).filter(|_| app.choosing().is_none());
    let decision = place.as_ref().map(|place| {
        // From the edge of the pane to the scrollbar.
        decision::arrange(
            place,
            area.width + 2,
            most,
            area.height.saturating_sub(rows + 2),
        )
    });
    let height = decision.as_ref().map_or(0, decision::Arranged::height);
    let (heading, is_cut) = match (&decision, &place) {
        (Some(decision), Some(place)) if place.has_title() => (Vec::new(), decision.is_cut),
        _ if app.choosing().is_some() => (Vec::new(), false),
        _ => {
            let most = most.saturating_sub(height).max(1);
            heading(app, area.width.into(), most.into(), is_low)
        }
    };
    let [decision_area, top, place, area] = Layout::vertical([
        Constraint::Length(height),
        Constraint::Length(heading.len() as u16),
        Constraint::Length(rows),
        Constraint::Fill(1),
    ])
    .areas(area);
    if let Some(decision) = decision {
        let wide = from_edge(decision_area);
        let wide = Rect::new(wide.x, wide.y, wide.width + 1, wide.height);
        let wide = wide.intersection(frame.area());
        decision::draw(frame, app, &decision, wide);
    }
    frame.render_widget(Paragraph::new(heading), top);
    draw_tabs(frame, app, tabs, place);
    match app.view() {
        View::Log => draw_log(frame, app, area),
        View::Output => {
            let work = app.work()?;
            let area = progress::draw_above(frame, app, work, area);
            draw_output(frame, app, work, is_cut, area)
        }
        View::SoFar => {
            so_far::draw_so_far(frame, app, app.work()?, area);
            None
        }
        View::Progress => {
            let work = app.work()?;
            progress::draw_progress(frame, app, work, area)
        }
        View::Approach => approach::draw_approach(frame, app, app.work()?, area),
        View::Instructions => {
            let task = app.selected_task()?;
            let title = format!("{} {}", task.id.0, task.title);
            plan::draw_task(frame, app, task, is_cut.then_some(&*title), area)
        }
        View::Changes => {
            let proposal = app.shown_proposal()?;
            plan::draw_proposal(frame, app, proposal, area)
        }
        View::Question => {
            let question = app.shown_question()?;
            let asked = Asked::Planner(question.id);
            let lines = question_lines(app, asked, question, area.width as usize);
            let first = from_top(lines.len(), &app.details_scroll, area);
            draw_selectable(frame, app, Region::Details, &lines, first, area)
        }
        View::Review => match app.reviewing() {
            Some(reviewing) => {
                review::draw_review(frame, app, reviewing, area);
                None
            }
            None => {
                let text = "Reading the changes... If this takes long, press enter to try again.";
                let style = Style::new().fg(theme::SECONDARY);
                let lines = sentence::lines(app, &wrap(text, area.width as usize), style);
                sentence::add_buttons(app, &lines, area);
                draw_rows(frame, lines, area);
                None
            }
        },
        View::Graph => draw_graph(frame, app, area),
    }
}

/// What the pane is about, in at most `rows` lines, and whether that is not all of it.
fn heading(app: &App, width: usize, rows: usize, is_low: bool) -> (Vec<Line<'static>>, bool) {
    let state = |state: Option<State>, title: String| {
        let label = state.as_ref().map_or(String::new(), State::text);
        let color = state.map_or(theme::TEXT, |state| state.color());
        let mut lines = wrap(&format!("{label}  {title}"), width);
        let is_cut = lines.len() > rows;
        decision::shorten(&mut lines, rows, width);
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
        (result, is_cut)
    };
    if app.view() == View::Graph {
        let title = format!("Plan, revision {}", app.plan.revision);
        return (vec![cut(&title, width).bold().into()], false);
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
        None if !is_low && rows > 1 && !app.plan.graph.tasks.is_empty() => {
            let hint = "Select a task in the list to see its details.";
            let lines = vec![
                cut("Activity of the project", width).bold().into(),
                cut(hint, width).fg(theme::SECONDARY).into(),
            ];
            (lines, false)
        }
        None => {
            let line = cut("Activity of the project", width).bold();
            (vec![line.into()], false)
        }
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
        let button = style::switch(key, &view.name(), view == app.view());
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
    let entries = entries.map(|entry| {
        let mut lines = log_lines(entry, area.width as usize);
        let place = app.place.as_ref();
        let place = place.filter(|one| (one.kind, one.id) == (Kind::Log, entry.id));
        if let Some(place) = place {
            if place.arrive((app.clock)()) {
                app.details_follow.go_to(entry.id, 0);
            }
            if place.is_marked((app.clock)()) {
                lines.iter_mut().for_each(mark);
            }
        }
        (entry.id, lines)
    });
    draw_growing(frame, app, entries.collect(), &app.details_follow, area)
}

fn log_lines(entry: &LogEntry, width: usize) -> Vec<Line<'static>> {
    let time = Timestamp::from_millisecond(entry.at).unwrap_or_default();
    let time = time.to_zoned(TimeZone::system());
    let time = time.strftime("%b %d %H:%M ").to_string();
    let empty = " ".repeat(time.len());
    let width = width.saturating_sub(time.len());
    let mut start = time.fg(theme::QUIET);
    let text = wrap_lines(&entry.message, width, Style::new());
    let text = text.into_iter().map(|mut line| {
        let empty = decoration(empty.clone());
        line.spans.insert(0, std::mem::replace(&mut start, empty));
        line
    });
    text.collect()
}

/// What the worker did, and below it what came of it. Work without instructions has its whole title
/// here, if there is no room for it above.
fn draw_output(
    frame: &mut Frame<'_>,
    app: &App,
    assignment: &Assignment,
    is_cut: bool,
    area: Rect,
) -> Option<&'static str> {
    let width = area.width as usize;
    let secondary = Style::new().fg(theme::SECONDARY);
    let mut result = Vec::new();
    if is_cut && !app.views().contains(&View::Instructions) {
        result.extend(wrap_lines(&assignment.title, width, Style::new().bold()));
    }
    // The list shows it already.
    let question = assignment.question.as_ref();
    if let Some(question) = question.filter(|_| app.choosing().is_none()) {
        result.extend(question_lines(
            app,
            Asked::Worker(assignment.id, question.id),
            question,
            width,
        ));
    }
    let found = app.place.as_ref();
    if let Some((place, (at, text))) = found.and_then(|one| Some((one, one.text.as_ref()?))) {
        let what = match place.kind {
            Kind::Questions => "Earlier question",
            _ => "Earlier review",
        };
        let title = format!("{what}, {}", age((app.clock)() - at));
        result.push(cut(&title, width).fg(theme::HEADING).bold().into());
        let lines = app.markdown.format(text, width.saturating_sub(2));
        result.extend(with_bar(lines.to_vec(), theme::HEADING));
        result.push(Line::default());
    }
    if let Some(summary) = &assignment.summary {
        let color = state::of_work(app, assignment).color();
        let lines = app.markdown.format(summary, width.saturating_sub(2));
        result.extend(with_bar(lines.to_vec(), color));
    }
    if let Some(problem) = &assignment.problem {
        result.extend(wrap_lines(problem, width, Style::new().fg(theme::FAILED)));
    }
    let waits_for_user = assignment.state == AssignmentState::InReview;
    if let Fit::Misfit(misfit) = &*assignment.fit
        && !waits_for_user
    {
        let text = match misfit.is_alone() {
            true => format!("A check failed: {misfit}. Its worker fixes it."),
            false => format!("It does not fit the merged work: {misfit}. Its worker adapts it."),
        };
        result.extend(wrap_lines(&text, width, secondary));
    }
    let entries = app.output.log().entries();
    let messages = steer::arrange(&assignment.messages, entries);
    let has_before = !entries.is_empty() || !messages.earlier.is_empty();
    if !result.is_empty() && has_before {
        result.insert(0, Line::default());
    }
    if let Some(usage) = usage(app, assignment) {
        result.extend(wrap_lines(&format!("Usage: {usage}"), width, secondary));
    }
    let model =
        model::of_work(assignment).map_or(Vec::new(), |model| wrap_lines(&model, width, secondary));
    if entries.is_empty() && result.is_empty() && assignment.messages.is_empty() {
        let mut hint = String::from(match assignment.state {
            AssignmentState::Queued => "There is no output yet, because no worker has started.",
            state if state.is_finished() => "There is no output.",
            _ => "There is no output yet. It appears here as soon as the agent does something.",
        });
        if app.views().contains(&View::Instructions) {
            hint += " Press v until you see the instructions.";
        }
        let mut hint = sentence::lines(app, &wrap(&hint, width), secondary);
        hint.extend(model);
        sentence::add_buttons(app, &hint, area);
        draw_rows(frame, hint, area);
        return None;
    }
    result.extend(model);
    let kinds = [Kind::Questions, Kind::Reviews, Kind::Summaries];
    let is_there = found.is_some_and(|place| match place.kind {
        Kind::Reviews => place.text.is_some(),
        Kind::Questions => {
            let question = assignment.question.as_ref();
            place.text.is_some() || question.is_some_and(|question| question.id.0 == place.id)
        }
        _ => true,
    });
    if is_there && let Some(line) = mark_place(app, &mut result, &kinds) {
        app.details_follow.go_to(i64::MAX, line);
    }
    // At the end, where the newest is always visible.
    for message in &messages.unread {
        if !result.is_empty() || has_before {
            result.push(Line::default());
        }
        result.extend(steer::message(app, message, width));
    }
    output::draw(frame, app, assignment, &messages, result, area)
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
    let whole = format!("{} {}", task.id.0, task.title);
    let title = cut(&whole, area.width as usize);
    let is_cut = title != whole;
    let title = Line::from(vec![" ".into(), title.fg(theme::HEADING).bold()]);
    let title = title.bg(theme::SECTION);
    draw_rows(frame, vec![title], from_edge(line));
    let more = plan::draw_task(frame, app, task, is_cut.then_some(&*whole), bottom);
    graph::draw_graph(frame, app, top).or(more)
}
