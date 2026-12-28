//! Drawing the TUI.

use crate::app::{App, Connection};
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::LogEntry;
use jiff::{Timestamp, tz::TimeZone};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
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
    let [header, top, activity, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(attention_height),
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

    let block = Block::bordered().title(" Activity ");
    let visible = block.inner(activity).height as usize;
    let newest = app.log.len().saturating_sub(visible);
    let lines: Vec<_> = app.log[newest..].iter().map(log_line).collect();
    frame.render_widget(Paragraph::new(lines).block(block), activity);
    frame.render_widget(footer_line(app), footer);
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
    if app.confirming_stop {
        return " Stop all work in this project and leave? y/n".red().into();
    }
    if let Some(notice) = &app.notice {
        return format!(" {notice}").red().into();
    }
    if app.stop_request.is_some() {
        return " Stopping...".yellow().into();
    }
    let mut keys = Vec::new();
    match app.connection {
        Connection::Connected if app.is_running() => keys.push("p pause"),
        Connection::Connected => keys.push("p resume"),
        Connection::DaemonStopped => keys.push("r start the daemon"),
        Connection::Reconnecting => {}
    }
    if app.connection == Connection::Connected {
        keys.push("S stop and leave");
    }
    keys.push("q leave, current work continues");
    format!(" {}", keys.join("   ")).dark_gray().into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Message;
    use crate::app::tests::{entry, opened};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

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
        for (width, height) in [(1, 1), (5, 3), (20, 5)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal.draw(|frame| draw(frame, &app)).unwrap();
        }
    }
}
