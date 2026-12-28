//! Drawing the TUI.

mod graph;
mod help;
mod plan;
mod review;

use crate::app::{App, Confirm, Connection, Screen, is_with_planner};
use crate::form::{Form, Purpose};
use crate::mouse::{Pane, Target};
use choreographer_core::assignment::{Assignment, AssignmentState, Question, Respondent};
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::LogEntry;
use jiff::{Timestamp, tz::TimeZone};
use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

/// Tasks and work are marked with this symbol when they are selected.
const SELECTED: &str = "\u{25b8}";

/// The activity matters more than a long list of runs.
const USAGE_RUNS: usize = 8;

pub fn draw(frame: &mut Frame<'_>, app: &App) {
    app.hits.borrow_mut().clear();
    if app.help {
        let [header, body, footer] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(1),
        ])
        .areas(frame.area());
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
    let attention = attention_lines;
    let attention_height = if attention.is_empty() {
        0
    } else {
        // Two lines for the border. Long lists must not push everything else away.
        (attention.len() as u16 + 2).min(frame.area().height / 2)
    };
    let work_height = match app.assignments.len() as u16 {
        _ if app.screen != Screen::Work || app.reviewing.is_some() => 0,
        0 => 0,
        count => (count + 2).min(frame.area().height / 3),
    };
    let [header, top, work, activity, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(attention_height),
        Constraint::Length(work_height),
        Constraint::Fill(1),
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
    frame.render_widget(Paragraph::new(attention).block(block), top);

    draw_work(frame, app, work);
    let body = match &app.form {
        // What the user writes about stays visible.
        Some(form) if app.screen != Screen::Work || app.reviewing.is_some() => {
            let parts = [Constraint::Fill(1), Constraint::Percentage(40)];
            let [body, bottom] = Layout::vertical(parts).areas(activity);
            draw_form(frame, app, form, bottom);
            body
        }
        _ => activity,
    };
    if app.screen == Screen::Plan {
        plan::draw_plan(frame, app, body);
    } else if app.screen == Screen::Planner {
        plan::draw_chat(frame, app, body);
    } else if let Some(reviewing) = &app.reviewing {
        review::draw_review(frame, app, reviewing, body);
    } else if let Some(form) = &app.form {
        draw_form(frame, app, form, activity);
    } else if let Some(assignment) = app.selected() {
        draw_details(frame, app, assignment, activity);
    } else {
        let log = help::draw_start(frame, app, activity);
        let lines = app.log.iter().map(log_line).collect();
        draw_newest(frame, app, " Activity ".into(), lines, log);
    }
    draw_usage(frame, app, activity);
    draw_footer(frame, app, footer);
}

/// Shows what the whole project used, on the lower border of the last pane. All screens have it,
/// and there it takes no space from anything else.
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
    if area.height < 2 || area.width < width + 28 {
        return;
    }
    let place = Rect::new(area.right() - width - 1, area.bottom() - 1, width, 1);
    frame.render_widget(Line::from(text.dark_gray()), place);
}

/// Shows the end of a list that is longer than the area, or what the user scrolled back to.
fn draw_newest(frame: &mut Frame<'_>, app: &App, title: String, lines: Vec<Line<'_>>, area: Rect) {
    app.hits.borrow_mut().add_pane(area, Pane::Newest);
    let hidden = hidden(&lines, area);
    app.scroll.set(app.scroll.get().min(hidden));
    draw_lines(frame, title, lines, area, hidden - app.scroll.get());
}

/// Shows a text from its start, or from where the user scrolled to.
fn draw_from_top(
    frame: &mut Frame<'_>,
    app: &App,
    title: String,
    lines: Vec<Line<'_>>,
    area: Rect,
) {
    app.hits.borrow_mut().add_pane(area, Pane::Text);
    app.scroll.set(app.scroll.get().min(hidden(&lines, area)));
    draw_lines(frame, title, lines, area, app.scroll.get());
}

