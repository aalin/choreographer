//! Drawing the TUI.

mod plan;
mod review;

use crate::app::{App, Confirm, Connection, Screen};
use crate::form::{Form, Purpose};
use choreographer_core::assignment::{Assignment, AssignmentState};
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::LogEntry;
use jiff::{Timestamp, tz::TimeZone};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

pub fn draw(frame: &mut Frame<'_>, app: &App) {
    // Without the border.
    let width = frame.area().width.saturating_sub(2) as usize;
    let attention: Vec<_> = attention(app)
        .iter()
        .flat_map(|line| wrap(line, width))
        .map(Line::from)
        .collect();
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

    frame.render_widget(header_line(app), header);
    let block = Block::bordered().title(" Needs your attention ").yellow();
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
        let title = app.selected().map(|a| format!("#{} {}", a.id.0, a.title));
        review::draw_review(frame, reviewing, &title.unwrap_or_default(), body);
    } else if let Some(form) = &app.form {
        draw_form(frame, app, form, activity);
    } else if let Some(assignment) = app.selected() {
        draw_details(frame, app, assignment, activity);
    } else {
        let lines = app.log.iter().map(log_line).collect();
        draw_newest(frame, app, " Activity ".into(), lines, activity);
    }
    frame.render_widget(footer_line(app), footer);
}

