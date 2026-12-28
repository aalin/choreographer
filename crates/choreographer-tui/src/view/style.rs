//! The styles of everything that looks like a button, with the 16 colors of the terminal.

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Span;

/// Marks what is current, so that it can be recognised without color, too.
pub const CURRENT: &str = "\u{25b8}";

/// The current one of several switches.
const ACCENT: Style = Style::new()
    .fg(Color::Black)
    .bg(Color::Cyan)
    .add_modifier(Modifier::BOLD);
const PLAIN: Style = Style::new().fg(Color::White).bg(Color::DarkGray);
/// The name of a key in a button.
const KEY: Style = Style::new()
    .fg(Color::Black)
    .bg(Color::Gray)
    .add_modifier(Modifier::BOLD);
/// Something that waits for the user.
const URGENT: Style = Style::new().fg(Color::Black).bg(Color::Yellow);

/// A button that switches to something. It can show its key.
pub fn switch(key: Option<&str>, name: &str, is_current: bool) -> Vec<Span<'static>> {
    match (key, is_current) {
        (None, true) => vec![Span::styled(format!(" {CURRENT}{name} "), ACCENT)],
        (Some(key), true) => vec![Span::styled(format!(" {CURRENT}{key} {name} "), ACCENT)],
        (None, false) => vec![Span::styled(format!(" {name} "), PLAIN)],
        (Some(key), false) => action(key, name),
    }
}

/// A button that does the same as a key.
pub fn action(key: &str, name: &str) -> Vec<Span<'static>> {
    vec![
        Span::styled(format!(" {key} "), KEY),
        Span::styled(format!("{name} "), PLAIN),
    ]
}

/// A button for something that waits for the user. `text` is cut already.
pub fn decision(text: &str, is_current: bool) -> Span<'static> {
    if is_current {
        Span::styled(format!(" {CURRENT}{text} "), ACCENT)
    } else {
        Span::styled(format!(" {text} "), URGENT)
    }
}

pub fn width(button: &[Span<'_>]) -> u16 {
    button.iter().map(|span| span.width() as u16).sum()
}
