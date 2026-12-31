//! The graph as a picture. This only collects what is visible and shows what the terminal has.

use super::graph::{Shown, milestone};
use crate::app::{App, Selection};
use crate::graphics;
use crate::mouse::Target;
use crate::picture::Picture;
use crate::picture::paint::{Card, Colors, Scene, Way};
use crate::picture::part::{Part, Sheet};
use crate::theme;
use choreographer_core::graph::TaskId;
use choreographer_core::layout::{Layout, Line};
use choreographer_core::queue::Queue;
use ratatui::Frame;
use ratatui::layout::Rect;
use std::sync::Arc;

/// So much around the visible part belongs to the picture, in cells of the arrangement: borders and
/// arrows are partly outside of their places.
const AROUND: f64 = 4.0;

/// The protocol has marks for so many columns and rows.
const MOST: u16 = 256;

/// Returns whether there is a picture. If not, the text graph takes its place, also until the
/// first picture is ready.
pub fn draw(frame: &mut Frame<'_>, app: &App, layout: &Arc<Layout>, inner: Rect) -> bool {
    if !app.shows_picture() || inner.is_empty() {
        return false;
    }
    let area = Rect::new(0, 0, inner.width.min(MOST), inner.height.min(MOST));
    let area = Rect {
        x: inner.x + (inner.width - area.width) / 2,
        y: inner.y + (inner.height - area.height) / 2,
        ..area
    };
    let sheet = Sheet {
        layout: layout.clone(),
        area,
        cell: app.previews.cell(),
    };
    let part = app.graph_view.arrange(sheet, app.selected_id());
    let Some((number, shown)) = app.picture.want(picture(app, layout, &part, area)) else {
        return false;
    };
    // Until the next one is ready, the picture before is there, which can be from a larger pane.
    // Its targets belong to what is visible.
    let moved = shown.moved(&part, layout);
    let start = |place: Rect| {
        (
            i32::from(area.x) + i32::from(place.x) + moved.0,
            i32::from(area.y) + i32::from(place.y) + moved.1,
        )
    };
    let within = |place: Rect| {
        let (x, y) = start(place);
        let limit = |at: i32, start: u16, end: u16| at.clamp(start.into(), end.into()) as u16;
        let (left, right) = (x, x + i32::from(place.width));
        let (top, bottom) = (y, y + i32::from(place.height));
        let (left, right) = (
            limit(left, area.x, area.right()),
            limit(right, area.x, area.right()),
        );
        let (top, bottom) = (
            limit(top, area.y, area.bottom()),
            limit(bottom, area.y, area.bottom()),
        );
        Rect::new(left, top, right - left, bottom - top)
    };
    let first = start(shown.place);
    for position in within(shown.place).positions() {
        let row = (i32::from(position.y) - first.1) as u16;
        let column = (i32::from(position.x) - first.0) as u16;
        frame.buffer_mut()[position]
            .set_symbol(&graphics::placeholder(number, row, column))
            .set_fg(graphics::color());
    }
    let mut hits = app.hits.borrow_mut();
    for (place, task) in &shown.targets {
        let place = within(*place);
        if layout.node(*task).is_some() && !place.is_empty() {
            hits.add(place, Target::Select(Selection::Task(*task)));
        }
    }
    true
}

/// Everything that is visible in this part of the graph.
fn picture(app: &App, layout: &Arc<Layout>, part: &Part, area: Rect) -> Picture {
    let place = part.cells(layout, area.width, area.height);
    let start = (
        f64::from(place.x) * part.cell.0,
        f64::from(place.y) * part.cell.1,
    );
    let within = |(x, y): (f64, f64)| ((x - start.0) as f32, (y - start.1) as f32);
    let queue = Queue::new(app.known());
    let graph = app.shown_graph();
    let unit = part.unit();
    let around = (AROUND * unit.0, AROUND * unit.1);
    // The end of the area with what is around it, in pixels.
    let end = (
        f64::from(area.width) * part.cell.0 + around.0,
        f64::from(area.height) * part.cell.1 + around.1,
    );
    let is_near = |(left, top): (f64, f64), (right, bottom): (f64, f64)| {
        right > -around.0 && left < end.0 && bottom > -around.1 && top < end.1
    };
    let cards = layout.nodes.iter().filter_map(|node| {
        let frame = part.frame(node);
        if !is_near((frame.left, frame.top), (frame.right, frame.bottom)) {
            return None;
        }
        let task = graph.task(node.task)?;
        let (left, top) = within((frame.left, frame.top));
        let (width, height) = (frame.right - frame.left, frame.bottom - frame.top);
        let shown = Shown::new(app, &queue, task);
        let id = task.id.0;
        Some(Card {
            place: [left, top, width as f32, height as f32],
            number: match shown.is_proposed {
                true => format!("{} {id}", shown.symbol),
                false => id.to_string(),
            },
            heading: match shown.is_proposed {
                true => format!("{id}  {} {}", shown.symbol, shown.words),
                false => format!("{id}  {}", shown.words),
            },
            title: task.title.clone(),
            milestone: milestone(graph, task).map(str::to_owned),
            color: theme::rgb(shown.color),
            is_selected: app.selected_id() == Some(node.task),
        })
    });
    let cards = cards.collect();
    let ways = layout.lines.iter().filter_map(|line| {
        let corners = part.corners(line);
        let is_visible = corners.windows(2).any(|ends| {
            let (a, b) = (ends[0], ends[1]);
            is_near((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)))
        });
        // Lines are straight up, down or across, so what is visible stays the same.
        let near = |(x, y): (f64, f64)| (x.clamp(-around.0, end.0), y.clamp(-around.1, end.1));
        is_visible.then(|| Way {
            corners: corners.into_iter().map(near).map(within).collect(),
            arrives: line.arrives,
            is_related: is_related(line, app.selected_id()),
        })
    });
    let pixels = |cells: u16, cell: f64| (f64::from(cells) * cell) as u32;
    Picture {
        scene: Scene {
            width: pixels(place.width, part.cell.0),
            height: pixels(place.height, part.cell.1),
            unit: (unit.0 as f32, unit.1 as f32),
            cell: (part.cell.0 as f32, part.cell.1 as f32),
            is_large: part.is_large(),
            cards,
            ways: ways.collect(),
            colors: Colors {
                card: theme::rgb(theme::CARD),
                selected: theme::rgb(theme::SELECTED),
                text: theme::rgb(theme::TEXT),
                quiet: theme::rgb(theme::SECONDARY),
                line: theme::rgb(theme::LINE),
                related: theme::rgb(theme::ACCENT),
            },
        },
        place,
        targets: part.targets(layout, area.width, area.height),
        part: *part,
        layout: layout.clone(),
    }
}

/// Whether a line leads to a task or away from it.
pub fn is_related(line: &Line, selected: Option<TaskId>) -> bool {
    let is_selected = |task: &TaskId| Some(*task) == selected;
    is_selected(&line.from) || line.to.iter().any(is_selected)
}
