//! The search for a task, above everything else.

use super::{SELECTED, cut, draw_background, draw_keys, draw_scrollbar, style};
use crate::app::App;
use crate::app::finding::{Find, Row};
use crate::mouse::{Area, Target};
use crate::theme;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Clear;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

/// Longer lines are hard to read.
const WIDTH: u16 = 100;
const HEIGHT: u16 = 16;
/// Below this width, a state is only its symbol.
const NARROW: usize = 50;
/// The part of a description starts below the title.
const INDENT: usize = 4;

pub fn draw_find(frame: &mut Frame<'_>, app: &App) {
    let Some(find) = &app.find else {
        return;
    };
    let screen = frame.area();
    let height = (screen.height * 2 / 3).max(HEIGHT);
    let (area, inner) = draw_panel(frame, app, "Find a task", height, Area::Find);
    if !find.is_empty() {
        let title = Rect::new(area.x + 1, area.y, area.width.saturating_sub(2), 1);
        let title = title.intersection(area);
        let count = format!(" {} found ", find.rows.len()).fg(theme::TEXT);
        frame.render_widget(Line::from(count).right_aligned(), title);
    }

    let [field, note, list] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(inner);
    let input = Style::new().bg(theme::INPUT).fg(theme::TEXT);
    frame.buffer_mut().set_style(field, input);
    frame.render_widget(style::key("/"), field);
    // The last column is for the cursor.
    let text = Rect::new(field.x + 3, field.y, field.width.saturating_sub(4), 1);
    let text = text.intersection(field);
    if !text.is_empty() {
        find.editor.draw(frame, text, true);
    }
    app.hits.borrow_mut().add_area(field, Area::FindText);
    let words = cut(&explanation(find), note.width.into());
    frame.render_widget(Line::from(words.fg(theme::SECONDARY)), note);
    draw_rows(frame, app, find, list);
    let hints = [
        ("enter", "go to it"),
        ("\u{2191}\u{2193}", "move"),
        ("esc", "close"),
    ];
    draw_keys(frame, app, area, area.width, &hints);
}

/// The width of a panel that covers everything else.
pub fn width(screen: Rect) -> u16 {
    screen.width.saturating_sub(4).min(WIDTH)
}

/// Draws an empty panel above everything else, and hides that from the mouse. Returns the whole
/// panel and what is inside.
pub fn draw_panel(
    frame: &mut Frame<'_>,
    app: &App,
    title: &str,
    height: u16,
    kind: Area,
) -> (Rect, Rect) {
    let screen = frame.area();
    app.hits.borrow_mut().cover_all(screen);
    // What was there before stays visible around it.
    let width = width(screen);
    let height = height.min(screen.height.saturating_sub(2));
    let area = Rect::new((screen.width - width) / 2, 1, width, height).intersection(screen);
    let around = Rect::new(
        area.x.saturating_sub(1),
        area.y,
        area.width + 2,
        area.height + 1,
    );
    let around = around.intersection(screen);
    frame.render_widget(Clear, around);
    let free = Style::new().bg(theme::BACKGROUND).fg(theme::TEXT);
    frame.buffer_mut().set_style(around, free);
    let inner = draw_background(frame, area, true);
    app.hits.borrow_mut().add_area(area, kind);
    let place = Rect::new(area.x + 1, area.y, area.width.saturating_sub(2), 1);
    let title = Line::from(style::focused_title(title));
    frame.render_widget(title, place.intersection(area));
    (area, inner)
}

/// What the results are.
fn explanation(find: &Find) -> String {
    match find.state {
        Some(state) => format!("{state}: tasks in this state, then titles with this word"),
        None if find.is_empty() => {
            "Last seen, then running and next. Type a number or words".into()
        }
        None => "States work too: running, next, on hold, review, failed, merged".into(),
    }
}

fn draw_rows(frame: &mut Frame<'_>, app: &App, find: &Find, area: Rect) {
    if find.rows.is_empty() {
        let text = match find.is_empty() {
            true => "Nothing runs or comes next. Type to find other tasks",
            false => "No task matches. Try fewer letters or another word",
        };
        let text = cut(text, area.width.into());
        frame.render_widget(Line::from(text), area);
        return;
    }
    let visible = usize::from(area.height);
    let sizes: Vec<_> = find.rows.iter().map(height).collect();
    let mut rows = find.rows.iter();
    let chosen = rows.position(|row| Some(row.selection) == find.chosen);
    let mut top = find.top.get().min(sizes.len() - 1);
    if let Some(chosen) = chosen {
        top = top.min(chosen);
        while top < chosen && sizes[top..=chosen].iter().sum::<usize>() > visible {
            top += 1;
        }
    }
    // Nothing stays free at the end.
    while top > 0 && sizes[top - 1..].iter().sum::<usize>() <= visible {
        top -= 1;
    }
    find.top.set(top);
    let mut y = area.y;
    for row in &find.rows[top..] {
        let place = Rect::new(area.x, y, area.width, height(row) as u16).intersection(area);
        if place.is_empty() {
            break;
        }
        let is_chosen = Some(row.selection) == find.chosen;
        if is_chosen {
            let style = Style::new().bg(theme::SELECTED);
            frame.buffer_mut().set_style(place, style);
        }
        let lines = lines(row, is_chosen, area.width.into());
        for (line, place) in lines.into_iter().zip(place.rows()) {
            frame.render_widget(line, place);
        }
        app.hits
            .borrow_mut()
            .add(place, Target::Show(row.selection));
        y += place.height;
    }
    let first = sizes[..top].iter().sum();
    draw_scrollbar(frame, area, first, visible, sizes.iter().sum());
}

