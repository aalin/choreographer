//! The list of the changed files with their functions, at the right edge above the diff.

use super::{cut, draw_keys, draw_scrollbar, find};
use crate::app::App;
use crate::app::scrollbars::Scrolled;
use crate::mouse::{Area, Target};
use crate::review::outline::{Change, Entry};
use crate::theme;
use crate::view::style::CURRENT;
use choreographer_texts::tui as texts;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;

const WIDTH: u16 = 76;

pub fn draw_files(frame: &mut Frame<'_>, app: &App) {
    let Some((list, reviewing)) = app.files.as_ref().zip(app.diff()) else {
        return;
    };
    let entries = reviewing.entries();
    let chosen = list.chosen(reviewing, &entries);
    let screen = frame.area();
    let width = screen.width.saturating_sub(2).min(WIDTH);
    // As high as possible from the start, because functions can arrive.
    let height = screen.height.saturating_sub(2);
    let x = screen.right().saturating_sub(width + 1);
    let area = Rect::new(x, 1, width, height).intersection(screen);
    let inner = find::draw_box(frame, app, texts::files::TITLE, area, Area::Files);
    let visible = usize::from(inner.height);
    let last = entries.len().saturating_sub(visible);
    let top = list.top.get().min(last).min(chosen);
    let top = top.max((chosen + 1).saturating_sub(visible));
    list.top.set(top);
    list.visible.set(visible);
    // The signs of all numbers are below each other.
    let digits = |count: fn(&Entry) -> usize| {
        let most = entries.iter().map(count).max().unwrap_or(0);
        most.to_string().len() + 1
    };
    let digits = [digits(|entry| entry.added), digits(|entry| entry.removed)];
    for ((index, entry), place) in entries.iter().enumerate().skip(top).zip(inner.rows()) {
        if index == chosen {
            let style = Style::new().bg(theme::SELECTED);
            frame.buffer_mut().set_style(place, style);
        }
        let line = line(entry, index == chosen, digits, place.width.into());
        frame.render_widget(line, place);
        // The row stays the same when functions arrive.
        app.hits.borrow_mut().add(place, Target::File(entry.row));
    }
    let part = [top, visible, entries.len()];
    draw_scrollbar(frame, &app.hits, Scrolled::Files, inner, part);
    let hints = [
        ("enter", texts::windows::GO_TO_IT_HINT),
        ("\u{2191}\u{2193}", texts::windows::MOVE_HINT),
        ("esc", texts::windows::BACK_HINT),
    ];
    draw_keys(frame, app, area, area.width, &hints);
}

fn line(entry: &Entry, is_chosen: bool, digits: [usize; 2], width: usize) -> Line<'static> {
    let mark = if is_chosen { CURRENT } else { " " };
    let (sign, color) = match entry.change {
        Change::File => ("", theme::HEADING),
        Change::Added => ("  + ", theme::ADDED),
        Change::Changed => ("  ~ ", theme::WORKING),
        Change::Removed => ("  - ", theme::REMOVED),
    };
    let mut end = Vec::new();
    if entry.comments > 0 {
        let word = if entry.comments == 1 {
            "comment"
        } else {
            "comments"
        };
        end.push(format!(" {} {word}", entry.comments).fg(theme::USER));
    }
    for (sign, count, digits, color) in [
        ('+', entry.added, digits[0], theme::ADDED),
        ('-', entry.removed, digits[1], theme::REMOVED),
    ] {
        let number = match count {
            0 => String::new(),
            count => format!("{sign}{count}"),
        };
        end.push(format!(" {number:>digits$}").fg(color));
    }
    end.push(" ".into());
    let used: usize = end.iter().map(Span::width).sum();
    let room = width.saturating_sub(used + 1 + sign.len());
    let name = match entry.change {
        // The name of a file is at the end of its path.
        Change::File => cut_start(&entry.name, room).fg(color).bold(),
        _ => cut(&entry.name, room).fg(theme::TEXT),
    };
    let space = " ".repeat(room.saturating_sub(name.width()));
    let start = [
        mark.fg(theme::ACCENT),
        sign.fg(color).bold(),
        name,
        space.into(),
    ];
    Line::from_iter(start.into_iter().chain(end))
}

/// Like [`cut`], but keeps the end.
fn cut_start(text: &str, width: usize) -> String {
    let text = text.replace(choreographer_core::text::is_unsafe, " ");
    let columns = |text: &str| Span::raw(text).width();
    if columns(&text) <= width {
        return text;
    }
    let mut starts = text.grapheme_indices(true).map(|(start, _)| &text[start..]);
    let rest = starts.find(|rest| columns(rest) < width);
    rest.map_or(String::new(), |rest| format!("\u{2026}{rest}"))
}
