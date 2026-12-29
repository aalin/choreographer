//! The colors of changed code, in a review and in the output of an agent.

use crate::review::Marks;
use crate::selection::is_decoration;
use crate::theme::{self, Color};
use ratatui::text::{Line, Span};
use unicode_segmentation::UnicodeSegmentation;

/// How many spaces [`super::wrap`] shows for a tab.
const TAB: usize = 4;

/// Colors the lines that a line of code was broken into, apart from their decoration. `changed` is
/// the background of the words that changed.
pub fn mark(lines: &mut [Line<'static>], code: &str, marks: &Marks, changed: Color) {
    if marks.tokens.is_empty() && marks.changed.is_empty() {
        return;
    }
    let mut place = 0;
    let mut spaces = 0;
    for line in lines {
        for span in std::mem::take(&mut line.spans) {
            // An empty one says that the line goes on.
            if is_decoration(&span) || span.content.is_empty() {
                line.spans.push(span);
                continue;
            }
            for symbol in span.content.graphemes(true) {
                let mut style = span.style;
                let next = marks.tokens.partition_point(|t| t.range.end <= place);
                let token = marks.tokens.get(next);
                if let Some(token) = token.filter(|token| token.range.start <= place) {
                    style = style.fg(theme::syntax(token.kind));
                }
                if marks.changed.iter().any(|range| range.contains(&place)) {
                    style = style.bg(changed);
                }
                match line.spans.last_mut() {
                    Some(last) if last.style == style => last.content.to_mut().push_str(symbol),
                    _ => line.spans.push(Span::styled(symbol.to_owned(), style)),
                }
                // A tab became several spaces.
                if code.as_bytes().get(place) == Some(&b'\t') {
                    spaces += 1;
                    if spaces == TAB {
                        (place, spaces) = (place + 1, 0);
                    }
                } else {
                    place += symbol.len();
                }
            }
        }
    }
}
