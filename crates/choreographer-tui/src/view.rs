//! Drawing the TUI.

mod details;
mod graph;
mod help;
mod plan;
mod review;

use crate::app::{App, Confirm, Connection, View, is_with_planner};
use crate::form::{Form, Purpose};
use crate::mouse::{Area, Target};
use crate::panes::{Columns, Pane, Place};
use choreographer_core::assignment::{Assignment, AssignmentState, Question, Respondent};
use choreographer_core::project::ProjectState;
use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Paragraph};

/// Tasks and work are marked with this symbol when they are selected.
const SELECTED: &str = "\u{25b8}";

/// The activity matters more than a long list of runs.
const USAGE_RUNS: usize = 8;

/// The width of the side panes. Everything else belongs to the middle.
const TASKS_WIDTH: u16 = 30;
const PLANNER_WIDTH: u16 = 38;

const MORE: &str = " page up/down ";

pub fn draw(frame: &mut Frame<'_>, app: &App) {
    app.hits.borrow_mut().clear();
    app.panes.columns.set(Columns::of(frame.area().width));
    if app.help {
        let rows = [1, 0, 1].map(|height| match height {
            0 => Constraint::Fill(1),
            height => Constraint::Length(height),
        });
        let [header, body, footer] = Layout::vertical(rows).areas(frame.area());
        draw_header(frame, app, header);
        help::draw_help(frame, app, body);
        draw_usage(frame, app, body);
        draw_footer(frame, app, footer);
        return;
    }
    // Without the border.
    let width = frame.area().width.saturating_sub(2) as usize;
    let mut attention_targets = Vec::new();
    let mut attention_lines = Vec::new();
    for (text, target) in attention(app) {
        for line in wrap(&text, width) {
            attention_lines.push(Line::from(line));
            attention_targets.push(target);
        }
    }
    let attention_height = if attention_lines.is_empty() {
        0
    } else {
        // Two lines for the border. Long lists must not push everything else away.
        (attention_lines.len() as u16 + 2).min(frame.area().height / 2)
    };
    // With three panes, the box for messages is part of the conversation.
    let message = app
        .form
        .as_ref()
        .filter(|form| form.purpose == Purpose::Message);
    let message_height = match message {
        _ if app.panes.columns.get() == Columns::Three => 0,
        None => 1,
        Some(form) => form_height(app, form, frame.area()),
    };
    let [header, top, panes, line, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(attention_height),
        Constraint::Fill(1),
        Constraint::Length(message_height),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    draw_header(frame, app, header);
    let block = Block::bordered().title(" Needs your attention ").yellow();
    for (area, target) in block.inner(top).rows().zip(attention_targets) {
        if let Some(target) = target {
            app.hits.borrow_mut().add(area, target);
        }
    }
    frame.render_widget(Paragraph::new(attention_lines).block(block), top);
    draw_panes(frame, app, panes);
    draw_message(frame, app, line);
    draw_footer(frame, app, footer);
}

fn draw_panes(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let places = app.panes.places();
    let widths = places
        .iter()
        .map(|place| match (place.shown, app.panes.columns.get()) {
            (Pane::Tasks, Columns::Three) => Constraint::Length(TASKS_WIDTH),
            (Pane::Tasks, Columns::Two) => {
                Constraint::Length((area.width * 7 / 20).clamp(22, TASKS_WIDTH))
            }
            (Pane::Planner, Columns::Three) => Constraint::Length(PLANNER_WIDTH),
            _ => Constraint::Fill(1),
        });
    let areas = Layout::horizontal(widths).split(area);
    for (place, area) in places.iter().zip(areas.iter()) {
        let inner = draw_frame(frame, app, place, *area);
        let hint = match place.shown {
            Pane::Tasks => plan::draw_tasks(frame, app, inner),
            Pane::Details => details::draw_details(frame, app, inner),
            Pane::Planner => plan::draw_planner(frame, app, inner),
        };
        if let Some(hint) = hint {
            draw_hint(frame, *area, hint);
        }
        if place.tabs.contains(&Pane::Details) {
            draw_usage(frame, app, *area);
        }
    }
}

/// Draws the border of a pane and returns what is inside.
fn draw_frame(frame: &mut Frame<'_>, app: &App, place: &Place, area: Rect) -> Rect {
    // A form gets all keys, so its pane has the focus.
    let focused = match app.form.as_ref().map(|form| &form.purpose) {
        Some(Purpose::Message) => Pane::Planner,
        Some(_) => Pane::Details,
        None => app.panes.focused(),
    };
    let has_focus = focused == place.shown;
    let mut hits = app.hits.borrow_mut();
    hits.add_area(area, Area::Pane(place.shown));
    let mut title = Line::default();
    for pane in &place.tabs {
        let name = format!("{} {pane:?}", pane.number());
        let is_shown = *pane == place.shown;
        let name = if is_shown && place.tabs.len() > 1 {
            format!("[{name}]")
        } else {
            format!(" {name} ")
        };
        let x = area.x + 1 + title.width() as u16;
        let tab = Rect::new(x, area.y, name.len() as u16, 1);
        hits.add(tab.intersection(area), Target::Pane(*pane));
        title.push_span(match (is_shown, has_focus) {
            (true, true) => name.bold().reversed(),
            (true, false) => name.bold(),
            _ => name.dark_gray(),
        });
    }
    let border = if has_focus {
        BorderType::Thick
    } else {
        BorderType::Plain
    };
    let block = Block::bordered().border_type(border).title(title);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    inner
}

/// Shows how to see the rest of a pane, on its lower border.
fn draw_hint(frame: &mut Frame<'_>, area: Rect, hint: &str) {
    let width = hint.len() as u16;
    if area.height >= 2 && area.width >= width + 2 {
        let place = Rect::new(area.x + 1, area.bottom() - 1, width, 1);
        frame.render_widget(Line::from(hint.dark_gray()), place);
    }
}

/// Shows what the whole project used, on the lower border of the middle pane, where it takes no
/// space from anything else.
fn draw_usage(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let Some(usage) = app.project.as_ref().map(|project| project.usage) else {
        return;
    };
    if usage.total.is_empty() {
        return;
    }
    let mut text = format!(" usage {} ", usage.total);
    if !usage.planner.is_empty() {
        text = format!(" usage {}, planner {} ", usage.total, usage.planner);
    }
    let width = text.len() as u16;
    // The left side can show how to scroll.
    if area.height < 2 || area.width < width + MORE.len() as u16 + 3 {
        return;
    }
    let place = Rect::new(area.right() - width - 1, area.bottom() - 1, width, 1);
    frame.render_widget(Line::from(text.dark_gray()), place);
}

/// Where a text starts when its end is shown, except for what the user scrolled back. This also
/// limits how far one can scroll.
fn from_newest(lines: usize, scroll: &std::cell::Cell<usize>, area: Rect) -> usize {
    let hidden = lines.saturating_sub(area.height as usize);
    scroll.set(scroll.get().min(hidden));
    hidden - scroll.get()
}

/// The same for a text that is read from its start.
fn from_top(lines: usize, scroll: &std::cell::Cell<usize>, area: Rect) -> usize {
    let hidden = lines.saturating_sub(area.height as usize);
    scroll.set(scroll.get().min(hidden));
    scroll.get()
}

/// Draws the lines from `first` on, and returns a hint if there are more than fit.
fn draw_lines(
    frame: &mut Frame<'_>,
    mut lines: Vec<Line<'_>>,
    first: usize,
    area: Rect,
) -> Option<&'static str> {
    let has_more = lines.len() > area.height as usize;
    frame.render_widget(Paragraph::new(lines.split_off(first)), area);
    has_more.then_some(MORE)
}

