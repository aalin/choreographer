//! Breaks formatted text into lines, and puts tables into the available width.

use crate::selection::{decoration, is_line_break, line_break};
use crate::theme;
use pulldown_cmark::Alignment;
use ratatui::style::{Style, Stylize};
use ratatui::text::Span;
use unicode_segmentation::UnicodeSegmentation;

pub type Spans = Vec<Span<'static>>;

/// Between the columns of a table.
const SEPARATOR: &str = " \u{2502} ";
/// Longer words may be broken to keep a table together.
const WORD: usize = 16;

/// What a terminal shows as one character.
#[derive(Clone, Copy)]
struct Symbol<'a> {
    text: &'a str,
    style: Style,
    width: usize,
}

impl Symbol<'_> {
    fn is_space(&self) -> bool {
        self.text == " "
    }
}

fn symbols<'a>(spans: &'a [Span<'static>]) -> Vec<Symbol<'a>> {
    let symbols = spans.iter().flat_map(|span| {
        span.content.graphemes(true).map(|text| Symbol {
            text,
            style: span.style,
            width: Span::raw(text).width(),
        })
    });
    symbols.collect()
}

fn joined(symbols: &[Symbol<'_>]) -> Spans {
    let parts = symbols.chunk_by(|one, other| one.style == other.style);
    let spans = parts.map(|part| {
        let text: String = part.iter().map(|symbol| symbol.text).collect();
        Span::styled(text, part[0].style)
    });
    spans.collect()
}

fn columns(symbols: &[Symbol<'_>]) -> usize {
    symbols.iter().map(|symbol| symbol.width).sum()
}

fn trimmed<'a, 'b>(symbols: &'b [Symbol<'a>]) -> &'b [Symbol<'a>] {
    let end = symbols.iter().rposition(|symbol| !symbol.is_space());
    &symbols[..end.map_or(0, |end| end + 1)]
}

pub fn width(spans: &[Span<'_>]) -> usize {
    spans.iter().map(Span::width).sum()
}

/// Breaks text into lines of at most `width` columns, between words if possible.
pub fn wrap(spans: &[Span<'static>], width: usize) -> Vec<Spans> {
    let symbols = symbols(spans);
    let width = width.max(1);
    let mut lines = Vec::new();
    let mut line = Vec::new();
    let mut used = 0;
    for word in symbols.split_inclusive(Symbol::is_space) {
        let size = columns(trimmed(word));
        if !line.is_empty() && used + size > width {
            let mut full = joined(trimmed(&line));
            full.push(line_break(true));
            lines.push(full);
            line.clear();
            used = 0;
        }
        for symbol in word {
            // Only a word that is too long for a line gets here with a full one.
            if used > 0 && used + symbol.width > width && !symbol.is_space() {
                let mut full = joined(&line);
                full.push(line_break(false));
                lines.push(full);
                line.clear();
                used = 0;
            }
            line.push(*symbol);
            used += symbol.width;
        }
    }
    lines.push(joined(trimmed(&line)));
    lines
}

/// Breaks a line of code. It keeps its spaces, and an arrow marks the lines that follow.
pub fn wrap_code(spans: &[Span<'static>], width: usize) -> Vec<Spans> {
    const MARK: &str = "\u{21b3} ";
    let symbols = symbols(spans);
    let mut lines = Vec::new();
    let mut start = 0;
    loop {
        let mark = if start == 0 { "" } else { MARK };
        let room = width.saturating_sub(mark.chars().count());
        let mut used = 0;
        let rest = &symbols[start..];
        let fits = rest.iter().take_while(|symbol| {
            used += symbol.width;
            used <= room
        });
        // At least one, or it would never end.
        let end = start + fits.count().max(1).min(rest.len());
        let mut spans = joined(&symbols[start..end]);
        if !mark.is_empty() {
            spans.insert(0, decoration(mark.fg(theme::SECONDARY)));
        }
        start = end;
        if start >= symbols.len() {
            lines.push(spans);
            return lines;
        }
        spans.push(line_break(false));
        lines.push(spans);
    }
}

/// Draws a table, whose first row is the heading. If its columns do not fit, every row becomes a
/// list of its values with their names. Returns the number of the row with each line.
pub fn table(
    alignments: &[Alignment],
    mut rows: Vec<Vec<Spans>>,
    room: usize,
) -> Vec<(usize, Spans)> {
    let count = rows.iter().map(Vec::len).max().unwrap_or(0);
    if count == 0 {
        return Vec::new();
    }
    for cell in rows.iter_mut().take(1).flatten() {
        for span in cell {
            span.style = span.style.bold();
        }
    }
    let widest = |measure: &dyn Fn(&Spans) -> usize| -> Vec<usize> {
        let column = |index| rows.iter().filter_map(move |row| row.get(index));
        let widths = (0..count).map(|index| column(index).map(measure).max().unwrap_or(0).max(1));
        widths.collect()
    };
    let wanted = widest(&|cell| width(cell));
    let needed = widest(&|cell| {
        let symbols = symbols(cell);
        let words = symbols.split(Symbol::is_space).map(columns);
        words.max().unwrap_or(0).min(WORD)
    });
    let room_for_text = room.saturating_sub((count - 1) * SEPARATOR.chars().count());
    if needed.iter().sum::<usize>() > room_for_text {
        return records(&rows, room);
    }
    let mut widths = needed;
    // The column that lacks most grows first.
    for _ in widths.iter().sum()..room_for_text {
        let lacks = |index: &usize| wanted[*index].saturating_sub(widths[*index]);
        let Some(index) = (0..count).rev().max_by_key(lacks).filter(|i| lacks(i) > 0) else {
            break;
        };
        widths[index] += 1;
    }
    let is_tight = widths == wanted;
    let mut lines = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        // Without a line, it would not be clear where a row of several lines ends.
        if index == 1 || (index > 1 && !is_tight) {
            let parts: Vec<_> = widths.iter().map(|w| "\u{2500}".repeat(*w)).collect();
            let line = parts.join("\u{2500}\u{253c}\u{2500}");
            lines.push((index - 1, vec![line.fg(theme::SECONDARY)]));
        }
        let cells = widths.iter().enumerate();
        let cells = cells.map(|(index, width)| row.get(index).map(|cell| wrap(cell, *width)));
        let cells: Vec<_> = cells.map(Option::unwrap_or_default).collect();
        for line in 0..cells.iter().map(Vec::len).max().unwrap_or(0) {
            let mut spans = Vec::new();
            for (index, cell) in cells.iter().enumerate() {
                if index > 0 {
                    spans.push(SEPARATOR.fg(theme::SECONDARY));
                }
                let mut text = cell.get(line).cloned().unwrap_or_default();
                // The other columns are between its lines.
                text.retain(|span| !is_line_break(span));
                let free = widths[index].saturating_sub(width(&text));
                let left = match alignments.get(index) {
                    Some(Alignment::Right) => free,
                    Some(Alignment::Center) => free / 2,
                    _ => 0,
                };
                spans.push(" ".repeat(left).into());
                spans.extend(text);
                if index + 1 < count {
                    spans.push(" ".repeat(free - left).into());
                }
            }
            lines.push((index, spans));
        }
    }
    lines
}

fn records(rows: &[Vec<Spans>], room: usize) -> Vec<(usize, Spans)> {
    const INDENT: usize = 2;
    let (names, rows) = rows.split_at(1);
    let mut lines = Vec::new();
    // Without any row, the names are all there is.
    let (first, rows) = if rows.is_empty() {
        (0, names)
    } else {
        (1, rows)
    };
    for (index, row) in (first..).zip(rows) {
        if index > first {
            let line = "\u{2500}".repeat(room).fg(theme::SECONDARY);
            lines.push((index - 1, vec![line]));
        }
        for (column, cell) in row.iter().enumerate().filter(|(_, cell)| !cell.is_empty()) {
            let name = names[0].get(column).filter(|name| !name.is_empty());
            let mut spans = Vec::new();
            if let Some(name) = name.filter(|name| *name != cell) {
                spans.extend(name.iter().cloned());
                spans.push(": ".bold());
            }
            spans.extend(cell.iter().cloned());
            for (part, mut line) in wrap(&spans, room.saturating_sub(INDENT))
                .into_iter()
                .enumerate()
            {
                if part > 0 {
                    line.insert(0, decoration(" ".repeat(INDENT)));
                }
                lines.push((index, line));
            }
        }
    }
    lines
}