/// How many lines do not fit into a bordered area.
fn hidden(lines: &[Line<'_>], area: Rect) -> usize {
    lines
        .len()
        .saturating_sub(Block::bordered().inner(area).height as usize)
}

fn draw_lines(
    frame: &mut Frame<'_>,
    title: String,
    mut lines: Vec<Line<'_>>,
    area: Rect,
    first: usize,
) {
    let more = hidden(&lines, area) > 0;
    let mut block = Block::bordered().title(title);
    if more {
        block = block.title_bottom(" page up/down ".dark_gray());
    }
    let lines = lines.split_off(first);
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn draw_work(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let block = Block::bordered().title(" Work ");
    let visible = block.inner(area).height as usize;
    let count = app.assignments.len();
    let selected = app
        .assignments
        .iter()
        .position(|a| Some(a.id) == app.selected);
    // Without a selection, the newest work is the most interesting.
    let shown = selected.unwrap_or(count.saturating_sub(1));
    let first = first_visible(app.work_top.get(), shown, count, visible);
    app.work_top.set(first);
    let mut hits = app.hits.borrow_mut();
    hits.add_pane(area, Pane::List);
    for (area, assignment) in block.inner(area).rows().zip(&app.assignments[first..]) {
        hits.add(area, Target::Work(assignment.id));
    }
    let lines = app.assignments[first..]
        .iter()
        .take(visible)
        .map(|assignment| {
            let (state, color) = assignment_state(assignment);
            let is_selected = Some(assignment.id) == app.selected;
            let mark = if is_selected { SELECTED } else { " " };
            let line = Line::from(vec![
                format!("{mark}{state:<13}").fg(color),
                format!("#{} {}", assignment.id.0, assignment.title).into(),
            ]);
            if is_selected { line.bold() } else { line }
        });
    let lines: Vec<_> = lines.collect();
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

/// The first visible line of a list. It only changes when the selection would be hidden, so that
/// lines do not move away under the mouse.
fn first_visible(first: usize, selected: usize, count: usize, visible: usize) -> usize {
    let first = first.min(selected);
    let first = first.max((selected + 1).saturating_sub(visible));
    first.min(count.saturating_sub(visible))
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

/// What the worker did, and below it what came of it.
fn draw_details(frame: &mut Frame<'_>, app: &App, assignment: &Assignment, area: Rect) {
    let width = area.width.saturating_sub(2) as usize;
    let mut result = Vec::new();
    if let Some(question) = &assignment.question {
        result.extend(question_lines(question, width));
    }
    if let Some(summary) = &assignment.summary {
        let (_, color) = assignment_state(assignment);
        result.extend(
            wrap(summary, width)
                .into_iter()
                .map(|line| line.fg(color).into()),
        );
    }
    if let Some(problem) = &assignment.problem {
        result.extend(
            wrap(problem, width)
                .into_iter()
                .map(|line| line.red().into()),
        );
    }
    let mut lines: Vec<Line<'_>> = Vec::new();
    for text in &app.activity {
        let color = if text.starts_with("> ") {
            Color::DarkGray
        } else {
            Color::Reset
        };
        lines.extend(
            wrap(text, width)
                .into_iter()
                .map(|line| line.fg(color).into()),
        );
    }
    if !result.is_empty() && !lines.is_empty() {
        lines.push(Line::default());
    }
    lines.extend(result);
    if let Some(usage) = usage(assignment) {
        let usage = wrap(&format!("Usage: {usage}"), width).into_iter();
        lines.extend(usage.map(|line| line.dark_gray().into()));
    }
    draw_newest(
        frame,
        app,
        format!(" #{} {} ", assignment.id.0, assignment.title),
        lines,
        area,
    );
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

fn draw_form(frame: &mut Frame<'_>, app: &App, form: &Form, area: Rect) {
    let width = area.width.saturating_sub(2) as usize;
    let mut lines = Vec::new();
    let title = match &form.purpose {
        Purpose::Message => " Write to the planner ".into(),
        Purpose::Comment { .. } => " Your comment, or nothing to remove it ".into(),
        Purpose::Changes => " What has to change? Your comments are sent too ".into(),
        Purpose::Rejection { .. } => " Why not? The planner reads your comment ".into(),
        Purpose::Title => " New task: title ".into(),
        Purpose::Description { title } => format!(" {title}: what has to be done? "),
        Purpose::Answer { assignment } => {
            let asking = app.assignments.iter().find(|a| a.id == *assignment);
            if let Some(question) = asking.and_then(|a| a.question.as_ref()) {
                lines = question_lines(question, width);
                lines.push(Line::default());
            }
            " Your answer, or the number of an option ".into()
        }
    };
    // The block at the end shows where text appears.
    let text = wrap(&format!("{}\u{2588}", form.text), width);
    lines.extend(text.into_iter().map(Line::from));
    let first = hidden(&lines, area);
    draw_lines(frame, title, lines, area, first);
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

fn draw_header(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let mut spans = vec![" choreographer ".bold()];
    let mut x = area.x + spans[0].width() as u16;
    for (index, screen) in Screen::ALL.into_iter().enumerate() {
        let name = format!(" {} {screen:?} ", index + 1);
        let tab = Rect::new(x, area.y, name.len() as u16, 1);
        x = tab.right();
        let tab = tab.intersection(area);
        app.hits.borrow_mut().add(tab, Target::Screen(screen));
        spans.push(if screen == app.screen {
            name.reversed()
        } else {
            name.into()
        });
    }
    if let Some(project) = &app.project {
        let color = match project.state {
            ProjectState::Active => Color::Green,
            ProjectState::Draining | ProjectState::Paused => Color::Yellow,
            ProjectState::Idle | ProjectState::Stopped => Color::DarkGray,
        };
        spans.push(format!(" {} ", project.path.display()).into());
        // The state is out of date without a connection.
        if app.connection == Connection::Connected {
            spans.push(Span::styled(
                format!(" {} ", project.state),
                Style::new().fg(color),
            ));
            spans.push(format!(" {} of {} workers", project.runs, project.max_workers).into());
            if project.planning {
                spans.push("  planner working".cyan());
            }
        }
    }
    match app.connection {
        Connection::Connected => {}
        Connection::Reconnecting => spans.push(" connecting to the daemon... ".yellow()),
        Connection::DaemonStopped => spans.push(" the daemon was stopped ".red()),
    }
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

fn log_line(entry: &LogEntry) -> Line<'static> {
    let time = Timestamp::from_millisecond(entry.at).unwrap_or_default();
    let time = time.to_zoned(TimeZone::system()).strftime("%b %d %H:%M ");
    Line::from(vec![
        time.to_string().dark_gray(),
        entry.message.clone().into(),
    ])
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
    if let Some(confirm) = app.confirming {
        let failed = app.reviewing.as_ref().map_or(0, |r| r.failed_checks());
        let question = match confirm {
            Confirm::Stop => " Stop all work in this project and leave?".red(),
            Confirm::Cancel(id) => format!(" Cancel #{}? Its branch is kept.", id.0).red(),
            Confirm::Accept(id, _) => format!(" Accept proposal {}?", id.0).yellow(),
            Confirm::Approve if failed == 0 => " Approve and merge this work?".yellow(),
            Confirm::Approve => " Approve and merge this work although checks failed?".red(),
            Confirm::LeaveReview => " Leave the review and drop your comments?".red(),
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
    if app.reviewing.is_some() && app.screen == Screen::Work {
        return vec![
            ("a", "approve"),
            ("r", "request changes"),
            ("c", "comment"),
            ("\u{2191}\u{2193}", "line"),
            ("\u{2190}\u{2192}", "file"),
            ("esc", "back"),
        ];
    }
    let mut hints = Vec::new();
    if app.connection == Connection::Connected {
        match app.screen {
            Screen::Work => hints.extend(work_hints(app)),
            Screen::Plan => hints.extend(plan_hints(app)),
            Screen::Planner => {}
        }
        hints.extend([("m", "write to planner"), ("n", "new task")]);
    }
    match app.connection {
        Connection::Connected if app.is_running() => hints.push(("p", "pause")),
        Connection::Connected => hints.push(("p", "resume")),
        Connection::DaemonStopped => hints.push(("r", "start the daemon")),
        Connection::Reconnecting => {}
    }
    hints.extend([("q", "leave"), ("tab", "screen")]);
    if app.connection == Connection::Connected {
        hints.push(("S", "stop"));
    }
    hints
}

fn work_hints(app: &App) -> Vec<Hint> {
    let Some(assignment) = app.selected() else {
        return match app.assignments.is_empty() {
            true => Vec::new(),
            false => vec![("\u{2191}\u{2193}", "select")],
        };
    };
    let mut hints = match assignment.state {
        AssignmentState::NeedsInput => vec![("a", "answer"), ("c", "cancel")],
        AssignmentState::InReview => vec![("enter", "review"), ("c", "reject")],
        AssignmentState::Failed => vec![("r", "retry"), ("c", "cancel")],
        AssignmentState::Queued
        | AssignmentState::Running
        | AssignmentState::Reviewing
        | AssignmentState::Approved => vec![("c", "cancel")],
        AssignmentState::Done | AssignmentState::Cancelled => Vec::new(),
    };
    hints.push(("esc", "close"));
    hints
}

fn plan_hints(app: &App) -> Vec<Hint> {
    let mut hints = Vec::new();
    let proposal = app.shown_proposal();
    if let Some(proposal) = proposal {
        if proposal.result.is_ok() {
            hints.push(("a", "accept"));
        }
        hints.extend([("x", "reject"), ("esc", "show the plan")]);
    }
    if !app.shown_graph().tasks.is_empty() {
        hints.push(match (app.as_graph, proposal) {
            (false, _) => ("g", "graph"),
            (true, None) => ("g", "list"),
            (true, Some(_)) => ("g", "differences"),
        });
    }
    if proposal.is_none() && app.selected_task().is_some() {
        if app.task.is_some_and(|task| app.work_on(task).is_some()) {
            hints.push(("enter", "go to work"));
        }
        hints.push(("esc", "close"));
    }
    hints
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{assignment, entry, opened, proposing, reviewing, says, working};
    use crate::app::{Action, Message};
    use choreographer_core::assignment::AssignmentId;
    use choreographer_core::graph::TaskId;
    use choreographer_core::protocol::{Command, Event, ServerMessage, Speaker, TaskState};
    use choreographer_core::usage::{Cost, RunKind, RunUsage, Usage};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

    fn screen(app: &App) -> String {
        let mut terminal = Terminal::new(TestBackend::new(90, 12)).unwrap();
        terminal.draw(|frame| draw(frame, app)).unwrap();
        terminal.backend().to_string()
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
            "#1 Task 1",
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
        let shown = sized(&app, 80, 12);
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
        app.screen = Screen::Plan;
        app.update(Message::Key(KeyCode::Char('j').into()));
        let shown = sized(&app, 80, 14);
        assert!(shown.contains("Usage: $0.70+"), "{shown}");
        app.assignments.clear();
        assert!(!sized(&app, 80, 14).contains("Usage:"));
    }

    #[test]
    fn the_usage_of_the_project_is_on_every_screen_and_hides_nothing() {
        let mut app = used();
        app.plan = proposing().plan;
        for screen in Screen::ALL {
            app.screen = screen;
            for help in [false, true] {
                app.help = help;
                let shown = sized(&app, 80, 12);
                assert!(shown.contains(" usage $12.70+, planner $3.00 "), "{shown}");
                assert!(shown.contains("0 of 3 workers"), "{shown}");
            }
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
            tab(&mut app);
            let shown = screen(&app);
            let asks = shown.contains("answer a worker's question: #1");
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

    fn tab(app: &mut App) {
        app.update(Message::Key(KeyCode::Tab.into()));
    }

    #[test]
    fn a_proposal_is_announced_and_shown_as_differences() {
        let mut app = proposing();
        assert!(screen(&app).contains("Press o to decide"));
        tab(&mut app);
        let shown = screen(&app);
        for text in [
            "by the planner",
            "It is needed",
            "+ 2 Extra",
            "About Extra",
            "a accept",
        ] {
            assert!(shown.contains(text), "{text} is missing in\n{shown}");
        }
        assert!(
            !shown.contains("Base"),
            "unchanged tasks are left out:\n{shown}"
        );
        app.update(Message::Key(KeyCode::Esc.into()));
        app.update(Message::Key(KeyCode::Char('j').into()));
        let shown = screen(&app);
        assert!(
            shown.contains("1 Base") && shown.contains("revision 4"),
            "{shown}"
        );
    }

    #[test]
    fn the_conversation_can_be_scrolled_back() {
        let mut app = opened(ProjectState::Active, &[]);
        for id in 1..=30 {
            says(&mut app, id, Speaker::Planner, &format!("Message {id}."));
        }
        app.update(Message::Key(KeyCode::BackTab.into()));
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
        app.plan = plan;
        app.screen = Screen::Plan;
        app.update(Message::Key(KeyCode::Char('g').into()));
        app
    }

    #[test]
    fn tabs_and_keys_are_buttons() {
        let mut app = working(vec![assignment(1, AssignmentState::Running)]);
        click(&mut app, "2 Plan");
        assert_eq!(app.screen, Screen::Plan);
        click(&mut app, "1 Work");
        click(&mut app, "c cancel");
        click(&mut app, "n no");
        assert_eq!(app.confirming, None);
        click(&mut app, "c cancel");
        let cancel = Command::Cancel {
            assignment: AssignmentId(1),
        };
        assert_eq!(click(&mut app, "y yes"), [Action::Send(cancel)]);
    }

    #[test]
    fn a_click_selects_work_and_another_one_opens_it() {
        let states = [AssignmentState::InReview, AssignmentState::Running];
        let work = (1..).zip(states).map(|(id, state)| assignment(id, state));
        let mut app = working(work.collect());
        let id = AssignmentId(1);
        let follow = Command::Activity { assignment: id };
        assert_eq!(click(&mut app, "#1 Task 1"), [Action::Send(follow)]);
        let read = Command::ReadReview { assignment: id };
        assert_eq!(click(&mut app, "#1 Task 1"), [Action::Send(read)]);
    }

    #[test]
    fn what_needs_attention_can_be_opened_from_anywhere() {
        let states = [AssignmentState::NeedsInput, AssignmentState::Running];
        let work = (1..).zip(states).map(|(id, state)| assignment(id, state));
        for by_mouse in [true, false] {
            let mut app = working(work.clone().collect());
            app.screen = Screen::Planner;
            if by_mouse {
                click(&mut app, "Press o to answer");
            } else {
                app.update(Message::Key(KeyCode::Char('o').into()));
            }
            assert_eq!(app.screen, Screen::Work);
            let purpose = app.form.map(|form| form.purpose);
            let assignment = AssignmentId(1);
            assert_eq!(purpose, Some(Purpose::Answer { assignment }));
        }
    }

    #[test]
    fn a_proposal_can_be_opened_during_a_review() {
        let mut app = reviewing();
        app.plan = proposing().plan;
        assert!(screen(&app).contains("Press o to decide"));
        app.update(Message::Key(KeyCode::Char('o').into()));
        assert_eq!(app.screen, Screen::Plan);
        assert!(app.reviewing.is_some(), "the review is still there");
    }

    #[test]
    fn a_click_does_not_lose_or_change_text() {
        let mut app = proposing();
        app.update(Message::Key(KeyCode::Char('n').into()));
        app.update(Message::Paste("Title".into()));
        click(&mut app, "2 Plan");
        click(&mut app, "Press o to decide");
        assert_eq!(app.screen, Screen::Work);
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
        let cursor = app.reviewing.as_ref().unwrap().cursor;
        click(&mut app, "11 + -- new");
        let purpose = app.form.map(|form| form.purpose);
        assert_eq!(purpose, Some(Purpose::Comment { row: cursor }));
    }

    #[test]
    fn the_wheel_scrolls_what_is_under_it() {
        let mut app = opened(ProjectState::Active, &[]);
        for id in 1..=30 {
            says(&mut app, id, Speaker::Planner, &format!("Message {id}."));
        }
        app.screen = Screen::Planner;
        mouse(&mut app, "Message 29.", MouseEventKind::ScrollUp);
        mouse(&mut app, "Message 29.", MouseEventKind::ScrollUp);
        assert!(!screen(&app).contains("Message 30."));
    }

    #[test]
    fn the_plan_is_drawn_as_a_graph() {
        let mut app = planned(&[&[], &[1], &[1], &[2, 3]]);
        let mut terminal = Terminal::new(TestBackend::new(120, 14)).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        let shown = terminal.backend().to_string();
        for text in [
            "\u{256d} 1 open \u{2500}",
            "\u{2502} Task 1 ",
            "\u{2502}\u{2500}\u{252c}\u{2500}\u{2500}\u{25b6}\u{2502} Task 2",
            "\u{2570}\u{2500}\u{2500}\u{25b6}\u{2502} Task 3",
        ] {
            assert!(shown.contains(text), "{text} is missing in\n{shown}");
        }

        click(&mut app, "Task 2");
        assert_eq!(app.task, Some(TaskId(2)));
        assert!(screen(&app).contains("Needs"));
        app.update(Message::Key(KeyCode::Right.into()));
        assert_eq!(app.task, Some(TaskId(4)));
        assert!(screen(&app).contains("4 open"), "it is moved into view");
    }

    #[test]
    fn a_task_shows_its_paths_and_what_holds_it_back() {
        let mut app = planned(&[&[], &[]]);
        app.plan.graph.tasks[1].paths = ["src/app".into()].into();
        app.plan.states[1].held_back_by = Some(TaskId(1));
        app.task = Some(TaskId(2));
        let mut terminal = Terminal::new(TestBackend::new(90, 40)).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        let shown = terminal.backend().to_string();
        for text in ["Waits for", "1 Task 1", "Likely changes", "src/app"] {
            assert!(shown.contains(text), "{text} is missing in\n{shown}");
        }
    }

    #[test]
    fn a_graph_can_be_dragged() {
        let mut app = planned(&[&[], &[1], &[2], &[3]]);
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
        app.screen = Screen::Plan;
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
        assert!(screen(&app).contains("\u{25b8} 1 Press m and tell"));
        app.update(Message::Server(ServerMessage::Event(Event::PlanChanged {
            plan: proposing().plan,
        })));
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
        let mut app = working(states.collect());
        app.activity = vec!["some text".into()];
        app.update(Message::Key(KeyCode::Char('n').into()));
        for (width, height) in [(1, 1), (5, 3), (20, 5)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            let mut proposing = proposing();
            let reviewing = reviewing();
            terminal.draw(|frame| draw(frame, &reviewing)).unwrap();
            for screen in Screen::ALL {
                app.screen = screen;
                proposing.screen = screen;
                terminal.draw(|frame| draw(frame, &app)).unwrap();
                terminal.draw(|frame| draw(frame, &proposing)).unwrap();
            }
        }
    }
}
