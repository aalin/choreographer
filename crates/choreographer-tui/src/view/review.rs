//! Finished work, and the user's comments on it.

use super::wrap;
use crate::app::App;
use crate::mouse::{Pane, Target};
use crate::review::{Kind, Reviewing};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::Line;
use ratatui::widgets::{Block, Paragraph};

/// The columns for a line number and the sign of a change.
const MARGIN: usize = 8;

pub fn draw_review(frame: &mut Frame<'_>, app: &App, reviewing: &Reviewing, area: Rect) {
    let title = app.selected().map(|a| format!("#{} {}", a.id.0, a.title));
    let title = title.unwrap_or_default();
    let file = reviewing.file(reviewing.cursor);
    let title = match file {
        Some(file) => format!(" {title}: {file} "),
        None => format!(" {title} "),
    };
    let block = Block::bordered().title(title);
    let inner = block.inner(area);
    let (width, height) = (inner.width as usize, inner.height as usize);

    // Only what can be visible is wrapped, because a diff can be very long.
    let cursor = reviewing.cursor;
    let mut top = reviewing.top.get().min(cursor);
    let mut used = 0;
    for index in (top..=cursor).rev() {
        used += row_with_comment(reviewing, index, width).len();
        if used > height && index < cursor {
            top = index + 1;
            break;
        }
    }
    // Do not leave space below the last row if there is something above.
    let mut lines = Vec::new();
    for index in top..reviewing.rows.len() {
        if lines.len() >= height {
            break;
        }
        let row = row_with_comment(reviewing, index, width);
        lines.extend(row.into_iter().map(|line| (index, line)));
    }
    while top > 0 && lines.len() < height {
        let row = row_with_comment(reviewing, top - 1, width);
        if row.len() + lines.len() > height {
            break;
        }
        top -= 1;
        lines.splice(0..0, row.into_iter().map(|line| (top, line)));
    }
    reviewing.top.set(top);

    let mut hits = app.hits.borrow_mut();
    hits.add_pane(area, Pane::Review);
    for (area, (index, _)) in inner.rows().zip(&lines) {
        hits.add(area, Target::Row(*index));
    }
    let lines: Vec<_> = lines.into_iter().map(|(_, line)| line).collect();
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn row_with_comment(reviewing: &Reviewing, index: usize, width: usize) -> Vec<Line<'static>> {
    let mut lines = row_lines(reviewing, index, width);
    if index == reviewing.cursor {
        lines = lines.into_iter().map(Line::reversed).collect();
    }
    if let Some(comment) = reviewing.comments.get(&index) {
        let comment = wrap(comment, width.saturating_sub(MARGIN + 2)).into_iter();
        lines.extend(comment.map(|line| {
            let bar = "\u{2503}";
            Line::from(format!("{:MARGIN$}{bar} {line}", "")).yellow()
        }));
    }
    lines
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
