//! The plan as boxes and lines.

use super::state::Colored;
use super::style::CURRENT;
use super::{cut, draw_rows, draw_scrollbar, picture, sentence, state, style, wrap};
use crate::app::graph::Change;
use crate::app::scrollbars::Scrolled;
use crate::app::{App, Selection};
use crate::mouse::{Area, Target};
use crate::theme::{self, Color};
use choreographer_core::graph::{Graph, Task, TaskId};
use choreographer_core::layout::{BOX_HEIGHT, BOX_WIDTH, Layout, Node};
use choreographer_core::queue::Queue;
use choreographer_texts::tui as texts;
use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use std::collections::BTreeMap;
use std::sync::Arc;

/// How to see the rest of the graph.
const DRAG: &str = texts::graph::DRAG_HINT;

/// The sides of a cell that a line touches.
const UP: u8 = 1;
const DOWN: u8 = 2;
const LEFT: u8 = 4;
const RIGHT: u8 = 8;

/// The sides of a cell that lines touch, and whether one of them belongs to the selected task.
type Cells = BTreeMap<(usize, usize), (u8, bool)>;

/// The buttons for what the graph shows, as far as they fit. Each does the same as its key.
pub fn buttons(app: &App, width: u16) -> Vec<(Target, Vec<Span<'static>>)> {
    let button = |key: char, text: &str| {
        let target = Target::Key(KeyCode::Char(key).into());
        (target, style::action(&key.to_string(), text))
    };
    let finished = app
        .graph_finished()
        .map(|(is_shown, count)| match is_shown {
            true => button('d', texts::graph::HIDE_FINISHED_BUTTON),
            false => button('d', &format!("Show {count} finished")),
        });
    let picture = app.picture_switch().map(|is_picture| match is_picture {
        true => button('s', texts::graph::AS_TEXT_BUTTON),
        false => button('s', texts::graph::AS_PICTURE_BUTTON),
    });
    let mut buttons: Vec<_> = finished.into_iter().chain(picture).collect();
    let fills = app.graph_fills().map(|is_full| match is_full {
        true => vec![button('f', texts::graph::SHOW_PANES_BUTTON)],
        false => vec![button('f', texts::graph::FILL_WINDOW_BUTTON)],
    });
    let zoom = app.shows_picture().then(|| {
        let names = [
            ('+', texts::graph::ZOOM_IN_BUTTON),
            ('-', texts::graph::ZOOM_OUT_BUTTON),
            ('=', texts::graph::SHOW_ALL_BUTTON),
        ];
        // The keys alone still say what they do.
        let long = names.map(|(key, name)| button(key, name)).to_vec();
        [long, names.map(|(key, _)| button(key, "")).to_vec()]
    });
    // These must not push the others away.
    let fits = |buttons: &[(Target, Vec<Span<'static>>)], more: &[(Target, Vec<Span<'static>>)]| {
        let all = buttons.iter().chain(more);
        let sizes = all.map(|(_, button)| style::width(button) + 1);
        sizes.sum::<u16>() <= width + 1
    };
    if let Some(more) = fills.filter(|more| fits(&buttons, more)) {
        buttons.extend(more);
    }
    let mut zoom = zoom.into_iter().flatten();
    if let Some(more) = zoom.find(|more| fits(&buttons, more)) {
        buttons.extend(more);
    }
    buttons
}

/// Says why the graph is empty, and how to fill it.
fn draw_all_finished(frame: &mut Frame<'_>, app: &App, count: usize, area: Rect) {
    let text = match count {
        1 => texts::graph::ONLY_TASK_FINISHED.into(),
        _ => format!("All {count} tasks are finished. Press d to show them."),
    };
    let style = Style::new().fg(theme::SECONDARY);
    let lines = sentence::lines(app, &wrap(&text, area.width.into()), style);
    sentence::add_buttons(app, &lines, area);
    draw_rows(frame, lines, area);
}

