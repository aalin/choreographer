//! Sentences that name a key, such as "Press o". The key looks like all others, and is a button.

use super::{cut, key, style};
use crate::app::App;
use crate::mouse::Target;
use crate::theme;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use std::ops::Range;

/// An explanation with less room says nothing.
const LEAST: usize = 20;

/// Where a line names a key that can be pressed, and the last word of the line. `before` is the
/// last word of the line above.
fn key_in<'a>(line: &'a str, mut before: &'a str) -> (Option<Range<usize>>, &'a str) {
    let mut found = None;
    let mut start = 0;
    for word in line.split_inclusive(' ') {
        let word_start = start;
        start += word.len();
        let word = word.trim_end();
        let name = word.trim_end_matches(['.', ',']);
        if before.eq_ignore_ascii_case("press") && key(name).is_some() {
            found = Some(word_start..word_start + name.len());
        }
        if !word.is_empty() {
            before = word;
        }
    }
    (found, before)
}

/// Colors lines that were wrapped already. The spaces around a key belong to its button, so the
/// text keeps its width.
pub fn lines(app: &App, text: &[String], style: Style) -> Vec<Line<'static>> {
    let mut before = "";
    let mut lines = Vec::new();
    for line in text {
        let (found, last) = key_in(line, before);
        before = last;
        // There may be nothing to open.
        let works = |name: &str| name != "o" || app.next_decision().is_some();
        let Some(name) = found.filter(|name| works(&line[name.clone()])) else {
            lines.push(Span::styled(line.clone(), style).into());
            continue;
        };
        let start = name.start - usize::from(line[..name.start].ends_with(' '));
        let end = name.end + usize::from(line[name.end..].starts_with(' '));
        lines.push(Line::from(vec![
            Span::styled(line[..start].to_owned(), style),
            Span::styled(line[start..end].to_owned(), style::key("").style).bg(theme::BUTTON),
            Span::styled(line[end..].to_owned(), style),
        ]));
    }
    lines
}

/// Makes the keys of lines from [`lines`] react, where they are drawn.
pub fn add_buttons(app: &App, lines: &[Line<'_>], area: Rect) {
    let look = style::key("").style.bg(theme::BUTTON);
    for (row, line) in area.rows().zip(lines) {
        let mut x = row.x;
        for span in &line.spans {
            let width = span.width() as u16;
            let place = Rect::new(x, row.y, width, 1).intersection(row);
            x = x.saturating_add(width);
            if span.style == look
                && !place.is_empty()
                && let Some(key) = key(span.content.trim())
            {
                app.hits.borrow_mut().add(place, Target::Key(key));
            }
        }
    }
}

/// Makes a text fit into `room` columns. The explanation is shortened, and never the key that
/// comes after it.
pub fn fit(text: &str, room: usize) -> String {
    let columns = |text: &str| Span::raw(text).width();
    let (Some(name), _) = key_in(text, "") else {
        return cut(text, room);
    };
    if columns(text) <= room {
        return text.into();
    }
    let start = text[..name.start].rfind(". ").map_or(0, |end| end + 2);
    let (explanation, what) = (text[..start].trim_end(), &text[start..]);
    let short = format!("Press {}", &text[name]);
    for rest in [what, &short] {
        let left = room.saturating_sub(columns(rest) + 1);
        if left >= LEAST && !explanation.is_empty() {
            return format!("{} {rest}", cut(explanation, left));
        }
    }
    let fits = columns(what) <= room;
    cut(if fits { what } else { &short }, room)
}

/// The keys of a hint, such as `[ or ]`, with their names. Each of them is a button.
pub fn keys(name: &'static str) -> Vec<(&'static str, ratatui::crossterm::event::KeyEvent)> {
    let two = |one, first: KeyCode, other, second: KeyCode| {
        vec![(one, first.into()), (other, second.into())]
    };
    match name {
        "+ or -" => two("+", KeyCode::Char('+'), "-", KeyCode::Char('-')),
        "[ or ]" => two("[", KeyCode::Char('['), "]", KeyCode::Char(']')),
        "\u{2190} \u{2192}" => two("\u{2190}", KeyCode::Left, "\u{2192}", KeyCode::Right),
        "\u{2191}\u{2193}" => two("\u{2191}", KeyCode::Up, "\u{2193}", KeyCode::Down),
        "\u{2190}\u{2191}\u{2193}\u{2192}" => vec![
            ("\u{2190}", KeyCode::Left.into()),
            ("\u{2191}", KeyCode::Up.into()),
            ("\u{2193}", KeyCode::Down.into()),
            ("\u{2192}", KeyCode::Right.into()),
        ],
        "page up/down" => two("page up", KeyCode::PageUp, "down", KeyCode::PageDown),
        _ => key(name).map(|key| (name, key)).into_iter().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sentence_is_never_cut_before_its_key() {
        let text = "tasks 3, 4 and 5 have no instructions. Press m and ask the planner";
        assert_eq!(fit(text, 100), text);
        assert_eq!(
            fit(text, 50),
            "tasks 3, 4 and 5 have\u{2026} Press m and ask the planner"
        );
        for room in 7..text.len() {
            let fitted = fit(text, room);
            assert!(fitted.contains("Press m"), "{fitted:?} at {room}");
            assert!(Span::raw(&fitted).width() <= room, "{fitted:?} at {room}");
        }
        assert_eq!(
            fit("all are on hold. Select one and press H", 20),
            "Press H"
        );
    }
}