fn assignment_state(assignment: &Assignment) -> (&'static str, Color) {
    match assignment.state {
        AssignmentState::NeedsInput if is_with_planner(assignment) => ("asks planner", Color::Cyan),
        AssignmentState::Queued => ("waiting", Color::DarkGray),
        AssignmentState::Running => ("working", Color::Cyan),
        AssignmentState::NeedsInput => ("needs answer", Color::Yellow),
        AssignmentState::Reviewing => ("agent review", Color::Cyan),
        AssignmentState::InReview => ("to review", Color::Yellow),
        AssignmentState::Approved => ("merging", Color::Magenta),
        AssignmentState::Done => ("done", Color::Green),
        AssignmentState::Failed => ("failed", Color::Red),
        AssignmentState::Cancelled => ("cancelled", Color::DarkGray),
    }
}

/// What the runs of an assignment used, once one has ended.
fn usage(assignment: &Assignment) -> Option<String> {
    if assignment.usage.is_empty() {
        return None;
    }
    let hidden = assignment.runs.len().saturating_sub(USAGE_RUNS);
    let runs = assignment.runs[hidden..].iter().map(ToString::to_string);
    let mut runs: Vec<_> = runs.collect();
    if hidden > 0 {
        runs.insert(0, format!("{hidden} earlier"));
    }
    Some(format!("{} ({})", assignment.usage, runs.join(", ")))
}

fn question_lines(question: &Question, width: usize) -> Vec<Line<'static>> {
    let mut lines = wrap(&question.question, width);
    for (index, option) in question.options.iter().enumerate() {
        lines.extend(wrap(&format!("  {} {option}", index + 1), width));
    }
    if let Some(recommendation) = &question.recommendation {
        let text = format!("The planner recommends: {recommendation}");
        lines.extend(wrap(&text, width));
    }
    let color = match question.waits_for {
        Respondent::User => Color::Yellow,
        Respondent::Planner => {
            let text = "The planner looks at this first, but you can answer too.";
            lines.extend(wrap(text, width));
            Color::Cyan
        }
    };
    let lines = lines.into_iter();
    lines.map(|line| line.fg(color).into()).collect()
}

fn form_title(form: &Form) -> String {
    match &form.purpose {
        Purpose::Message => " Write to the planner ".into(),
        Purpose::Comment { .. } => " Your comment, or nothing to remove it ".into(),
        Purpose::Changes { .. } => " What has to change? Your comments are sent too ".into(),
        Purpose::Rejection { .. } => " Why not? The planner reads your comment ".into(),
        Purpose::Title => " New task: title ".into(),
        Purpose::Description { title } => format!(" {title}: what has to be done? "),
        Purpose::Answer { .. } => " Your answer, or the number of an option ".into(),
    }
}

fn form_lines(app: &App, form: &Form, width: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    if let Purpose::Answer { assignment } = &form.purpose {
        let asking = app.assignments.iter().find(|a| a.id == *assignment);
        if let Some(question) = asking.and_then(|a| a.question.as_ref()) {
            lines = question_lines(question, width);
            lines.push(Line::default());
        }
    }
    // The block at the end shows where text appears.
    let text = wrap(&format!("{}\u{2588}", form.text), width);
    lines.extend(text.into_iter().map(Line::from));
    lines
}

/// How much of an area a form needs. What it is about stays visible, if there is room.
fn form_height(app: &App, form: &Form, area: Rect) -> u16 {
    let width = area.width.saturating_sub(2) as usize;
    let lines = form_lines(app, form, width).len() as u16;
    let most = match form.purpose {
        // It repeats the question, which is all that is needed to answer. The other two lines
        // say which task it is about.
        Purpose::Answer { .. } => area.height.saturating_sub(2),
        _ => area.height * 2 / 5,
    };
    lines.saturating_add(2).min(most.max(3)).min(area.height)
}

fn draw_form(frame: &mut Frame<'_>, app: &App, form: &Form, area: Rect) {
    let block = Block::bordered().title(form_title(form));
    let inner = block.inner(area);
    let mut lines = form_lines(app, form, inner.width as usize);
    let first = lines.len().saturating_sub(inner.height as usize);
    frame.render_widget(Paragraph::new(lines.split_off(first)).block(block), area);
}

/// The place for messages to the planner: a line, or a box if there is room.
fn draw_message(frame: &mut Frame<'_>, app: &App, area: Rect) {
    if let Some(form) = &app.form
        && form.purpose == Purpose::Message
    {
        return draw_form(frame, app, form, area);
    }
    let key = KeyCode::Char('m').into();
    app.hits.borrow_mut().add(area, Target::Key(key));
    let block = if area.height >= 3 {
        Block::bordered()
    } else {
        Block::new()
    };
    let text = Line::from(vec![
        " m ".cyan().bold(),
        "Write to the planner\u{2026}".dark_gray(),
    ]);
    frame.render_widget(Paragraph::new(text).block(block), area);
}

/// Breaks text into lines of at most `width` columns, between words if possible.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let columns = |text: &str| Span::raw(text).width();
    let mut lines = Vec::new();
    for line in text.replace('\t', "    ").lines() {
        let mut current = String::new();
        for word in line.split_inclusive(' ') {
            if !current.is_empty() && columns(&current) + columns(word.trim_end()) > width {
                lines.push(std::mem::take(&mut current));
            }
            for character in word.chars() {
                // Only a word that is longer than a whole line gets here with a full line.
                if columns(&current) >= width.max(1) && character != ' ' {
                    lines.push(std::mem::take(&mut current));
                }
                current.push(character);
            }
        }
        lines.push(current);
    }
    lines
}