/// Shows the end of a list that is longer than the area, or what the user scrolled back to.
fn draw_newest(frame: &mut Frame<'_>, app: &App, title: String, lines: Vec<Line<'_>>, area: Rect) {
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
    let first = selected.unwrap_or(count).min(count.saturating_sub(visible));
    let lines = app.assignments[first..]
        .iter()
        .take(visible)
        .map(|assignment| {
            let (state, color) = assignment_state(assignment.state);
            let line = Line::from(vec![
                format!(" {:<13}", state).fg(color),
                format!("#{} {}", assignment.id.0, assignment.title).into(),
            ]);
            if Some(assignment.id) == app.selected {
                line.reversed()
            } else {
                line
            }
        });
    let lines: Vec<_> = lines.collect();
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn assignment_state(state: AssignmentState) -> (&'static str, Color) {
    match state {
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
        result.extend(question_lines(&question.question, &question.options, width));
    }
    if let Some(summary) = &assignment.summary {
        let (_, color) = assignment_state(assignment.state);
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
    draw_newest(
        frame,
        app,
        format!(" #{} {} ", assignment.id.0, assignment.title),
        lines,
        area,
    );
}

fn question_lines(question: &str, options: &[String], width: usize) -> Vec<Line<'static>> {
    let mut lines = wrap(question, width);
    for (index, option) in options.iter().enumerate() {
        lines.extend(wrap(&format!("  {} {option}", index + 1), width));
    }
    lines.into_iter().map(|line| line.yellow().into()).collect()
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
                lines = question_lines(&question.question, &question.options, width);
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

fn header_line(app: &App) -> Line<'static> {
    let mut spans = vec![" choreographer ".bold()];
    for screen in Screen::ALL {
        let name = format!(" {screen:?} ");
        let is_shown = screen == app.screen;
        spans.push(if is_shown {
            name.reversed()
        } else {
            name.dark_gray()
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
    Line::from(spans)
}

/// What the user has to know or decide before work can go on.
fn attention(app: &App) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(problem) = app
        .project
        .as_ref()
        .and_then(|project| project.problem.as_ref())
    {
        lines.extend(problem.lines().map(str::to_owned));
    }
    let is_shown = app.screen == Screen::Plan && app.shown_proposal().is_some();
    if let Some(proposal) = app.plan.proposals.first().filter(|_| !is_shown) {
        let reason = proposal.reason.lines().next().unwrap_or_default();
        lines.push(format!(
            "Press o to decide about a change of the plan: {reason}"
        ));
    }
    let waiting = app.assignments.iter();
    let waiting = waiting.filter(|a| a.state == AssignmentState::InReview);
    let waiting: Vec<_> = waiting.map(|a| format!("#{}", a.id.0)).collect();
    if !waiting.is_empty() && app.reviewing.is_none() {
        lines.push(format!(
            "Finished work needs your review: {}",
            waiting.join(", ")
        ));
    }
    let asking = app
        .assignments
        .iter()
        .filter(|a| a.state == AssignmentState::NeedsInput);
    let asking: Vec<_> = asking.map(|a| format!("#{}", a.id.0)).collect();
    if !asking.is_empty() && app.screen != Screen::Work {
        lines.push(format!("Work needs an answer: {}", asking.join(", ")));
    }
    if !app.untrusted().is_empty() {
        lines.push("choreographer.toml wants to run these commands. Press t to allow them.".into());
        lines.extend(app.untrusted().iter().map(|command| format!("  {command}")));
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

fn footer_line(app: &App) -> Line<'static> {
    match app.confirming {
        Some(Confirm::Stop) => {
            return " Stop all work in this project and leave? y/n".red().into();
        }
        Some(Confirm::Cancel(id)) => {
            return format!(" Cancel #{}? Its branch is kept. y/n", id.0)
                .red()
                .into();
        }
        Some(Confirm::Accept(id, _)) => {
            return format!(" Accept proposal {}? y/n", id.0).yellow().into();
        }
        Some(Confirm::Approve) => {
            let failed = app.reviewing.as_ref().map_or(0, |r| r.failed_checks());
            return match failed {
                0 => " Approve and merge this work? y/n".yellow().into(),
                _ => " Approve and merge this work although checks failed? y/n"
                    .red()
                    .into(),
            };
        }
        Some(Confirm::LeaveReview) => {
            return " Leave the review and drop your comments? y/n".red().into();
        }
        None => {}
    }
    if let Some(notice) = &app.notice {
        return format!(" {notice}").red().into();
    }
    if app.stop_request.is_some() {
        return " Stopping...".yellow().into();
    }
    if let Some(form) = &app.form {
        let keys = match form.purpose {
            Purpose::Title => " enter continue   esc discard",
            _ => " enter send   alt+enter new line   esc discard",
        };
        return keys.dark_gray().into();
    }
    if app.reviewing.is_some() && app.screen == Screen::Work {
        let keys = " a approve   r request changes   c comment   \u{2191}\u{2193} line   \u{2190}\u{2192} file   esc back";
        return keys.dark_gray().into();
    }
    let mut keys = Vec::new();
    if app.connection == Connection::Connected {
        let selected = app.selected().filter(|_| app.screen == Screen::Work);
        if app.screen == Screen::Plan
            && let Some(proposal) = app.shown_proposal()
        {
            if proposal.result.is_ok() {
                keys.push("a accept");
            }
            keys.extend(["x reject", "esc show the plan"]);
        }
        match selected.map(|assignment| assignment.state) {
            Some(AssignmentState::NeedsInput) => keys.extend(["a answer", "c cancel"]),
            Some(AssignmentState::InReview) => keys.extend(["enter review", "c reject"]),
            Some(AssignmentState::Failed) => keys.extend(["r retry", "c cancel"]),
            Some(
                AssignmentState::Queued
                | AssignmentState::Running
                | AssignmentState::Reviewing
                | AssignmentState::Approved,
            ) => keys.push("c cancel"),
            _ => {}
        }
        keys.extend(["tab screen", "m planner", "n new task"]);
        let is_list = match app.screen {
            Screen::Work => !app.assignments.is_empty(),
            Screen::Plan => app.shown_proposal().is_none() && !app.plan.graph.tasks.is_empty(),
            Screen::Planner => false,
        };
        if is_list {
            keys.push("\u{2191}\u{2193} select");
        }
    }
    match app.connection {
        Connection::Connected if app.is_running() => keys.push("p pause"),
        Connection::Connected => keys.push("p resume"),
        Connection::DaemonStopped => keys.push("r start the daemon"),
        Connection::Reconnecting => {}
    }
    if app.connection == Connection::Connected {
        keys.push("S stop");
    }
    keys.push("q leave");
    format!(" {}", keys.join("   ")).dark_gray().into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Message;
    use crate::app::tests::{assignment, entry, opened, proposing, reviewing, says, working};
    use choreographer_core::assignment::Question;
    use choreographer_core::protocol::Speaker;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::KeyCode;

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
            "a answer",
        ] {
            assert!(screen.contains(text), "{text} is missing in\n{screen}");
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
