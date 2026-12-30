//! The button that copies a block of code.

use super::BAR;
use super::layout::Spans;
use crate::selection::{decoration, left_out};
use crate::theme;
use choreographer_core::text::is_unsafe;
use ratatui::style::{Style, Stylize};
use ratatui::text::Span;

/// A line of its own, so that it covers no code. `style` marks the button.
pub fn button(style: Style, room: usize) -> Spans {
    let name = match room {
        0..6 => &"Copy"[..room.min(4)],
        _ => " Copy ",
    };
    let style = style.fg(theme::TEXT).bg(theme::BUTTON);
    vec![
        left_out(),
        decoration(BAR.fg(theme::CODE)),
        Span::styled(name, style),
    ]
}

/// Finds code in the text as it was written. The code lost its tabs before it was parsed, and what
/// is before it in each line, such as the indentation of a list. `first` is the number of its first
/// line.
pub fn as_written(written: &str, first: usize, code: &str) -> String {
    let mut written = written.split('\n').skip(first);
    let lines = code.split('\n').map(|line| {
        let whole = written.next().unwrap_or_default();
        let whole = whole.replace(|c| c != '\t' && is_unsafe(c), "");
        let mut starts = whole.char_indices().map(|(at, _)| at).chain([whole.len()]);
        let found = starts.find(|at| whole[*at..].replace('\t', "    ") == line);
        found.map_or_else(|| line.to_owned(), |at| whole[at..].to_owned())
    });
    lines.collect::<Vec<_>>().join("\n")
}
