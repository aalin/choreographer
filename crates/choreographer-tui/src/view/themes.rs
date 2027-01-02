//! The list of the color themes. It is small and at the right edge, so that the rest of the screen
//! shows how a theme looks.

use super::{cut, draw_keys, find, wrap};
use crate::app::App;
use crate::app::themes::short;
use crate::mouse::{Area, Target};
use crate::theme::{self, Theme};
use crate::view::style::{self, CURRENT};
use choreographer_texts::tui as texts;
use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::Line;

// The usual path of the file for own themes fits into one line.
const WIDTH: u16 = 46;
const FEW_COLORS: &str = texts::themes::FEW_COLORS;
const NO_ANSWER: &str = texts::themes::UNKNOWN_BACKGROUND;
/// The themes keep at least this many rows, before anything else is left out.
const FEW_ROWS: usize = 6;
/// The same before the explanation of the line for the settings.
const MOST_ROWS: usize = 11;

pub fn draw_themes(frame: &mut Frame<'_>, app: &App) {
    let Some(list) = &app.theme_list else {
        return;
    };
    let screen = frame.area();
    let width = screen.width.saturating_sub(2).min(WIDTH);
    let choice = app.themes.choice();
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
    // The line that keeps the theme, and what to do with it.
    let line = app.themes.line(app.shown_theme());
    let keeps = usize::from(line.is_some());
    let mut explained = Vec::new();
    if line.is_some() {
        explained.push(String::new());
        let place = app.themes.place();
        let text = format!("This lasts until you quit. To keep it, {place}");
        explained.extend(wrap(&text, room));
    }
    let count = app.themes.list().count();
    // The edges, the switch, and a free line above the keys. The last line of the screen stays
    // free for what is said after copying.
    let most = usize::from(screen.height.saturating_sub(3)).saturating_sub(4);
    let themes = count.min(FEW_ROWS);
    let more = count.min(MOST_ROWS);
    if more + above.len() + below.len() + explained.len() + keeps > most {
        below.clear();
    }
    if more + above.len() + explained.len() + keeps > most {
        explained.clear();
    }
    if themes + above.len() + keeps > most {
        above.clear();
    }
    let line = line.filter(|_| themes < most);
    below.extend(explained);
    let last = below.len() + usize::from(line.is_some());
    let height = (count + above.len() + last).min(most) + 4;
    let x = screen.right().saturating_sub(width + 1);
    let area = Rect::new(x, 1, width, height as u16).intersection(screen);
    let inner = find::draw_box(frame, app, texts::themes::TITLE, area, Area::Themes);
    let mut rows = inner.rows();
    if let Some(place) = rows.next() {
        let check = if choice.follows { "[x] " } else { "[ ] " };
        let mut switch = vec![check.fg(theme::DONE).bold()];
        switch.extend(style::action("a", texts::themes::FOLLOW_BUTTON));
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
    let last = rows.split_off(rows.len().saturating_sub(last));
    let below = below.into_iter().map(|text| text.fg(theme::SECONDARY));
    let line = line.map(|line| cut(&line, room).fg(theme::CODE));
    for (text, place) in below.chain(line).zip(last) {
        frame.render_widget(Line::from(text), place);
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
    let mut hints = vec![
        ("enter", texts::themes::USE_HINT),
        ("esc", texts::windows::BACK_HINT),
        ("\u{2191}\u{2193}", texts::windows::MOVE_HINT),
    ];
    if keeps > 0 {
        hints.insert(1, ("y", texts::themes::COPY_HINT));
    }
    draw_keys(frame, app, area, area.width, &hints);
}

/// What is special about a theme, such as "yours ✓ dark".
fn marks(app: &App, theme: &Theme) -> String {
    let choice = app.themes.choice();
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
