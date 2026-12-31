//! The styles of everything that can be clicked: tabs, which show something else, and buttons, which
//! do something.

use super::cut;
use crate::app::Selection;
use crate::selection::decoration;
use crate::theme::{self, Color};
use choreographer_core::queue::ordinal;
use ratatui::style::{Modifier, Style, Stylize};
use ratatui::text::{Line, Span};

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

/// The title of a section: a line of its own that names the part below it.
pub const SECTION: Style = Style::new()
    .fg(theme::HEADING)
    .bg(theme::SECTION)
    .add_modifier(Modifier::BOLD);

/// The line with the title of a section. [`super::draw_rows`] fills the rest of its row.
pub fn section(title: impl Into<String>) -> Line<'static> {
    Line::styled(title.into(), SECTION)
}

/// The same for rows that begin at the edge of a pane, so that the titles have the same column.
pub fn section_from_edge(title: &str, width: usize) -> Line<'static> {
    let mut line = section(cut(title, width.saturating_sub(1)));
    line.spans.insert(0, decoration(" "));
    line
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

/// The milestone of a card, on a band of its own. The text must already fit: the label adds one free
/// column on both sides.
pub fn milestone(name: &str) -> Span<'static> {
    let style = Style::new().fg(theme::TEXT).bg(theme::MILESTONE_BAND);
    Span::styled(format!(" {name} "), style)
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
    use crate::app::View;
    use crate::app::help::Help;
    use crate::app::ideas::tests::ideas;
    use crate::app::tests::press;
    use crate::app::usage::tests::sample;
    use crate::board::tests::planned;
    use crate::theme::Mode;
    use crate::view::tests::{cells as screen, show_tab};
    use choreographer_core::graph::TaskId;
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

    #[test]
    fn all_section_titles_have_the_same_band() {
        let mut details = planned(&[&[]]);
        details.selection = Some(Selection::Task(TaskId(1)));
        show_tab(&mut details, (120, 40), View::Instructions);
        let mut ideas = ideas();
        press(&mut ideas, 'i');
        let mut help = planned(&[&[]]);
        help.help = Help::Complete;
        for (app, title) in [
            (details, "Instructions"),
            (sample(), "Over time"),
            (ideas, "PLANNED AND CLOSED"),
            (help, "How it works"),
        ] {
            let rows = screen(&app, 120, 40);
            let wanted: Vec<_> = title.chars().map(String::from).collect();
            // A tab can have the same name, so the band is what counts.
            let found = rows.iter().find_map(|row| {
                let mut places = row.windows(wanted.len());
                let start = places.position(|cells| {
                    let mut pairs = cells.iter().zip(&wanted);
                    pairs.all(|(cell, wanted)| {
                        let look = (cell.fg, cell.bg, cell.modifier);
                        let title = (theme::HEADING, theme::SECTION, Modifier::BOLD);
                        cell.symbol() == wanted && look == title
                    })
                })?;
                Some((row, start))
            });
            let (row, start) = found.unwrap_or_else(|| panic!("{title}"));
            let reach = |backgrounds: &[Color]| {
                let is_in = |cell: &&Cell| backgrounds.contains(&cell.bg);
                let left = row[..start].iter().rev().take_while(is_in).count();
                (left, row[start..].iter().take_while(is_in).count())
            };
            let band = reach(&[theme::SECTION]);
            let pane = reach(&[theme::SECTION, theme::PANE, theme::PANE_FOCUSED]);
            assert!(band.0 > 0, "{title} begins one column after its band");
            // At most the margin of the pane is free.
            assert!(
                pane.0 - band.0 <= 1 && pane.1 - band.1 <= 1,
                "{title}: {band:?} of {pane:?}"
            );
        }
    }
}
