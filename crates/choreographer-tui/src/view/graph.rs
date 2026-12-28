//! The plan as boxes and lines.

use super::{SELECTED, plan};
use crate::app::App;
use crate::graph::{BOX_HEIGHT, BOX_WIDTH, Layout, Node};
use crate::mouse::{Pane, Target};
use choreographer_core::graph::{Task, TaskId};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use std::collections::BTreeMap;

/// The sides of a cell that a line touches.
const UP: u8 = 1;
const DOWN: u8 = 2;
const LEFT: u8 = 4;
const RIGHT: u8 = 8;

/// The sides of a cell that lines touch, and whether one of them belongs to the selected task.
type Cells = BTreeMap<(usize, usize), (u8, bool)>;

pub fn draw_graph(frame: &mut Frame<'_>, app: &App, area: Rect) {
    let graph = app.shown_graph();
    let layout = Layout::new(graph);
    let title = match app.shown_proposal() {
        Some(proposal) => format!(" Proposal {} as a graph ", proposal.id.0),
        None => format!(" Plan, revision {} ", app.plan.revision),
    };
    let mut block = Block::bordered().title(title);
    let inner = block.inner(area);
    let (width, height) = (inner.width as usize, inner.height as usize);
    if layout.width > width || layout.height > height {
        block = block.title_bottom(" drag or scroll to move ".dark_gray());
    }
    frame.render_widget(block, area);
    app.hits.borrow_mut().add_pane(area, Pane::Graph);

    let (mut left, mut top) = app.pan.get();
    let selected = app.task.and_then(|task| layout.node(task));
    if let Some(node) = selected.filter(|_| app.reveal.take()) {
        left = reveal(left, node.x, BOX_WIDTH, width);
        top = reveal(top, node.y, BOX_HEIGHT, height);
    }
    left = left.min(layout.width.saturating_sub(width));
    top = top.min(layout.height.saturating_sub(height));
    app.pan.set((left, top));

    for ((x, y), (sides, is_related)) in cells(&layout, app.task) {
        if (left..left + width).contains(&x) && (top..top + height).contains(&y) {
            let position = (inner.x + (x - left) as u16, inner.y + (y - top) as u16);
            let color = if is_related {
                Color::Cyan
            } else {
                Color::DarkGray
            };
            frame.buffer_mut()[position]
                .set_char(symbol(sides))
                .set_fg(color);
        }
    }
    for line in layout.lines.iter().filter(|line| line.arrives) {
        let &(x, y) = line.points.last().expect("a line has two ends");
        if (left..left + width).contains(&x) && (top..top + height).contains(&y) {
            let position = (inner.x + (x - left) as u16, inner.y + (y - top) as u16);
            frame.buffer_mut()[position].set_char('\u{25b6}');
        }
    }

    for node in &layout.nodes {
        // The part of the box that is visible.
        let (x1, x2) = (node.x.max(left), (node.x + BOX_WIDTH).min(left + width));
        let (y1, y2) = (node.y.max(top), (node.y + BOX_HEIGHT).min(top + height));
        let Some(task) = graph.task(node.task).filter(|_| x1 < x2 && y1 < y2) else {
            continue;
        };
        let visible = Rect::new(
            inner.x + (x1 - left) as u16,
            inner.y + (y1 - top) as u16,
            (x2 - x1) as u16,
            (y2 - y1) as u16,
        );
        let hidden = ((y1 - node.y) as u16, (x1 - node.x) as u16);
        let text = Paragraph::new(node_lines(app, node, task)).scroll(hidden);
        frame.render_widget(text, visible);
        app.hits.borrow_mut().add(visible, Target::Task(node.task));
    }
}

/// Moves the visible part as little as possible to show something. If it is larger than the
/// visible part, its start is shown.
fn reveal(first: usize, start: usize, size: usize, visible: usize) -> usize {
    first.max((start + size).saturating_sub(visible)).min(start)
}

