//! Why the project cannot be opened, and what to do. It takes the place of everything else.

use super::{Hint, cut, draw_background, draw_selectable, from_top, style, with_bar, wrap_lines};
use crate::app::opening::Failed;
use crate::app::{App, Connection};
use crate::mouse::Target;
use crate::selection::Region;
use crate::theme;
use choreographer_texts::tui as texts;
use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::Line;

const WIDTH: u16 = 84;
/// What the text leaves free: the title with the line at the bottom, and the button with the line
/// above it.
const AROUND: u16 = 4;

pub fn draw_failed(frame: &mut Frame<'_>, app: &App, failed: &Failed, area: Rect) {
    let width = area.width.saturating_sub(2).min(WIDTH);
    let lines = text(failed, width.saturating_sub(2).into());
    let height = (lines.len() as u16).saturating_add(AROUND).min(area.height);
    let place = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    };
    let inner = draw_background(frame, place, false);
    let title = format!(" {} ", texts::opening::TITLE);
    let title = Line::styled(title, style::title(theme::FAILED));
    let band = Rect::new(inner.x, place.y, inner.width, place.height.min(1));
    frame.render_widget(title, band);
    // The button matters more than the free line above it.
    let gap = u16::from(inner.height > 3);
    let rows = [
        Constraint::Fill(1),
        Constraint::Length(gap),
        Constraint::Length(1),
    ];
    let [body, _, last] = Layout::vertical(rows).areas(inner);
    let first = from_top(lines.len(), &app.details_scroll, body);
    draw_selectable(frame, app, Region::Details, &lines, first, body);
    draw_button(frame, app, failed, last);
}

fn text(failed: &Failed, width: usize) -> Vec<Line<'static>> {
    let clean = |text: &str| text.replace(|c: char| c.is_control() && c != '\t', " ");
    let path = clean(&failed.path);
    let mut lines = wrap_lines(&path, width, Style::new().fg(theme::HEADING).bold());
    let plain = Style::new().fg(theme::TEXT);
    // The daemon indents commands.
    let mut was_command = None;
    for line in failed.reason.lines() {
        let line = clean(line);
        let command = line.strip_prefix("    ");
        if was_command != Some(command.is_some()) {
            lines.push(Line::default());
        }
        was_command = Some(command.is_some());
        lines.extend(match command {
            Some(command) => {
                let command = wrap_lines(command, width.saturating_sub(2), plain.fg(theme::CODE));
                with_bar(command, theme::CODE)
            }
            None => wrap_lines(&line, width, plain),
        });
    }
    if failed.reason.lines().any(|line| line.starts_with("    ")) {
        let text = texts::opening::RUN_COMMANDS;
        lines.push(Line::default());
        lines.extend(wrap_lines(text, width, plain));
    }
    lines
}

/// The key that helps now, with what it does.
fn retry(app: &App, failed: &Failed) -> Option<Hint> {
    match app.connection {
        Connection::Connected => (!failed.is_trying).then_some(("r", texts::opening::TRY_AGAIN)),
        Connection::Reconnecting => None,
        Connection::DaemonStopped => Some(("r", texts::opening::START_DAEMON)),
    }
}

fn draw_button(frame: &mut Frame<'_>, app: &App, failed: &Failed, area: Rect) {
    let mut spans = Vec::new();
    if let Some((key, name)) = retry(app, failed) {
        spans = style::action(key, name);
        let button = Rect {
            width: style::width(&spans),
            ..area
        };
        let target = Target::Key(KeyCode::Char('r').into());
        let mut hits = app.hits.borrow_mut();
        hits.add(button.intersection(area), target);
    }
    let note = match (app.connection, failed.again) {
        (Connection::Connected, _) if failed.is_trying => texts::opening::TRYING.into(),
        (Connection::Connected, 1) => "  Still not possible after 1 more try".into(),
        (Connection::Connected, 2..) => {
            format!("  Still not possible after {} more tries", failed.again)
        }
        _ => String::new(),
    };
    let room = area.width.saturating_sub(style::width(&spans));
    spans.push(cut(&note, room.into()).fg(theme::WARNING));
    frame.render_widget(Line::from(spans), area);
}

/// The keys at the bottom of the screen. The help has its own place there.
pub fn hints(app: &App, failed: &Failed) -> Vec<Hint> {
    let others = [
        ("q", texts::opening::LEAVE_HINT),
        ("T", texts::opening::THEMES_HINT),
    ];
    retry(app, failed).into_iter().chain(others).collect()
}