/// Returns how to see the rest, if the graph does not fit.
pub fn draw_graph(frame: &mut Frame<'_>, app: &App, inner: Rect) -> Option<&'static str> {
    let graph = app.shown_graph();
    let layout = Arc::new(app.graph_layout());
    let (width, height) = (inner.width as usize, inner.height as usize);
    app.hits.borrow_mut().add_area(inner, Area::Graph);
    if layout.nodes.is_empty() {
        draw_all_finished(frame, app, graph.tasks.len(), inner);
        return None;
    }
    if picture::draw(frame, app, &layout, inner) {
        return app.graph_view.is_zoomed().then_some(DRAG);
    }

    let (mut left, mut top) = app.pan.get();
    let selected = app.selected_id().and_then(|task| layout.node(task));
    if let Some(node) = selected.filter(|_| app.reveal.take()) {
        left = reveal(left, node.x, BOX_WIDTH, width);
        top = reveal(top, node.y, BOX_HEIGHT, height);
    }
    left = left.min(layout.width.saturating_sub(width));
    top = top.min(layout.height.saturating_sub(height));
    app.pan.set((left, top));

    for ((x, y), (sides, is_related)) in cells(&layout, app.selected_id()) {
        if (left..left + width).contains(&x) && (top..top + height).contains(&y) {
            let position = (inner.x + (x - left) as u16, inner.y + (y - top) as u16);
            let color = if is_related {
                theme::ACCENT
            } else {
                theme::LINE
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

    let queue = Queue::new(app.known());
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
        let background = if app.selected_id() == Some(node.task) {
            theme::SELECTED
        } else {
            theme::CARD
        };
        let text = Paragraph::new(node_lines(app, &queue, node, task, milestone(graph, task)))
            .scroll(hidden);
        let text = text.style(Style::new().fg(theme::TEXT).bg(background));
        frame.render_widget(text, visible);
        app.hits
            .borrow_mut()
            .add(visible, Target::Select(Selection::Task(node.task)));
    }
    let lines = [top, height, layout.height];
    draw_scrollbar(frame, &app.hits, Scrolled::Graph, inner, lines);
    let is_cut = layout.width > width || layout.height > height;
    is_cut.then_some(DRAG)
}

/// Moves the visible part as little as possible to show something. If it is larger than the
/// visible part, its start is shown.
fn reveal(first: usize, start: usize, size: usize, visible: usize) -> usize {
    first.max((start + size).saturating_sub(visible)).min(start)
}

fn cells(layout: &Layout, selected: Option<TaskId>) -> Cells {
    let mut cells = Cells::new();
    for line in &layout.lines {
        let is_related = picture::is_related(line, selected);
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

/// The name of the milestone that a task has in this graph.
pub fn milestone<'a>(graph: &'a Graph, task: &Task) -> Option<&'a str> {
    let mut milestones = graph.milestones.iter();
    let milestone = milestones.find(|one| Some(one.id) == task.milestone)?;
    Some(&milestone.title)
}

/// A box with the state in its upper border, the title inside and the milestone in its lower border.
fn node_lines(
    app: &App,
    queue: &Queue,
    node: &Node,
    task: &Task,
    milestone: Option<&str>,
) -> Vec<Line<'static>> {
    let Shown {
        symbol,
        words,
        color,
        ..
    } = Shown::new(app, queue, task);
    let is_selected = app.selected_id() == Some(node.task);
    let border = if is_selected {
        Style::new().fg(color).bold()
    } else {
        Style::new().fg(color)
    };
    let inside = BOX_WIDTH - 2;
    let mark = if is_selected { CURRENT } else { " " };
    let heading = cut(&format!("{mark}{} {symbol} {words} ", task.id.0), inside);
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
            heading.fg(color).bold(),
            Span::styled(format!("{line}\u{256e}"), border),
        ]),
        Line::from(vec![side(), " ".into(), title, " ".into(), side()]),
        lower_border(milestone, inside, border),
    ]
}

/// The lower border of a box, which is so wide between its corners.
fn lower_border(milestone: Option<&str>, inside: usize, border: Style) -> Line<'static> {
    // A piece of the border and a space stay on both sides of the name.
    let name = milestone.map(|name| format!(" {} ", cut(name, inside - 4)));
    let name = Span::styled(name.unwrap_or_default(), Style::new().fg(theme::SECONDARY));
    let rest = "\u{2500}".repeat((inside - 1).saturating_sub(name.width()));
    Line::from(vec![
        Span::styled("\u{2570}\u{2500}", border),
        name,
        Span::styled(format!("{rest}\u{256f}"), border),
    ])
}

/// The state of a task, or what a proposal does to it.
pub struct Shown {
    pub symbol: &'static str,
    pub words: String,
    pub color: Color,
    /// It is about the proposal, and the symbol is needed to understand it.
    pub is_proposed: bool,
}

impl Shown {
    pub fn new(app: &App, queue: &Queue, task: &Task) -> Self {
        let proposed = |symbol, words: &str, color| Self {
            symbol,
            words: words.into(),
            color,
            is_proposed: true,
        };
        match app.proposed_change(task) {
            Some(Change::New) => return proposed("+", "new", theme::ADDED),
            Some(Change::Changed) => return proposed("~", "changed", theme::CHANGED),
            None => {}
        }
        let mut states = app.plan.states.iter();
        let state = states.find(|state| state.task == task.id);
        let state = state.map(|state| state::of_task(app.known(), queue, task, state));
        Self {
            symbol: state.as_ref().map_or("", |state| state.symbol()),
            words: state.as_ref().map_or(String::new(), |state| state.words()),
            color: state.map_or(theme::QUIET, |state| state.color()),
            is_proposed: false,
        }
    }
}

/// Cuts or fills a text so that it has exactly `width` columns.
fn fit(text: &str, width: usize) -> String {
    let text = cut(text, width);
    let missing = width.saturating_sub(Span::raw(&text).width());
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

    #[test]
    fn the_lower_border_keeps_its_width_with_any_milestone() {
        let border = |name| lower_border(name, 12, Style::new()).to_string();
        let plain = format!("\u{2570}{}\u{256f}", "\u{2500}".repeat(12));
        assert_eq!(border(None), plain);
        assert_eq!(
            border(Some("Web")),
            "\u{2570}\u{2500} Web \u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{256f}"
        );
        // Four wide characters would leave no room for the ellipsis.
        let wide = border(Some(&"\u{65e5}".repeat(9)));
        assert_eq!(
            wide,
            "\u{2570}\u{2500} \u{65e5}\u{65e5}\u{65e5}\u{2026} \u{2500}\u{2500}\u{256f}"
        );
        assert_eq!(Span::raw(wide).width(), 14);
    }
}