/// Cuts a text that has more than `width` columns.
fn cut(text: &str, width: usize) -> String {
    let columns = |text: &str| Span::raw(text).width();
    let mut text = text.replace(char::is_control, " ");
    if columns(&text) > width {
        while !text.is_empty() && columns(&text) >= width {
            text.pop();
        }
        if width > 0 {
            text.push('\u{2026}');
        }
    }
    text
}

fn draw_header(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let mut state = Vec::new();
    if let Some(project) = &app.project {
        let color = match project.state {
            ProjectState::Active => Color::Green,
            ProjectState::Draining | ProjectState::Paused => Color::Yellow,
            ProjectState::Idle | ProjectState::Stopped => Color::DarkGray,
        };
        // The state is out of date without a connection.
        if app.connection == Connection::Connected {
            state.push(Span::styled(
                format!(" {} ", project.state),
                Style::new().fg(color),
            ));
            state.push(format!(" {} of {} workers", project.runs, project.max_workers).into());
            if project.planning {
                state.push("  planner working".cyan());
            }
        }
    }
    match app.connection {
        Connection::Connected => {}
        Connection::Reconnecting => state.push(" connecting to the daemon... ".yellow()),
        Connection::DaemonStopped => state.push(" the daemon was stopped ".red()),
    }
    let mut spans = vec![" choreographer ".bold()];
    if let Some(project) = &app.project {
        // The end of a long path says more than its start.
        let used: usize = spans.iter().chain(&state).map(Span::width).sum();
        let room = (area.width as usize).saturating_sub(used + 2);
        let path = project.path.display().to_string();
        let mut shown: String = path.replace(char::is_control, " ");
        while Span::raw(&shown).width() > room && !shown.is_empty() {
            let rest = shown.chars().skip_while(|c| *c == '\u{2026}').skip(1);
            let rest: String = rest.collect();
            shown = if rest.is_empty() {
                rest
            } else {
                format!("\u{2026}{rest}")
            };
        }
        spans.push(format!(" {shown} ").into());
    }
    spans.extend(state);
    frame.render_widget(Line::from(spans), area);
}

/// What the user has to know or decide before work can go on, and what a click on it does.
fn attention(app: &App) -> Vec<(String, Option<Target>)> {
    let mut lines = Vec::new();
    let problem = app.project.as_ref().and_then(|p| p.problem.as_ref());
    if let Some(problem) = problem {
        lines.extend(problem.lines().map(|line| (line.to_owned(), None)));
    }
    for (index, (text, target)) in app.decisions().into_iter().enumerate() {
        let start = if index == 0 { "Press o to" } else { "Then" };
        lines.push((format!("{start} {text}"), Some(target)));
    }
    if !app.untrusted().is_empty() {
        // Not for the mouse, because a click by mistake must not allow commands.
        let text = "choreographer.toml wants to run these commands. Press t to allow them.";
        lines.push((text.into(), None));
        let commands = app.untrusted().iter();
        lines.extend(commands.map(|command| (format!("  {command}"), None)));
    }
    lines
}

/// A key with what it does, such as `("a", "accept")`.
type Hint = (&'static str, &'static str);

/// The key that a click on a hint presses. Hints for several keys have none.
fn key(name: &str) -> Option<KeyEvent> {
    let mut characters = name.chars();
    if let (Some(character), None) = (characters.next(), characters.next()) {
        return Some(KeyCode::Char(character).into());
    }
    match name {
        "enter" => Some(KeyCode::Enter.into()),
        "alt+enter" => Some(KeyEvent::new(KeyCode::Enter, KeyModifiers::ALT)),
        "esc" => Some(KeyCode::Esc.into()),
        "tab" => Some(KeyCode::Tab.into()),
        _ => None,
    }
}

/// Shows a message and the keys that can be used. The keys are buttons, too.
fn draw_footer(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let (message, hints) = footer(app);
    let mut line = Line::default();
    if let Some(message) = message {
        line.push_span(message);
    }
    // The help explains all other keys, so it is always there.
    let has_help = app.form.is_none() && app.confirming.is_none() && !app.help;
    let help_width = if has_help { 8 } else { 0 };
    let [left, right] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(help_width)]).areas(area);
    for (name, text) in hints {
        let hint = [
            Span::raw(" "),
            name.cyan().bold(),
            format!(" {text} ").dark_gray(),
        ];
        let width: usize = hint.iter().map(Span::width).sum();
        let start = line.width();
        // Half a hint is worse than none.
        if start + width > left.width as usize {
            break;
        }
        if let Some(key) = key(name) {
            let button = Rect::new(left.x + start as u16, left.y, width as u16, 1);
            app.hits.borrow_mut().add(button, Target::Key(key));
        }
        line.spans.extend(hint);
    }
    frame.render_widget(line, left);
    if has_help {
        let help = Line::from(vec![" ".into(), "?".cyan().bold(), " help".dark_gray()]);
        frame.render_widget(help, right);
        let key = KeyCode::Char('?').into();
        app.hits.borrow_mut().add(right, Target::Key(key));
    }
}

fn footer(app: &App) -> (Option<Span<'static>>, Vec<Hint>) {
    if let Some(confirm) = &app.confirming {
        let question = match confirm {
            Confirm::Stop if app.has_comments() => {
                " Stop all work, leave, and drop your comments?".red()
            }
            Confirm::Stop => " Stop all work in this project and leave?".red(),
            Confirm::Quit => " Leave and drop your comments on finished work?".red(),
            Confirm::Cancel(id) => {
                format!(" Cancel {}? Its branch is kept.", cut(&app.name(*id), 40)).red()
            }
            Confirm::Accept(id, _) => format!(" Accept proposal {}?", id.0).yellow(),
            Confirm::Approve(id, _) => {
                let failed = app.reviews.get(id).map_or(0, |r| r.failed_checks());
                let name = cut(&app.name(*id), 30);
                if failed == 0 {
                    format!(" Approve and merge {name}?").yellow()
                } else {
                    format!(" Approve and merge {name} although checks failed?").red()
                }
            }
            Confirm::LeaveReview(_) => " Leave the review and drop your comments?".red(),
        };
        return (Some(question), vec![("y", "yes"), ("n", "no")]);
    }
    if let Some(notice) = &app.notice {
        return (Some(format!(" {notice}").red()), Vec::new());
    }
    if app.stop_request.is_some() {
        return (Some(" Stopping...".yellow()), Vec::new());
    }
    (None, hints(app))
}