/// How many lines a result needs.
fn height(row: &Row) -> usize {
    1 + usize::from(row.found.excerpt.is_some())
}

fn lines(row: &Row, is_chosen: bool, width: usize) -> Vec<Line<'static>> {
    let bar = if is_chosen { SELECTED } else { " " };
    let mut spans = vec![bar.fg(theme::ACCENT)];
    if let Some(number) = row.number {
        let color = match row.found.number {
            true => theme::HEADING,
            false => theme::NUMBER,
        };
        spans.push(format!("{number} ").fg(color).bold());
    }
    let state = match width {
        ..NARROW => row.state.symbol().to_owned(),
        _ => cut(&row.state.text(), width * 2 / 5),
    };
    let state = state.fg(row.state.color());
    let columns = |spans: &[Span<'_>]| spans.iter().map(Span::width).sum::<usize>();
    let room = width.saturating_sub(columns(&spans) + state.width() + 2);
    spans.extend(marked(&row.title, &row.found.title, room, theme::TEXT));
    let free = width.saturating_sub(columns(&spans) + state.width());
    spans.push(" ".repeat(free).into());
    spans.push(state);
    let mut lines = vec![Line::from(spans)];
    if let Some(excerpt) = &row.found.excerpt {
        let room = width.saturating_sub(INDENT);
        let mut spans = vec![bar.fg(theme::ACCENT), " ".repeat(INDENT - 1).into()];
        spans.extend(marked(
            &excerpt.text,
            &excerpt.marks,
            room,
            theme::SECONDARY,
        ));
        lines.push(Line::from(spans));
    }
    lines
}

/// A text in one line with the letters that matched. If it is too long, the part with the first
/// of them is shown.
fn marked(
    text: &str,
    marks: &[Range<usize>],
    width: usize,
    color: theme::Color,
) -> Vec<Span<'static>> {
    // What the user sees as one character is marked as a whole.
    let pieces = text.grapheme_indices(true).map(|(start, piece)| {
        let end = start + piece.len();
        let is_marked = marks
            .iter()
            .any(|mark| mark.start < end && start < mark.end);
        let piece = match piece.contains(char::is_control) {
            true => " ",
            false => piece,
        };
        (piece, Span::raw(piece).width(), is_marked)
    });
    let pieces: Vec<_> = pieces.collect();
    let columns = |range: Range<usize>| pieces[range].iter().map(|piece| piece.1).sum::<usize>();
    let (mut start, mut end) = (0, pieces.len());
    if columns(0..end) > width {
        let first = pieces.iter().position(|piece| piece.2).unwrap_or(0);
        let marked = pieces[first..].iter().take_while(|piece| piece.2).count();
        if columns(0..first + marked) >= width {
            // Some words before it say what it is about.
            start = first;
            while start > 0 && columns(start - 1..first) <= width / 3 {
                start -= 1;
            }
            // The end is worth more than free space.
            while start > 0 && columns(start - 1..end) < width {
                start -= 1;
            }
        }
        let cut = usize::from(start > 0);
        if columns(start..end) + cut > width {
            while end > start && columns(start..end) + cut + 1 > width {
                end -= 1;
            }
        }
    }
    let plain = Style::new().fg(color);
    let strong = Style::new().fg(theme::HEADING).bold();
    let more = || Span::styled("\u{2026}", plain);
    let mut spans = Vec::new();
    spans.extend((start > 0 && width > 0).then(more));
    for part in pieces[start..end].chunk_by(|one, other| one.2 == other.2) {
        let text: String = part.iter().map(|piece| piece.0).collect();
        spans.push(Span::styled(text, if part[0].2 { strong } else { plain }));
    }
    spans.extend((end < pieces.len() && width > usize::from(start > 0)).then(more));
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_text_shows_the_part_that_matches() {
        let text = "日本語 and many words before the größe that matters, and more";
        let start = text.find("größe").unwrap();
        let mark = start..start + "größe".len();
        for width in 0..80 {
            let spans = marked(text, std::slice::from_ref(&mark), width, theme::TEXT);
            let used: usize = spans.iter().map(Span::width).sum();
            assert!(used <= width, "{used} of {width}");
            if width >= 12 {
                let mut spans = spans.iter();
                assert!(spans.any(|span| span.content == "größe"), "{width}");
            }
        }
    }
}
