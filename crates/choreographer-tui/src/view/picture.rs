//! The graph as a picture. This only collects what is visible and shows what the terminal has.

use super::graph::Shown;
use crate::app::{App, Selection};
use crate::graph::{Layout, Line};
use crate::graphics;
use crate::mouse::Target;
use crate::picture::Picture;
use crate::picture::paint::{Card, Colors, Scene, Way};
use crate::picture::part::Part;
use crate::theme;
use choreographer_core::graph::TaskId;
use choreographer_core::queue::Queue;
use ratatui::Frame;
use ratatui::layout::Rect;

/// The protocol has marks for so many columns and rows.
const MOST: u16 = 256;

/// Returns whether there is a picture. If not, the text graph takes its place, also until the
/// first picture is ready.
pub fn draw(frame: &mut Frame<'_>, app: &App, layout: &Layout, inner: Rect) -> bool {
    if !app.shows_picture() || inner.is_empty() {
        return false;
    }
    let area = Rect::new(0, 0, inner.width.min(MOST), inner.height.min(MOST));
    let area = Rect {
        x: inner.x + (inner.width - area.width) / 2,
        y: inner.y + (inner.height - area.height) / 2,
        ..area
    };
    let part = Part::whole(layout, app.previews.cell(), area.width, area.height);
    let Some((number, shown)) = app.picture.want(picture(app, layout, &part, area)) else {
        return false;
    };
    // The picture before can be from a larger pane. Its targets belong to what is visible.
    let within = |place: Rect| {
        let (x, y) = (area.x + place.x, area.y + place.y);
        Rect { x, y, ..place }.intersection(area)
    };
    for position in within(shown.place).positions() {
        let row = position.y - area.y - shown.place.y;
        let column = position.x - area.x - shown.place.x;
        frame.buffer_mut()[position]
            .set_symbol(&graphics::placeholder(number, row, column))
            .set_fg(graphics::color());
    }
    let mut hits = app.hits.borrow_mut();
    for (place, task) in &shown.targets {
        if layout.node(*task).is_some() {
            hits.add(within(*place), Target::Select(Selection::Task(*task)));
        }
    }
    true
}

/// Everything that is visible in this part of the graph.
fn picture(app: &App, layout: &Layout, part: &Part, area: Rect) -> Picture {
    let place = part.cells(layout, area.width, area.height);
    let start = (
        f64::from(place.x) * part.cell.0,
        f64::from(place.y) * part.cell.1,
    );
    let within = |(x, y): (f64, f64)| ((x - start.0) as f32, (y - start.1) as f32);
    let queue = Queue::new(app.known());
    let graph = app.shown_graph();
    let cards = layout.nodes.iter().filter_map(|node| {
        let task = graph.task(node.task)?;
        let frame = part.frame(node);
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
            color: theme::rgb(shown.color),
            is_selected: app.selected_id() == Some(node.task),
        })
    });
    let cards = cards.collect();
    let ways = layout.lines.iter().map(|line| Way {
        corners: part.corners(line).into_iter().map(within).collect(),
        arrives: line.arrives,
        is_related: is_related(line, app.selected_id()),
    });
    let unit = part.unit();
    let pixels = |cells: u16, cell: f64| (f64::from(cells) * cell) as u32;
    Picture {
        scene: Scene {
            width: pixels(place.width, part.cell.0),
            height: pixels(place.height, part.cell.1),
            unit: (unit.0 as f32, unit.1 as f32),
            has_titles: part.has_titles(),
            cards,
            ways: ways.collect(),
            colors: Colors {
                card: theme::rgb(theme::CARD),
                selected: theme::rgb(theme::SELECTED),
                text: theme::rgb(theme::TEXT),
                line: theme::rgb(theme::LINE),
                related: theme::rgb(theme::ACCENT),
            },
        },
        place,
        targets: part.targets(layout, area.width, area.height),
    }
}

/// Whether a line leads to a task or away from it.
pub fn is_related(line: &Line, selected: Option<TaskId>) -> bool {
    let is_selected = |task: &TaskId| Some(*task) == selected;
    is_selected(&line.from) || line.to.iter().any(is_selected)
}