fn cells(layout: &Layout, selected: Option<TaskId>) -> Cells {
    let mut cells = Cells::new();
    for line in &layout.lines {
        let is_selected = |task: &TaskId| Some(*task) == selected;
        let is_related = is_selected(&line.from) || line.to.iter().any(is_selected);
        let mut touch = |x, y, side| {
            let cell = cells.entry((x, y)).or_insert((0, false));
            cell.0 |= side;
            cell.1 |= is_related;
        };
        for pair in line.points.windows(2) {
            let ((x1, y1), (x2, y2)) = (pair[0], pair[1]);
            for x in x1..x2 {
                touch(x, y1, RIGHT);
                touch(x + 1, y1, LEFT);
            }
            for y in y1.min(y2)..y1.max(y2) {
                touch(x1, y, DOWN);
                touch(x1, y + 1, UP);
            }
        }
    }
    cells
}

fn symbol(sides: u8) -> char {
    const VERTICAL: u8 = UP | DOWN;
    const HORIZONTAL: u8 = LEFT | RIGHT;
    const DOWN_RIGHT: u8 = DOWN | RIGHT;
    const DOWN_LEFT: u8 = DOWN | LEFT;
    const UP_RIGHT: u8 = UP | RIGHT;
    const UP_LEFT: u8 = UP | LEFT;
    const NOT_LEFT: u8 = VERTICAL | RIGHT;
    const NOT_RIGHT: u8 = VERTICAL | LEFT;
    const NOT_UP: u8 = HORIZONTAL | DOWN;
    const NOT_DOWN: u8 = HORIZONTAL | UP;
    match sides {
        UP | DOWN | VERTICAL => '\u{2502}',
        DOWN_RIGHT => '\u{256d}',
        DOWN_LEFT => '\u{256e}',
        UP_RIGHT => '\u{2570}',
        UP_LEFT => '\u{256f}',
        NOT_LEFT => '\u{251c}',
        NOT_RIGHT => '\u{2524}',
        NOT_UP => '\u{252c}',
        NOT_DOWN => '\u{2534}',
        LEFT | RIGHT | HORIZONTAL => '\u{2500}',
        _ => '\u{253c}',
    }
}

/// A box with the state in its border and the title inside.
fn node_lines(app: &App, node: &Node, task: &Task) -> Vec<Line<'static>> {
    let (label, color) = label(app, task);
    let is_selected = app.task == Some(node.task);
    let border = if is_selected {
        Style::new().fg(Color::Cyan).bold()
    } else {
        Style::new().fg(color)
    };
    let inside = BOX_WIDTH - 2;
    let mark = if is_selected { SELECTED } else { " " };
    let heading = format!("{mark}{} {label} ", task.id.0);
    let line = "\u{2500}".repeat(inside.saturating_sub(Span::raw(&heading).width()));
    let title = fit(&task.title, inside - 2);
    let side = || Span::styled("\u{2502}", border);
    let title = if is_selected {
        title.bold()
    } else {
        title.into()
    };
    vec![
        Line::from(vec![
            Span::styled("\u{256d}", border),
            heading.fg(color),
            Span::styled(format!("{line}\u{256e}"), border),
        ]),
        Line::from(vec![side(), " ".into(), title, " ".into(), side()]),
        Line::styled(
            format!("\u{2570}{}\u{256f}", "\u{2500}".repeat(inside)),
            border,
        ),
    ]
}

/// The state of a task, or what a proposal does to it.
fn label(app: &App, task: &Task) -> (&'static str, Color) {
    match app.plan.graph.task(task.id) {
        None => return ("new", Color::Green),
        Some(before) if before != task => return ("changed", Color::Yellow),
        Some(_) => {}
    }
    let mut states = app.plan.states.iter();
    let state = states.find(|state| state.task == task.id);
    state.map_or(("", Color::DarkGray), |state| plan::label(app, state))
}

/// Cuts or fills a text so that it has exactly `width` columns.
fn fit(text: &str, width: usize) -> String {
    let columns = |text: &str| Span::raw(text).width();
    let mut text = text.replace(char::is_control, " ");
    if columns(&text) > width {
        while columns(&text) >= width.max(1) {
            text.pop();
        }
        text.push('\u{2026}');
    }
    let missing = width.saturating_sub(columns(&text));
    text + &" ".repeat(missing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_are_cut_by_their_width() {
        assert_eq!(fit("ab", 4), "ab  ");
        assert_eq!(fit("abcdef", 4), "abc\u{2026}");
        // Each of these is two columns wide.
        assert_eq!(fit("\u{65e5}\u{672c}\u{8a9e}", 4), "\u{65e5}\u{2026} ");
    }
}
