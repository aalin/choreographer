//! The list of the color themes. It is small and at the right edge, so that the rest of the screen
//! shows how a theme looks.

use super::{cut, draw_keys, find, wrap};
use crate::app::App;
use crate::mouse::{Area, Target};
use crate::theme;
use crate::view::style::CURRENT;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::Line;

const WIDTH: u16 = 38;
const FEW_COLORS: &str =
    "Themes need 24-bit colors. This terminal shows fewer, so all of them look the same here.";

pub fn draw_themes(frame: &mut Frame<'_>, app: &App) {
    let Some(list) = &app.theme_list else {
        return;
    };
    let screen = frame.area();
    let width = screen.width.saturating_sub(2).min(WIDTH);
    let note = match app.pulse.has_shades {
        true => Vec::new(),
        false => wrap(FEW_COLORS, usize::from(width).saturating_sub(2)),
    };
    let themes = theme::all();
    // The title, the line for the keys, and a free line above it.
    let height = (themes.len() + note.len() + 3) as u16;
    let height = height.min(screen.height.saturating_sub(2));
    let x = screen.right().saturating_sub(width + 1);
    let area = Rect::new(x, 1, width, height).intersection(screen);
    let inner = find::draw_box(frame, app, "Themes", area, Area::Themes);
    let mut rows = inner.rows();
    for (line, place) in note.into_iter().zip(&mut rows) {
        frame.render_widget(Line::from(line.fg(theme::WARNING)), place);
    }
    let rows: Vec<_> = rows.collect();
    // The current row stays visible.
    let first = (list.row + 1).saturating_sub(rows.len());
    for ((row, one), place) in themes.iter().enumerate().skip(first).zip(rows) {
        let is_current = row == list.row;
        if is_current {
            let style = Style::new().bg(theme::SELECTED);
            frame.buffer_mut().set_style(place, style);
        }
        let mark = if is_current { CURRENT } else { " " };
        let name = format!("{mark} {}", one.name);
        frame.render_widget(Line::from(cut(&name, place.width.into()).bold()), place);
        if one.id == app.theme.id {
            let used = Line::from("\u{2713} in use ".fg(theme::DONE)).right_aligned();
            frame.render_widget(used, place);
        }
        app.hits.borrow_mut().add(place, Target::Theme(row));
    }
    let hints = [
        ("enter", "keep"),
        ("\u{2191}\u{2193}", "move"),
        ("esc", "back"),
    ];
    draw_keys(frame, app, area, area.width, &hints);
}

#[cfg(test)]
mod tests;