fn hints(app: &App) -> Vec<Hint> {
    if let Some(form) = &app.form {
        return match form.purpose {
            Purpose::Title => vec![("enter", "continue"), ("esc", "discard")],
            _ => vec![
                ("enter", "send"),
                ("alt+enter", "new line"),
                ("esc", "discard"),
            ],
        };
    }
    if app.help {
        return vec![("esc", "close the help"), ("\u{2191}\u{2193}", "scroll")];
    }
    let mut hints = Vec::new();
    if app.connection == Connection::DaemonStopped {
        hints.push(("r", "start the daemon"));
    }
    if app.panes.is_visible(Pane::Details) {
        hints.extend(decision_hints(app));
        hints.extend(view_hints(app));
    } else if app.panes.focused() == Pane::Tasks && app.selection.is_some() {
        hints.push(("enter", "details"));
    }
    hints.push(("q", "leave"));
    if app.connection == Connection::Connected {
        if app.panes.columns.get() == Columns::Three {
            hints.push(("m", "write to planner"));
        }
        hints.push(("n", "new task"));
        hints.push(match app.is_running() {
            true => ("p", "pause"),
            false => ("p", "resume"),
        });
    }
    hints.push(("tab", "next pane"));
    if app.connection == Connection::Connected {
        hints.push(("S", "stop"));
    }
    hints
}

/// The keys that decide about what the middle pane shows.
fn decision_hints(app: &App) -> Vec<Hint> {
    if let Some(proposal) = app.shown_proposal() {
        let mut hints = vec![("x", "reject"), ("esc", "put aside")];
        if proposal.result.is_ok() {
            hints.insert(0, ("a", "accept"));
        }
        return hints;
    }
    if app.reviewing().is_some() {
        return vec![
            ("a", "approve"),
            ("r", "request changes"),
            ("c", "comment"),
            ("[ ]", "file"),
            ("esc", "back"),
        ];
    }
    let work = app.work().map(|work| work.state);
    match (app.view(), work) {
        (View::Log, _) => Vec::new(),
        (View::Graph, _) if app.selected_task().is_some() => vec![("enter", "details")],
        (View::Graph | View::Changes | View::Review, _) => vec![("esc", "back")],
        (View::Output | View::Instructions, work) => {
            let mut hints = match work {
                Some(AssignmentState::NeedsInput) => vec![("a", "answer"), ("c", "cancel")],
                Some(AssignmentState::InReview) => vec![("enter", "review"), ("c", "reject")],
                Some(AssignmentState::Failed) => vec![("r", "retry"), ("c", "cancel")],
                Some(
                    AssignmentState::Queued
                    | AssignmentState::Running
                    | AssignmentState::Reviewing
                    | AssignmentState::Approved,
                ) => vec![("c", "cancel")],
                Some(AssignmentState::Done | AssignmentState::Cancelled) | None => Vec::new(),
            };
            hints.push(("esc", "close"));
            hints
        }
    }
}

