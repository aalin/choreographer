//! The list of the color themes. It is small and at the right edge, so that the rest of the screen
//! shows how a theme looks.

use super::{cut, draw_keys, find, wrap};
use crate::app::App;
use crate::app::themes::short;
use crate::mouse::{Area, Target};
use crate::theme::{self, Theme};
use crate::view::style::{self, CURRENT};
use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::Line;

// The usual path of the file for own themes fits into one line.
const WIDTH: u16 = 40;
const FEW_COLORS: &str =
    "Themes need 24-bit colors. This terminal shows fewer, so all of them look the same here.";
const NO_ANSWER: &str = "The terminal does not tell its background, so the dark theme is used.";
/// The themes keep at least this many rows, before anything else is left out.
const FEW_ROWS: usize = 6;

pub fn draw_themes(frame: &mut Frame<'_>, app: &App) {
    let Some(list) = &app.theme_list else {
        return;
    };
    let screen = frame.area();
    let width = screen.width.saturating_sub(2).min(WIDTH);
    let choice = &app.themes.choice;
    let room = usize::from(width).saturating_sub(2);
    // The parts around the themes, without the switch.
    let mut above = Vec::new();
    if choice.follows && app.themes.is_light.is_none() {
        above.extend(wrap(NO_ANSWER, room));
    }
    if !app.pulse.has_shades {
        above.extend(wrap(FEW_COLORS, room));
    }
    above.push(String::new());
    let mut below = Vec::new();
    if !app.themes.has_own() {
        below.push(String::new());
        below.extend(wrap(
            &format!("Your own themes: {}", short(&app.themes.file)),
            room,
        ));
    }
    let count = app.themes.list().count();
    // The edges, the switch, and a free line above the keys.
    let most = usize::from(screen.height.saturating_sub(2)).saturating_sub(4);
    let themes = count.min(FEW_ROWS);
    if themes + above.len() + below.len() > most {
        below.clear();
    }
    if themes + above.len() > most {
        above.clear();
    }
    let height = (count + above.len() + below.len()).min(most) + 4;
    let x = screen.right().saturating_sub(width + 1);
    let area = Rect::new(x, 1, width, height as u16).intersection(screen);
    let inner = find::draw_box(frame, app, "Themes", area, Area::Themes);
    let mut rows = inner.rows();
    if let Some(place) = rows.next() {
        let check = if choice.follows { "[x] " } else { "[ ] " };
        let mut switch = vec![check.fg(theme::DONE).bold()];
        switch.extend(style::action("a", "Follow light and dark"));
        let place = Rect {
            width: style::width(&switch).min(place.width),
            ..place
        };
        frame.render_widget(Line::from(switch), place);
        let target = Target::Key(KeyCode::Char('a').into());
        app.hits.borrow_mut().add(place, target);
    }
    for (line, place) in above.into_iter().zip(&mut rows) {
        frame.render_widget(Line::from(line.fg(theme::WARNING)), place);
    }
    // One row stays free above the keys.
    let mut rows: Vec<_> = rows.collect();
    rows.pop();
    let last = rows.split_off(rows.len().saturating_sub(below.len()));
    for (line, place) in below.into_iter().zip(last) {
        frame.render_widget(Line::from(line.fg(theme::SECONDARY)), place);
    }
    // The current row stays visible.
    let first = (list.row + 1).saturating_sub(rows.len());
    let used = &app.themes.used().id;
    for ((row, one), place) in app.themes.list().enumerate().skip(first).zip(rows) {
        let is_current = row == list.row;
        if is_current {
            let style = Style::new().bg(theme::SELECTED);
            frame.buffer_mut().set_style(place, style);
        }
        let marks = marks(app, one);
        let mark = if is_current { CURRENT } else { " " };
        let name = format!("{mark} {}", one.name);
        let color = match one.id == *used {
            true => theme::DONE,
            false => theme::SECONDARY,
        };
        let marks = Line::from(format!("{marks} ").fg(color)).right_aligned();
        let free = usize::from(place.width).saturating_sub(marks.width() + 1);
        frame.render_widget(Line::from(cut(&name, free).bold()), place);
        frame.render_widget(marks, place);
        app.hits.borrow_mut().add(place, Target::Theme(row));
    }
    let hints = [
        ("enter", "keep"),
        ("\u{2191}\u{2193}", "move"),
        ("esc", "back"),
    ];
    draw_keys(frame, app, area, area.width, &hints);
}

/// What is special about a theme, such as "yours ✓ dark".
fn marks(app: &App, theme: &Theme) -> String {
    let choice = &app.themes.choice;
    let is = |id: &Option<String>| choice.follows && id.as_ref() == Some(&theme.id);
    let mut words = Vec::new();
    if theme.is_own() {
        words.push("yours");
    }
    let is_used = app.themes.used().id == theme.id;
    if is_used {
        words.push("\u{2713}");
    }
    let kinds = [(is(&choice.light), "light"), (is(&choice.dark), "dark")];
    let kinds = kinds
        .into_iter()
        .filter_map(|(is, word)| is.then_some(word));
    let kinds: Vec<_> = kinds.collect();
    if is_used && kinds.is_empty() {
        words.push("in use");
    }
    words.extend(kinds);
    words.join(" ")
}

#[cfg(test)]
mod tests;
