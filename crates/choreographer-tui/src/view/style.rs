//! The styles of everything that can be clicked: tabs, which show something else, and buttons, which
//! do something.

use crate::app::Selection;
use crate::queue::ordinal;
use crate::theme::{self, Color};
use ratatui::style::{Modifier, Style, Stylize};
use ratatui::text::Span;

/// Marks what is current, so that it can be recognised without color, too.
pub const CURRENT: &str = "\u{25b8}";

/// The open one of several tabs.
const ACCENT: Style = strong(theme::ACCENT);
const PLAIN: Style = Style::new().fg(theme::TEXT).bg(theme::BUTTON);

const fn strong(color: Color) -> Style {
    Style::new()
        .fg(theme::INVERSE)
        .bg(color)
        .add_modifier(Modifier::BOLD)
}

/// One of several tabs, of which one is open. It can show its key. The name of the others is
/// underlined, so that they can be recognised without color.
pub fn switch(key: Option<&str>, name: &str, is_current: bool) -> Vec<Span<'static>> {
    match (key, is_current) {
        (None, true) => vec![Span::styled(format!(" {CURRENT}{name} "), ACCENT)],
        (Some(key), true) => vec![Span::styled(format!(" {CURRENT}{key} {name} "), ACCENT)],
        (_, false) => {
            let around = Style::new().fg(theme::TEXT).bg(theme::TAB);
            let start = match key {
                Some(name) => self::key(name).bg(theme::TAB),
                None => Span::styled(" ", around),
            };
            let name = Span::styled(name.to_owned(), around.underlined());
            vec![start, name, Span::styled(" ", around)]
        }
    }
}

/// A button that does something, without a key.
pub fn button(text: &str) -> Vec<Span<'static>> {
    vec![Span::styled(format!(" {text} "), PLAIN)]
}

/// A button that changes how something is shown, such as in tokens or dollars. It shows its key as
/// long as it is off.
pub fn toggle(key: &str, name: &str, is_on: bool) -> Vec<Span<'static>> {
    match is_on {
        true => vec![Span::styled(format!(" {CURRENT}{name} "), ACCENT)],
        false => action(key, name),
    }
}

/// The title of the pane with the focus, if it has no tabs.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Mode;
    use ratatui::buffer::{Buffer, Cell};
    use ratatui::layout::Rect;

    /// The cells of a button, as they look in a terminal.
    fn cells(button: Vec<Span<'_>>, mode: Mode, is_pointed: bool) -> Vec<Cell> {
        let area = Rect::new(0, 0, width(&button), 1);
        let mut buffer = Buffer::empty(area);
        buffer.set_line(0, 0, &button.into(), area.width);
        if is_pointed {
            let cells = buffer.content.iter_mut();
            cells.for_each(|cell| theme::point(cell, mode == Mode::Full));
        }
        mode.apply(&mut buffer);
        buffer.content
    }

    #[test]
    fn a_tab_differs_from_a_button_and_from_the_open_tab() {
        for mode in [Mode::Full, Mode::Basic, Mode::None] {
            let look = |button, is_pointed| {
                let cells = cells(button, mode, is_pointed);
                let look = cells.iter().map(|cell| (cell.fg, cell.bg, cell.modifier));
                look.collect::<Vec<_>>()
            };
            let differs = |one: &[_], other: &[_]| {
                assert!(
                    one.iter().zip(other).all(|(one, other)| one != other),
                    "{mode:?}"
                );
            };
            // Without the spaces at the sides.
            let name = |look: &[_]| look[1..5].to_vec();
            let tab = look(switch(None, "Name", false), false);
            differs(&name(&tab), &name(&look(button("Name"), false)));
            differs(&name(&tab), &name(&look(switch(None, "Name", true), false)));
            differs(&tab, &look(switch(None, "Name", false), true));
            assert_eq!(name(&tab)[0].2, Modifier::UNDERLINED);
        }
        for key in [None, Some("g")] {
            let tab = switch(key, "Name", false);
            assert!(tab.iter().all(|span| span.style.underline_color.is_none()));
            let before = key.map_or(button("Name"), |key| action(key, "Name"));
            assert_eq!(width(&tab), width(&before), "nothing moves");
        }
    }
}
