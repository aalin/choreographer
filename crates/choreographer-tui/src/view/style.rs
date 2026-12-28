//! The styles of everything that looks like a button.

use crate::queue::ordinal;
use crate::theme::{self, Color};
use ratatui::style::{Modifier, Style, Stylize};
use ratatui::text::Span;

/// Marks what is current, so that it can be recognised without color, too.
pub const CURRENT: &str = "\u{25b8}";

/// The current one of several switches.
const ACCENT: Style = strong(theme::ACCENT);
const PLAIN: Style = Style::new().fg(theme::TEXT).bg(theme::BUTTON);

const fn strong(color: Color) -> Style {
    Style::new()
        .fg(theme::INVERSE)
        .bg(color)
        .add_modifier(Modifier::BOLD)
}

/// A button that switches to something. It can show its key.
pub fn switch(key: Option<&str>, name: &str, is_current: bool) -> Vec<Span<'static>> {
    match (key, is_current) {
        (None, true) => vec![Span::styled(format!(" {CURRENT}{name} "), ACCENT)],
        (Some(key), true) => vec![Span::styled(format!(" {CURRENT}{key} {name} "), ACCENT)],
        (None, false) => vec![Span::styled(format!(" {name} "), PLAIN)],
        (Some(key), false) => action(key, name),
    }
}

/// The title of the pane with the focus, if it has no switches.
pub fn focused_title(name: &str) -> Span<'static> {
    Span::styled(format!(" {name} "), ACCENT)
}

/// The name of a key. It is only a button together with a background.
pub fn key(name: &str) -> Span<'static> {
    let style = Style::new().fg(theme::KEY).add_modifier(Modifier::BOLD);
    Span::styled(format!(" {name} "), style)
}

/// A button that does the same as a key.
pub fn action(name: &str, text: &str) -> Vec<Span<'static>> {
    vec![
        key(name).bg(theme::BUTTON),
        Span::styled(format!("{text} "), PLAIN),
    ]
}

/// A button for something that waits for the user. `text` is cut already, and `color` is the one
/// of its state.
pub fn decision(text: &str, color: Color, is_current: bool) -> Span<'static> {
    if is_current {
        Span::styled(format!(" {CURRENT}{text} "), ACCENT)
    } else {
        Span::styled(format!(" {text} "), strong(color))
    }
}

/// The place of a task that starts soon, such as "2nd". It does nothing, and has a color of its own.
pub fn place(place: usize) -> Span<'static> {
    let style = Style::new().fg(theme::PLACE).bg(theme::PLACE_BAND);
    Span::styled(format!(" {} ", ordinal(place)), style).bold()
}

pub fn width(button: &[Span<'_>]) -> u16 {
    button.iter().map(|span| span.width() as u16).sum()
}
