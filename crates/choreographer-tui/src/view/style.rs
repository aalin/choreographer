//! The styles of everything that looks like a button.

use crate::app::Selection;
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
/// of its state. The open one looks like the title of the place where the user decides about it.
pub fn decision(text: &str, color: Color, is_current: bool) -> Span<'static> {
    if is_current {
        return Span::styled(format!(" {CURRENT}{text} "), strong(color));
    }
    let background = match color {
        theme::FAILED => theme::FAILED_BUTTON,
        _ => theme::NEEDS_YOU_BUTTON,
    };
    let style = Style::new().fg(theme::TEXT).bg(background).bold();
    Span::styled(format!(" {text} "), style)
}

/// The title of what the user decides about, in a color that has a meaning.
pub fn title(color: Color) -> Style {
    strong(color)
}

/// What an answer means for the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// What the user probably wants.
    Likely,
    Plain,
    /// It throws something away.
    Drops,
}

/// A button for a possible answer, with free columns on both sides.
pub fn answer(name: &str, text: &str, look: Look, free: usize) -> Vec<Span<'static>> {
    let style = match look {
        Look::Likely => strong(theme::DONE),
        Look::Plain => PLAIN,
        Look::Drops => Style::new().fg(theme::TEXT).bg(theme::FAILED_BUTTON),
    };
    let free = " ".repeat(free);
    let key = Span::styled(format!("{free} {name} "), style.bold());
    let key = if look == Look::Plain {
        key.fg(theme::KEY)
    } else {
        key
    };
    vec![key, Span::styled(format!("{text} {free}"), style)]
}

/// The place of a task that starts soon, such as "2nd". It does nothing, and has a color of its own.
pub fn place(place: usize) -> Span<'static> {
    let style = Style::new().fg(theme::PLACE).bg(theme::PLACE_BAND);
    Span::styled(format!(" {} ", ordinal(place)), style).bold()
}

/// The first line of a title, after it was cut or wrapped. The number of a task differs from the
/// words. Other work has no number, so digits at its start belong to the title.
pub fn numbered(line: &str, selection: Selection, title: Style) -> Vec<Span<'static>> {
    let digits = match selection {
        Selection::Task(_) => line.bytes().take_while(u8::is_ascii_digit).count(),
        Selection::Work(_) => 0,
    };
    let (number, words) = line.split_at(digits);
    let mut spans = vec![Span::styled(words.to_owned(), title)];
    if !number.is_empty() {
        let style = Style::new().fg(theme::NUMBER).bold();
        spans.insert(0, Span::styled(number.to_owned(), style));
    }
    spans
}

pub fn width(button: &[Span<'_>]) -> u16 {
    button.iter().map(|span| span.width() as u16).sum()
}
