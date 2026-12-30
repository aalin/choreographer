//! The search, above everything else.

use super::{SELECTED, cut, draw_background, draw_keys, draw_scrollbar, style};
use crate::app::App;
use crate::app::finding::{Find, Goal, Row};
use crate::app::scrollbars::Scrolled;
use crate::mouse::{Area, Target};
use crate::theme;
use choreographer_core::search::{Hit, Kind};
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
    let (area, inner) = draw_panel(frame, app, "Find", height, Area::Find);
    if !find.is_empty() {
        let title = Rect::new(area.x + 1, area.y, area.width.saturating_sub(2), 1);
        let title = title.intersection(area);
        let count = match find.hits.len() {
            0 => format!(" {} found ", find.rows.len()),
            // They can be further down.
            texts => format!(" {} tasks, {texts} texts ", find.rows.len()),
        };
        let count = count.fg(theme::TEXT);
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
    let width = width(screen);
    let height = height.min(screen.height.saturating_sub(2));
    let area = Rect::new((screen.width - width) / 2, 1, width, height).intersection(screen);
    (area, draw_box(frame, app, title, area, kind))
}

/// The same at any place. Returns what is inside.
pub fn draw_box(frame: &mut Frame<'_>, app: &App, title: &str, area: Rect, kind: Area) -> Rect {
    let screen = frame.area();
    app.hits.borrow_mut().cover_all(screen);
    // What was there before stays visible around it.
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
    inner
}

/// What the results are.
fn explanation(find: &Find) -> String {
    match find.state {
        Some(state) => format!("{state}: tasks in this state, then titles with this word"),
        None if find.is_empty() => {
            "Last seen, then running and next. Type a number or words".into()
        }
        None => "States work too: running, next, on hold, paused, review, failed, merged".into(),
    }
}

/// A part of the list.
enum Item<'a> {
    Task(&'a Row),
    Heading(Kind),
    Text(&'a Hit),
}

impl Item<'_> {
    fn goal(&self) -> Option<Goal> {
        match self {
            Self::Task(row) => Some(Goal::Show(row.selection)),
            Self::Heading(_) => None,
            Self::Text(hit) => Some(Goal::of(hit)),
        }
    }

    /// How many lines it needs.
    fn height(&self) -> usize {
        match self {
            Self::Task(row) => 1 + usize::from(row.found.excerpt.is_some()),
            Self::Heading(_) | Self::Text(_) => 1,
        }
    }
}

/// The tasks, and below them the other texts by their kind.
fn items(find: &Find) -> Vec<Item<'_>> {
    let mut items: Vec<_> = find.rows.iter().map(Item::Task).collect();
    for hits in find.hits.chunk_by(|one, other| one.kind == other.kind) {
        items.push(Item::Heading(hits[0].kind));
        items.extend(hits.iter().map(Item::Text));
    }
    items
}

/// What each part of the list leads to, and how many lines it needs.
pub fn heights(find: &Find) -> Vec<(Option<Goal>, usize)> {
    let items = items(find).into_iter();
    items.map(|item| (item.goal(), item.height())).collect()
}

fn draw_rows(frame: &mut Frame<'_>, app: &App, find: &Find, area: Rect) {
    let items = items(find);
    if items.is_empty() {
        let text = match find.is_empty() {
            true => "Nothing runs or comes next. Type to find other tasks and texts",
            false if find.is_waiting() => "No task matches. Looking in all other texts...",
            false => "No task matches. No other text does, either. Try fewer letters",
        };
        let text = cut(text, area.width.into());
        frame.render_widget(Line::from(text), area);
        return;
    }
    let visible = usize::from(area.height);
    let sizes: Vec<_> = items.iter().map(Item::height).collect();
    let is_chosen = |item: &Item<'_>| item.goal().is_some() && item.goal() == find.chosen;
    let mut top = find.top.get().min(sizes.len() - 1);
    if let Some(chosen) = items.iter().position(is_chosen) {
        // The heading above it is worth seeing, too.
        let has_heading = chosen > 0 && matches!(items[chosen - 1], Item::Heading(_));
        top = top.min(chosen - usize::from(has_heading));
        while top < chosen && sizes[top..=chosen].iter().sum::<usize>() > visible {
            top += 1;
        }
    }
    // Nothing stays free at the end.
    while top > 0 && sizes[top - 1..].iter().sum::<usize>() <= visible {
        top -= 1;
    }
    find.top.set(top);
    let width = area.width.into();
    let mut y = area.y;
    for item in &items[top..] {
        let place = Rect::new(area.x, y, area.width, item.height() as u16).intersection(area);
        if place.is_empty() {
            break;
        }
        let is_chosen = is_chosen(item);
        if is_chosen {
            let style = Style::new().bg(theme::SELECTED);
            frame.buffer_mut().set_style(place, style);
        }
        let lines = match item {
            Item::Task(row) => lines(row, is_chosen, width),
            Item::Heading(kind) => {
                let style = Style::new().bg(theme::SECTION);
                frame.buffer_mut().set_style(place, style);
                let title = cut(&format!(" {kind:?}"), width);
                vec![title.fg(theme::HEADING).bold().into()]
            }
            Item::Text(hit) => vec![text_line(hit, is_chosen, (app.clock)(), width)],
        };
        for (line, place) in lines.into_iter().zip(place.rows()) {
            frame.render_widget(line, place);
        }
        if let Some(goal) = item.goal() {
            app.hits.borrow_mut().add(place, Target::Found(goal));
        }
        y += place.height;
    }
    let first = sizes[..top].iter().sum();
    find.visible.set(visible);
    let lines = [first, visible, sizes.iter().sum()];
    draw_scrollbar(frame, &app.hits, Scrolled::Find, area, lines);
}

/// The passage of a text, with its task before it and its age at the end.
fn text_line(hit: &Hit, is_chosen: bool, now: i64, width: usize) -> Line<'static> {
    let bar = if is_chosen { SELECTED } else { " " };
    let mut spans = vec![bar.fg(theme::ACCENT)];
    if let Some(task) = hit.task {
        spans.push(format!("{} ", task.0).fg(theme::NUMBER).bold());
    }
    let age = match width {
        ..NARROW => String::new(),
        _ => format!("  {}", age(now - hit.at)),
    };
    let columns = |spans: &[Span<'_>]| spans.iter().map(Span::width).sum::<usize>();
    let room = width.saturating_sub(columns(&spans) + age.len());
    spans.extend(marked(&hit.passage, &hit.marks, room, theme::TEXT));
    let free = width.saturating_sub(columns(&spans) + age.len());
    spans.push(" ".repeat(free).into());
    spans.push(age.fg(theme::SECONDARY));
    spans.into()
}

/// How long ago something was, given in milliseconds.
pub fn age(milliseconds: i64) -> String {
    let minutes = milliseconds / 60_000;
    match minutes {
        ..1 => "now".into(),
        1..120 => format!("{minutes} min ago"),
        120..2880 => format!("{} h ago", minutes / 60),
        _ => format!("{} days ago", minutes / 1440),
    }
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
