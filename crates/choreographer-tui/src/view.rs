//! Drawing the TUI.

use crate::app::{App, Confirm, Connection};
use crate::form::{Form, Purpose};
use choreographer_core::assignment::{Assignment, AssignmentState};
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::LogEntry;
use jiff::{Timestamp, tz::TimeZone};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};

pub fn draw(frame: &mut Frame<'_>, app: &App) {
    let attention = attention(app);
    let attention_height = if attention.is_empty() {
        0
    } else {
        // Two lines for the border. Long lists must not push everything else away.
        (attention.len() as u16 + 2).min(frame.area().height / 2)
    };
    let work_height = match app.assignments.len() as u16 {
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
    frame.render_widget(
        Paragraph::new(attention)
            .wrap(Wrap { trim: false })
            .block(block),
        top,
    );

    draw_work(frame, app, work);
    if let Some(form) = &app.form {
        draw_form(frame, app, form, activity);
    } else if let Some(assignment) = app.selected() {
        draw_details(frame, app, assignment, activity);
    } else {
        let lines = app.log.iter().map(log_line).collect();
        draw_newest(frame, " Activity ".into(), lines, activity);
    }
    frame.render_widget(footer_line(app), footer);
}

/// Shows the end of a list that is longer than the area.
fn draw_newest(frame: &mut Frame<'_>, title: String, mut lines: Vec<Line<'_>>, area: Rect) {
    let block = Block::bordered().title(title);
    let visible = block.inner(area).height as usize;
    lines.drain(..lines.len().saturating_sub(visible));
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
            let (state, color) = state(assignment.state);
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

fn state(state: AssignmentState) -> (&'static str, Color) {
    match state {
        AssignmentState::Queued => ("waiting", Color::DarkGray),
        AssignmentState::Running => ("working", Color::Cyan),
        AssignmentState::NeedsInput => ("needs answer", Color::Yellow),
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
        let (_, color) = state(assignment.state);
        result.extend(
            wrap(summary, width)
                .into_iter()
                .map(|line| line.fg(color).into()),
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
    draw_newest(frame, title, lines, area);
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
fn attention(app: &App) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    if let Some(problem) = app
        .project
        .as_ref()
        .and_then(|project| project.problem.as_ref())
    {
        lines.extend(problem.lines().map(|line| Line::from(line.to_owned())));
    }
    if !app.untrusted().is_empty() {
        lines.push("choreographer.toml wants to run these commands. Press t to allow them.".into());
        lines.extend(
            app.untrusted()
                .iter()
                .map(|command| format!("  {command}").into()),
        );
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
    let mut keys = Vec::new();
    if app.connection == Connection::Connected {
        match app.selected().map(|assignment| assignment.state) {
            Some(AssignmentState::NeedsInput) => keys.extend(["a answer", "c cancel"]),
            Some(AssignmentState::Failed) => keys.extend(["r retry", "c cancel"]),
            Some(AssignmentState::Queued | AssignmentState::Running) => keys.push("c cancel"),
            _ => {}
        }
        keys.push("n new task");
        if !app.assignments.is_empty() {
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
        keys.push("S stop and leave");
    }
    keys.push("q leave");
    format!(" {}", keys.join("   ")).dark_gray().into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Message;
    use crate::app::tests::{assignment, entry, opened, working};
    use choreographer_core::assignment::Question;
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
            terminal.draw(|frame| draw(frame, &app)).unwrap();
        }
    }
}
