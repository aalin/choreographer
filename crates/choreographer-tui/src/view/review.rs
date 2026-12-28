//! Finished work, and the user's comments on it.

use super::wrap;
use crate::review::{Kind, Reviewing};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::Line;
use ratatui::widgets::{Block, Paragraph};

/// The columns for a line number and the sign of a change.
const MARGIN: usize = 8;

pub fn draw_review(frame: &mut Frame<'_>, reviewing: &Reviewing, title: &str, area: Rect) {
    let file = reviewing.file(reviewing.cursor);
    let title = match file {
        Some(file) => format!(" {title}: {file} "),
        None => format!(" {title} "),
    };
    let block = Block::bordered().title(title);
    let inner = block.inner(area);
    let (width, height) = (inner.width as usize, inner.height as usize);

    // Only what can be visible, because a diff can be very long.
    let start = reviewing.cursor.saturating_sub(height);
    let end = (reviewing.cursor + height + 1).min(reviewing.rows.len());
    let mut lines = Vec::new();
    let mut cursor = 0;
    for index in start..end {
        if index == reviewing.cursor {
            cursor = lines.len();
        }
        let row = row_lines(reviewing, index, width);
        let row = row.into_iter();
        if index == reviewing.cursor {
            lines.extend(row.map(Line::reversed));
        } else {
            lines.extend(row);
        }
        if let Some(comment) = reviewing.comments.get(&index) {
            let comment = wrap(comment, width.saturating_sub(MARGIN + 2)).into_iter();
            lines.extend(comment.map(|line| {
                let bar = "\u{2503}";
                Line::from(format!("{:MARGIN$}{bar} {line}", "")).yellow()
            }));
        }
    }
    let first = cursor.saturating_sub(height / 2);
    let first = first.min(lines.len().saturating_sub(height));
    let lines = lines.split_off(first);
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn row_lines(reviewing: &Reviewing, index: usize, width: usize) -> Vec<Line<'static>> {
    let row = &reviewing.rows[index];
    let (sign, style) = match row.kind {
        Kind::Text => return plain(&row.text, width, Style::new()),
        Kind::Passed => return plain(&row.text, width, Style::new().fg(Color::Green)),
        Kind::Failed => return plain(&row.text, width, Style::new().fg(Color::Red)),
        Kind::File => {
            let mut lines = plain(&row.text, width, Style::new().bold());
            lines.insert(0, Line::default());
            return lines;
        }
        Kind::Hunk => return plain(&row.text, width, Style::new().fg(Color::Cyan)),
        Kind::Note => return plain(&row.text, width, Style::new().fg(Color::DarkGray)),
        Kind::Added => ('+', Style::new().fg(Color::Green)),
        Kind::Removed => ('-', Style::new().fg(Color::Red)),
        Kind::Context => (' ', Style::new()),
    };
    let number = row.number.map(|number| number.to_string());
    let mut margin = format!("{:>5} {sign} ", number.unwrap_or_default());
    let text = plain(&row.text, width.saturating_sub(MARGIN), style);
    let text = text.into_iter().map(|line| {
        let mut line = line;
        let empty = " ".repeat(MARGIN);
        let margin = std::mem::replace(&mut margin, empty);
        line.spans.insert(0, margin.dark_gray());
        line
    });
    text.collect()
}

/// An empty text is still a line.
fn plain(text: &str, width: usize, style: Style) -> Vec<Line<'static>> {
    let mut lines = wrap(text, width);
    if lines.is_empty() {
        lines.push(String::new());
    }
    let lines = lines.into_iter();
    lines.map(|line| Line::styled(line, style)).collect()
}