fn view_hints(app: &App) -> Vec<Hint> {
    let views = app.views();
    let mut hints = Vec::new();
    if views.contains(&View::Graph) {
        hints.push(match app.view() {
            View::Graph => ("g", "details"),
            _ => ("g", "graph"),
        });
    }
    if views.len() > 2 {
        hints.push(("v", "next view"));
    }
    hints
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{
        assignment, choose, entry, event, opened, planned_work, press, propose, proposing,
        reviewing, says, working,
    };
    use crate::app::{Action, Message, Selection};
    use choreographer_core::assignment::AssignmentId;
    use choreographer_core::graph::TaskId;
    use choreographer_core::protocol::{Command, Event, ServerMessage, Speaker, TaskState};
    use choreographer_core::usage::{Cost, RunKind, RunUsage, Usage};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

    fn screen(app: &App) -> String {
        sized(app, 90, 16)
    }

    #[test]
    fn shows_state_activity_and_keys() {
        let screen = screen(&opened(ProjectState::Active, &[]));
        for text in [
            "/work/demo",
            "active",
            "0 of 3 workers",
            "Added /work/demo",
            "p pause",
        ] {
            assert!(screen.contains(text), "{text} is missing in\n{screen}");
        }
        assert!(!screen.contains("Needs your attention"));
    }

    #[test]
    fn shows_work_with_its_question() {
        let mut asking = assignment(2, AssignmentState::NeedsInput);
        asking.question = Some(Question {
            question: "Which one?".into(),
            options: vec!["left".into(), "right".into()],
            waits_for: Respondent::User,
            recommendation: Some("right, it is shorter".into()),
        });
        let mut app = working(vec![assignment(1, AssignmentState::Done), asking]);
        app.activity = vec!["> Bash: ls".into()];
        let mut terminal = Terminal::new(TestBackend::new(90, 20)).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        let screen = terminal.backend().to_string();
        for text in [
            "done",
            "Task 1",
            "needs answer",
            "> Bash: ls",
            "Which one?",
            "2 right",
            "The planner recommends: right, it is shorter",
            "a answer",
        ] {
            assert!(screen.contains(text), "{text} is missing in\n{screen}");
        }
    }

    fn sized(app: &App, width: u16, height: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| draw(frame, app)).unwrap();
        terminal.backend().to_string()
    }

    /// Work that was cut off once, and a planner.
    fn used() -> App {
        let mut work = assignment(1, AssignmentState::Done);
        work.runs = [
            (RunKind::Work, Cost::Unknown),
            (RunKind::Work, Cost::Reported { micro_usd: 500_000 }),
            (RunKind::Review, Cost::Reported { micro_usd: 200_000 }),
            (RunKind::Merge, Cost::NoAgent),
        ]
        .map(|(kind, cost)| RunUsage { kind, cost })
        .to_vec();
        work.runs.iter().for_each(|run| work.usage.add(run.cost));
        let mut app = working(vec![work]);
        let usage = &mut app.project.as_mut().unwrap().usage;
        let amount = |micro_usd, is_minimum| Usage {
            micro_usd,
            is_minimum,
        };
        usage.total = amount(12_700_000, true);
        usage.planner = amount(3_000_000, false);
        app
    }

    #[test]
    fn selected_work_shows_its_usage_and_single_runs() {
        let mut app = used();
        app.activity = vec!["some text".into()];
        let line = "Usage: $0.70+ (work unknown, work $0.50, review $0.20, merge)";
        let shown = sized(&app, 100, 12);
        assert!(shown.contains(line), "{shown}");
        assert!(shown.contains("some text"), "{shown}");

        let runs = &mut app.assignments[0].runs;
        *runs = vec![runs[1]; USAGE_RUNS + 3];
        let shown = sized(&app, 80, 12);
        assert!(shown.contains("(3 earlier, work $0.50,"), "{shown}");

        app.assignments[0] = assignment(1, AssignmentState::Running);
        assert!(!sized(&app, 80, 12).contains("Usage:"));
    }

    #[test]
    fn a_task_shows_the_usage_of_its_work() {
        let mut app = used();
        app.plan = proposing().plan;
        app.plan.proposals.clear();
        app.plan.states[0].assignment = Some(AssignmentId(1));
        choose(&mut app, AssignmentId(1));
        app.update(Message::Key(KeyCode::Char('v').into()));
        let shown = sized(&app, 80, 14);
        assert!(shown.contains("[Instructions]"), "{shown}");
        assert!(shown.contains("Usage: $0.70+"), "{shown}");
        app.assignments.clear();
        assert!(!sized(&app, 80, 14).contains("Usage:"));
    }

    #[test]
    fn the_usage_of_the_project_is_always_visible_and_hides_nothing() {
        let mut app = used();
        app.plan = proposing().plan;
        for width in [200, 120, 80, 50] {
            for key in ['1', '2', '3', '>', '?'] {
                press(&mut app, key);
                let shown = sized(&app, width, 14);
                assert!(shown.contains(" usage $12.70+, planner $3.00 "), "{shown}");
                assert!(shown.contains("0 of 3 workers"), "{shown}");
            }
            press(&mut app, '?');
            app.panes = Default::default();
        }
        // It does not fit next to how to scroll.
        assert!(!sized(&app, 40, 12).contains("usage $12.70"));
        let unused = opened(ProjectState::Active, &[]);
        assert!(!sized(&unused, 80, 12).contains("usage"));
    }

    #[test]
    fn a_question_with_the_planner_does_not_wait_for_the_user_but_can_be_answered() {
        for (waits_for, waits) in [(Respondent::Planner, false), (Respondent::User, true)] {
            let mut asking = assignment(1, AssignmentState::NeedsInput);
            asking.question = Some(Question {
                question: "Which one?".into(),
                options: Vec::new(),
                waits_for,
                recommendation: None,
            });
            let mut app = working(vec![asking]);
            let shown = screen(&app);
            assert!(shown.contains("a answer"), "{shown}");
            assert_eq!(shown.contains("needs answer"), waits, "{shown}");
            assert_eq!(shown.contains("asks planner"), !waits, "{shown}");
            let asks = shown.contains("answer a worker's question: \"Task 1\"");
            assert_eq!(asks, waits, "{shown}");
            app.update(Message::Key(KeyCode::Char('o').into()));
            assert_eq!(app.form.is_some(), waits);
        }
    }

    #[test]
    fn a_review_shows_checks_the_diff_and_comments() {
        let mut app = reviewing();
        let shown = screen(&app);
        assert!(
            shown.contains("failed: make test") && shown.contains("it broke"),
            "{shown}"
        );
        app.update(Message::Key(KeyCode::Char(']').into()));
        app.update(Message::Key(KeyCode::Char('c').into()));
        app.update(Message::Paste("Split this".into()));
        app.update(Message::Key(KeyCode::Enter.into()));
        assert!(screen(&app).contains("Split this"));
        app.update(Message::Key(KeyCode::PageDown.into()));
        let shown = screen(&app);
        assert!(shown.contains("11 + -- new"), "{shown}");
    }

    #[test]
    fn a_proposal_is_announced_and_shown_as_differences() {
        let mut app = planned_work(&[AssignmentState::Running]);
        press(&mut app, 'j');
        propose(&mut app, 7);
        let shown = screen(&app);
        assert!(shown.contains("Press o to decide"), "{shown}");
        assert!(!shown.contains("+ 2 Extra"), "{shown}");

        let mut app = proposing();
        let shown = screen(&app);
        assert!(
            !shown.contains("Press o to decide"),
            "it is shown:\n{shown}"
        );
        for text in [
            "by the planner",
            "It is needed",
            "+ 2 Extra",
            "About Extra",
            "a accept",
        ] {
            assert!(shown.contains(text), "{text} is missing in\n{shown}");
        }
        // The list of tasks shows it once.
        let count = shown.matches("Base").count();
        assert_eq!(count, 1, "unchanged tasks are left out:\n{shown}");
        app.update(Message::Key(KeyCode::Esc.into()));
        assert!(screen(&app).contains("Press o to decide"));
        press(&mut app, 'j');
        assert!(screen(&app).contains("open  1 Base"));
        press(&mut app, 'g');
        assert!(screen(&app).contains("revision 4"));
    }

    #[test]
    fn the_conversation_can_be_scrolled_back() {
        let mut app = opened(ProjectState::Active, &[]);
        for id in 1..=30 {
            says(&mut app, id, Speaker::Planner, &format!("Message {id}."));
        }
        app.update(Message::Key(KeyCode::BackTab.into()));
        assert_eq!(app.panes.focused(), Pane::Planner);
        assert!(screen(&app).contains("Message 30."));
        for _ in 0..50 {
            app.update(Message::Key(KeyCode::PageUp.into()));
        }
        assert!(screen(&app).contains("Message 1."));
        app.update(Message::Key(KeyCode::PageDown.into()));
        assert!(
            !screen(&app).contains("Message 1."),
            "one page back is enough"
        );
    }

    /// Clicks in the middle of a text on the screen.
    fn click(app: &mut App, text: &str) -> Vec<Action> {
        mouse(app, text, MouseEventKind::Down(MouseButton::Left))
    }

    fn mouse(app: &mut App, text: &str, kind: MouseEventKind) -> Vec<Action> {
        let mut terminal = Terminal::new(TestBackend::new(90, 24)).unwrap();
        terminal.draw(|frame| draw(frame, app)).unwrap();
        let buffer = terminal.backend().buffer();
        let rows = buffer.content.chunks(90).enumerate();
        let found = rows.into_iter().find_map(|(row, cells)| {
            let line: String = cells.iter().map(ratatui::buffer::Cell::symbol).collect();
            let start = line.find(text)?;
            let column = line[..start].chars().count() + text.chars().count() / 2;
            Some((column as u16, row as u16))
        });
        let shown = terminal.backend().to_string();
        let (column, row) = found.unwrap_or_else(|| panic!("{text} is missing in\n{shown}"));
        app.update(Message::Mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        }))
    }

    /// A plan with these dependencies, shown as a graph.
    fn planned(needs: &[&[i64]]) -> App {
        let mut app = proposing();
        let mut plan = app.plan.clone();
        let state = plan.states[0].clone();
        plan.proposals.clear();
        plan.graph = crate::graph::tests::graph(needs);
        let ids = plan.graph.tasks.iter().map(|task| task.id);
        plan.states = ids.map(|task| TaskState { task, ..state }).collect();
        event(&mut app, Event::PlanChanged { plan });
        press(&mut app, 'g');
        app
    }

    #[test]
    fn tabs_and_keys_are_buttons() {
        let mut app = working(vec![assignment(1, AssignmentState::Running)]);
        click(&mut app, "3 Planner");
        assert_eq!(app.panes.focused(), Pane::Planner);
        click(&mut app, "2 Details");
        assert_eq!(app.panes.focused(), Pane::Details);
        click(&mut app, "c cancel");
        click(&mut app, "n no");
        assert_eq!(app.confirming, None);
        click(&mut app, "c cancel");
        let cancel = Command::Cancel {
            assignment: AssignmentId(1),
        };
        assert_eq!(click(&mut app, "y yes"), [Action::Send(cancel)]);

        let mut app = planned_work(&[AssignmentState::Running]);
        press(&mut app, 'j');
        for view in [View::Instructions, View::Graph, View::Output] {
            click(&mut app, &format!(" {view:?} "));
            assert_eq!(app.view(), view);
        }
    }

    #[test]
    fn a_click_focuses_the_pane() {
        let mut app = opened(ProjectState::Active, &[]);
        press(&mut app, 'g');
        sized(&app, 120, 30);
        for (column, pane) in [(60, Pane::Details), (100, Pane::Planner), (5, Pane::Tasks)] {
            app.update(Message::Mouse(MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column,
                row: 15,
                modifiers: KeyModifiers::NONE,
            }));
            assert_eq!(app.panes.focused(), pane);
            let shown = sized(&app, 120, 30);
            assert_eq!(shown.matches('\u{250f}').count(), 1, "{shown}");
        }
        click(&mut app, "m Write to the planner");
        assert_eq!(app.form.map(|form| form.purpose), Some(Purpose::Message));
    }

    #[test]
    fn a_click_selects_work_and_another_one_opens_it() {
        let states = [AssignmentState::NeedsInput, AssignmentState::Running];
        let other = (11..).zip(states).map(|(id, state)| assignment(id, state));
        let apps = [
            (planned_work(&states), "1 NeedsInput"),
            (working(other.collect()), "Task 11"),
        ];
        for (mut app, title) in apps {
            let id = AssignmentId(11);
            let follow = Command::Activity { assignment: id };
            let actions = click(&mut app, &format!("  {title}"));
            assert_eq!(actions, [Action::Send(follow)]);
            assert_eq!(app.form, None);
            // The mark is only in the list of tasks.
            assert_eq!(click(&mut app, &format!("{SELECTED} {title}")), []);
            let purpose = app.form.map(|form| form.purpose);
            assert_eq!(purpose, Some(Purpose::Answer { assignment: id }));
        }
    }

    #[test]
    fn what_needs_attention_can_be_opened_from_anywhere() {
        let states = [AssignmentState::NeedsInput, AssignmentState::Running];
        for by_mouse in [true, false] {
            let mut app = planned_work(&states);
            app.panes.columns.set(Columns::Two);
            press(&mut app, '3');
            if by_mouse {
                click(&mut app, "Press o to answer");
            } else {
                press(&mut app, 'o');
            }
            assert_eq!(app.panes.focused(), Pane::Details);
            assert_eq!(app.selection, Some(Selection::Task(TaskId(1))));
            let purpose = app.form.map(|form| form.purpose);
            let assignment = AssignmentId(11);
            assert_eq!(purpose, Some(Purpose::Answer { assignment }));
        }
    }

    #[test]
    fn a_proposal_can_be_opened_during_a_review() {
        let mut app = reviewing();
        propose(&mut app, 7);
        assert!(app.reviewing().is_some());
        assert!(screen(&app).contains("Press o to decide"));
        press(&mut app, 'o');
        assert!(app.shown_proposal().is_some());
        assert_eq!(app.reviews.len(), 1, "the review is still there");
        app.update(Message::Key(KeyCode::Esc.into()));
        assert!(app.reviewing().is_some());
    }

    #[test]
    fn a_click_does_not_lose_or_change_text() {
        let mut app = working(vec![assignment(1, AssignmentState::Running)]);
        propose(&mut app, 7);
        press(&mut app, 'n');
        app.update(Message::Paste("Title".into()));
        click(&mut app, "3 Planner");
        click(&mut app, "Press o to decide");
        assert_eq!(app.panes.focused(), Pane::Tasks);
        assert!(app.shown_proposal().is_none());
        assert_eq!(app.form.as_ref().unwrap().text, "Title");
        click(&mut app, "esc discard");
        assert_eq!(app.form, None);
    }

    #[test]
    fn a_click_never_allows_commands() {
        let mut app = opened(ProjectState::Active, &["setup: a"]);
        assert_eq!(click(&mut app, "Press t to allow"), []);
    }

    #[test]
    fn a_line_of_a_review_stays_in_place_when_it_is_clicked() {
        let mut app = reviewing();
        click(&mut app, "11 + -- new");
        assert!(app.form.is_none());
        let cursor = app.reviewing().unwrap().cursor;
        click(&mut app, "11 + -- new");
        let purpose = app.form.map(|form| form.purpose);
        assert_eq!(
            purpose,
            Some(Purpose::Comment {
                assignment: AssignmentId(1),
                row: cursor
            })
        );
    }

    #[test]
    fn the_wheel_scrolls_what_is_under_it() {
        let mut app = opened(ProjectState::Active, &[]);
        for id in 1..=30 {
            says(&mut app, id, Speaker::Planner, &format!("Message {id}."));
        }
        press(&mut app, '3');
        press(&mut app, '1');
        mouse(&mut app, "Message 29.", MouseEventKind::ScrollUp);
        mouse(&mut app, "Message 29.", MouseEventKind::ScrollUp);
        assert!(!screen(&app).contains("Message 30."));
    }

    #[test]
    fn the_plan_is_drawn_as_a_graph() {
        let mut app = planned(&[&[], &[1], &[1], &[2, 3]]);
        let shown = sized(&app, 160, 18);
        for text in [
            "\u{256d} 1 open \u{2500}",
            "\u{2502} Task 1 ",
            "\u{2502}\u{2500}\u{252c}\u{2500}\u{2500}\u{25b6}\u{2502} Task 2",
            "\u{2570}\u{2500}\u{2500}\u{25b6}\u{2502} Task 3",
        ] {
            assert!(shown.contains(text), "{text} is missing in\n{shown}");
        }

        press(&mut app, '<');
        click(&mut app, "Task 2");
        assert_eq!(app.selected_id(), Some(TaskId(2)));
        assert!(sized(&app, 90, 24).contains("Needs"));
        app.update(Message::Key(KeyCode::Right.into()));
        assert_eq!(app.selected_id(), Some(TaskId(4)));
        assert!(screen(&app).contains("4 open"), "it is moved into view");
    }

    #[test]
    fn a_task_shows_its_paths_and_what_holds_it_back() {
        let mut app = planned(&[&[], &[]]);
        app.plan.graph.tasks[1].paths = ["src/app".into()].into();
        app.plan.states[1].held_back_by = Some(TaskId(1));
        app.selection = Some(Selection::Task(TaskId(2)));
        press(&mut app, 'g');
        assert_eq!(app.view(), View::Instructions);
        let shown = sized(&app, 90, 40);
        for text in ["Waits for", "1 Task 1", "Likely changes", "src/app"] {
            assert!(shown.contains(text), "{text} is missing in\n{shown}");
        }
    }

    #[test]
    fn a_graph_can_be_dragged() {
        let mut app = planned(&[&[], &[1], &[2], &[3]]);
        screen(&app);
        press(&mut app, '<');
        assert!(!screen(&app).contains("Task 4"));
        for _ in 0..3 {
            let drag = |kind, column| MouseEvent {
                kind,
                column,
                row: 5,
                modifiers: KeyModifiers::NONE,
            };
            let button = MouseButton::Left;
            app.update(Message::Mouse(drag(MouseEventKind::Down(button), 80)));
            app.update(Message::Mouse(drag(MouseEventKind::Drag(button), 20)));
            screen(&app);
        }
        assert!(screen(&app).contains("Task 4"));
        assert!(!screen(&app).contains("Task 1 "));
    }

    #[test]
    fn a_proposal_can_be_shown_as_a_graph() {
        let mut app = proposing();
        click(&mut app, "g graph");
        let shown = screen(&app);
        assert!(
            shown.contains("1 open") && shown.contains("2 new"),
            "{shown}"
        );
        assert!(shown.contains("a accept"), "{shown}");
    }

    #[test]
    fn a_new_user_is_told_what_to_do() {
        let mut app = opened(ProjectState::Active, &[]);
        assert!(sized(&app, 90, 24).contains("\u{25b8} 1 Press m and tell"));
        app.update(Message::Server(ServerMessage::Event(Event::PlanChanged {
            plan: proposing().plan,
        })));
        app.update(Message::Key(KeyCode::Esc.into()));
        let mut terminal = Terminal::new(TestBackend::new(90, 24)).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        let shown = terminal.backend().to_string();
        assert!(shown.contains("How to start"), "{shown}");

        click(&mut app, "? help");
        assert!(screen(&app).contains("How it works"));
        // Keys only scroll or close the help.
        app.update(Message::Key(KeyCode::Char('n').into()));
        assert!(!app.help && app.form.is_none());
    }

    #[test]
    fn long_text_is_wrapped_without_losing_any() {
        assert_eq!(wrap("one two three", 8), ["one two ", "three"]);
        assert_eq!(wrap("abcdefgh", 3), ["abc", "def", "gh"]);
        assert_eq!(wrap("a\n\nb", 5), ["a", "", "b"]);
        assert_eq!(wrap("ab", 0), ["a", "b"]);
    }

    #[test]
    fn shows_every_command_that_needs_trust() {
        let screen = screen(&opened(ProjectState::Active, &["setup: a", "check: b"]));
        assert!(
            screen.contains("setup: a") && screen.contains("check: b"),
            "{screen}"
        );
    }

    #[test]
    fn does_not_show_an_outdated_state() {
        let mut app = opened(ProjectState::Active, &[]);
        app.update(Message::Disconnected);
        let screen = screen(&app);
        assert!(screen.contains("connecting"), "{screen}");
        assert!(!screen.contains("active"), "{screen}");
    }

    #[test]
    fn shows_the_newest_activity_and_survives_tiny_terminals() {
        let mut app = opened(ProjectState::Active, &["check: a"]);
        app.log = (0..50).map(|id| entry(id, &format!("line {id}"))).collect();
        assert!(screen(&app).contains("line 49"));
        let states = (0..50).map(|id| assignment(id, AssignmentState::Running));
        let mut working = working(states.collect());
        working.activity = vec!["some text".into()];
        let mut asking = planned_work(&[AssignmentState::NeedsInput]);
        press(&mut asking, 'o');
        let mut writing = opened(ProjectState::Active, &[]);
        press(&mut writing, 'm');
        let mut commenting = reviewing();
        press(&mut commenting, ']');
        press(&mut commenting, 'c');
        let graph = planned(&[&[], &[1]]);
        let apps = [
            app,
            working,
            asking,
            writing,
            commenting,
            proposing(),
            graph,
        ];
        for mut app in apps.into_iter().chain([reviewing()]) {
            let mut sizes = vec![(200, 60), (120, 40), (80, 24), (60, 20), (50, 15)];
            let small = [1, 2, 3, 5, 8, 11];
            sizes.extend(small.iter().flat_map(|w| small.map(|h| (*w, h))));
            sizes.extend([(20, 5), (59, 3), (60, 4), (119, 6), (120, 5), (200, 2)]);
            for (width, height) in sizes {
                for pane in [Pane::Tasks, Pane::Details, Pane::Planner] {
                    app.panes.focus(pane);
                    sized(&app, width, height);
                }
                app.help = true;
                sized(&app, width, height);
                app.help = false;
            }
        }
    }

    /// The panes that are visible, by something that only they contain.
    fn visible(app: &App, width: u16) -> Vec<&'static str> {
        let shown = sized(app, width, 30);
        let marks = ["Without a", "About Base", "Hello."];
        marks.into_iter().filter(|m| shown.contains(m)).collect()
    }

    /// A task that is selected, and a conversation.
    fn everything() -> App {
        let mut app = proposing();
        app.plan.proposals.clear();
        let milestone = choreographer_core::graph::Milestone {
            id: choreographer_core::graph::MilestoneId(1),
            title: "First".into(),
            goal: String::new(),
        };
        app.plan.graph.milestones.push(milestone);
        says(&mut app, 1, Speaker::Planner, "Hello.");
        press(&mut app, 'j');
        app
    }

    #[test]
    fn the_width_decides_which_panes_are_visible() {
        const TASKS: &str = "Without a";
        const DETAILS: &str = "About Base";
        const PLANNER: &str = "Hello.";
        let mut app = everything();
        for width in [200, 120] {
            assert_eq!(visible(&app, width), [TASKS, DETAILS, PLANNER]);
        }
        for width in [119, 80, 60] {
            assert_eq!(visible(&app, width), [TASKS, DETAILS]);
            for key in ['3', 'm'] {
                press(&mut app, key);
                assert_eq!(visible(&app, width), [TASKS, PLANNER]);
                app.update(Message::Key(KeyCode::Esc.into()));
                press(&mut app, '2');
                assert_eq!(visible(&app, width), [TASKS, DETAILS]);
            }
            let shown = sized(&app, width, 30);
            assert!(shown.contains("[2 Details] 3 Planner"), "{shown}");
            assert!(shown.contains("m Write to the planner"), "{shown}");
        }
        for (key, pane) in [('1', TASKS), ('2', DETAILS), ('3', PLANNER)] {
            press(&mut app, key);
            assert_eq!(visible(&app, 50), [pane]);
            assert!(sized(&app, 50, 30).contains("m Write to the planner"));
        }
        // The additional width belongs to the middle.
        let wide = sized(&app, 200, 30);
        let line = wide.lines().nth(1).unwrap().trim_matches('"');
        let starts = line
            .chars()
            .enumerate()
            .filter(|(_, c)| "\u{250c}\u{250f}".contains(*c));
        let starts: Vec<_> = starts.map(|(index, _)| index).collect();
        assert_eq!(starts, [0, 30, 162]);
    }

    #[test]
    fn the_side_panes_can_be_hidden() {
        let mut app = everything();
        assert_eq!(visible(&app, 120).len(), 3);
        press(&mut app, '<');
        assert_eq!(visible(&app, 120), ["About Base", "Hello."]);
        press(&mut app, '>');
        assert_eq!(visible(&app, 120), ["About Base"]);
        press(&mut app, '<');
        press(&mut app, '>');
        assert_eq!(visible(&app, 120).len(), 3);
        press(&mut app, '>');
        press(&mut app, 'm');
        assert_eq!(visible(&app, 120).len(), 3, "the message box is needed");
        app.update(Message::Key(KeyCode::Esc.into()));

        press(&mut app, '2');
        assert_eq!(visible(&app, 80), ["Without a", "About Base"]);
        press(&mut app, '<');
        assert_eq!(visible(&app, 80), ["About Base"]);
    }

    #[test]
    fn every_pane_has_its_own_scroll_position() {
        let mut app = planned_work(&[AssignmentState::Running; 30]);
        press(&mut app, 'j');
        app.activity = (1..=60).map(|id| format!("Output {id}.")).collect();
        for id in 1..=60 {
            says(&mut app, id, Speaker::Planner, &format!("Message {id}."));
        }
        let shows = |app: &App, texts: [&str; 3]| {
            let shown = sized(app, 120, 30);
            for text in texts {
                assert!(shown.contains(text), "{text} is missing in\n{shown}");
            }
        };
        shows(&app, ["1 Running", "Output 60.", "Message 60."]);
        press(&mut app, '2');
        app.update(Message::Key(KeyCode::PageUp.into()));
        shows(&app, ["1 Running", "Output 50.", "Message 60."]);
        assert!(!sized(&app, 120, 30).contains("Output 51."));
        press(&mut app, '3');
        app.update(Message::Key(KeyCode::PageUp.into()));
        shows(&app, ["1 Running", "Output 50.", "Message 56."]);
        assert!(!sized(&app, 120, 30).contains("Message 57."));

        // New lines in one pane do not move the others.
        app.update(Message::Key(KeyCode::Up.into()));
        app.update(Message::Key(KeyCode::Down.into()));
        for number in 0..5 {
            let (assignment, line) = (AssignmentId(11), format!("New {number}"));
            event(&mut app, Event::Activity { assignment, line });
        }
        shows(&app, ["1 Running", "Output 55.", "Message 56."]);
        says(&mut app, 61, Speaker::Planner, "More.");
        app.log.push(entry(9, "Something"));
        shows(&app, ["1 Running", "Output 55.", "Message 57."]);

        // Another task starts at its newest line, and the conversation stays.
        press(&mut app, '1');
        press(&mut app, 'j');
        app.activity = (1..=60).map(|id| format!("Other {id}.")).collect();
        shows(&app, ["2 Running", "Other 60.", "Message 57."]);
    }

    #[test]
    fn a_whole_question_is_visible_while_it_is_answered() {
        let mut app = planned_work(&[AssignmentState::NeedsInput]);
        app.assignments[0].question = Some(Question {
            question: format!("First {}last?", "word ".repeat(30)),
            options: vec!["left".into(), "right".into()],
            waits_for: Respondent::User,
            recommendation: Some("left".into()),
        });
        press(&mut app, 'o');
        let shown = sized(&app, 80, 24);
        for text in ["First", "last?", "2 right", "recommends", "Your answer"] {
            assert!(shown.contains(text), "{text} is missing in\n{shown}");
        }
    }

    #[test]
    fn a_report_in_the_conversation_is_short_but_says_what_happened() {
        let mut app = opened(ProjectState::Active, &[]);
        let text = format!(
            "Task 6 (Edit the profile) failed: {}end",
            "word ".repeat(40)
        );
        says(&mut app, 1, Speaker::Event, &text);
        let shown = sized(&app, 120, 24);
        assert!(shown.contains("word word"), "{shown}");
        assert!(
            shown.contains('\u{2026}') && !shown.contains("end"),
            "{shown}"
        );
    }

    #[test]
    fn other_work_is_listed_without_a_number() {
        let mut app = planned_work(&[AssignmentState::Running]);
        let mut other = assignment(5, AssignmentState::InReview);
        other.title = "Bring in new commits".into();
        event(&mut app, Event::AssignmentChanged { assignment: other });
        let shown = sized(&app, 120, 24);
        for text in [
            "1 Running",
            "Other work",
            "  Bring in new commits",
            "review finished work: \"Bring in new commits\"",
        ] {
            assert!(shown.contains(text), "{text} is missing in\n{shown}");
        }
        assert!(!shown.contains("11") && !shown.contains("#"), "{shown}");
    }

    #[test]
    fn a_long_list_of_tasks_shows_the_selection() {
        let mut app = planned_work(&[AssignmentState::Running; 30]);
        for number in 1..=30 {
            press(&mut app, 'j');
            let shown = sized(&app, 80, 14);
            assert!(
                shown.contains(&format!("\u{25b8} {number} Running")),
                "{shown}"
            );
        }
    }
}
