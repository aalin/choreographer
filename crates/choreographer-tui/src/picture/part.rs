//! Which part of the graph the picture shows, and how large. Both the drawing and the clicks are
//! calculated from it.

use choreographer_core::graph::TaskId;
use choreographer_core::layout::{BOX_HEIGHT, BOX_WIDTH, Layout, Node};
use ratatui::layout::Rect;
use std::sync::Arc;

/// Texts are at most so much larger than those of the terminal, also if there are few tasks.
const LARGEST: f64 = 1.15;
/// The user can zoom in until a box is so many times as large as in the text graph.
const CLOSEST: f64 = 2.0;
/// So much of the graph stays visible at least, in cells of the terminal.
const LEAST: f64 = 2.0;
/// Smaller boxes have no state, and their text does not get smaller until it has to.
pub const READABLE: f64 = 0.65;
/// The free space around a box within its cells, in columns and rows.
const FREE: (f64, f64) = (0.3, 0.25);
/// The free space around the whole graph, in cells of the terminal.
const MARGIN: f64 = 0.5;

/// Everything is in pixels of the area in which the graph is shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    /// The size of a cell of the terminal.
    pub cell: (f64, f64),
    /// With 1, a box has as many cells as in the text graph.
    pub scale: f64,
    /// Where the arrangement begins. Negative if its start is not visible.
    pub left: f64,
    pub top: f64,
}

/// What the user chose to see. It means the same in every pane and with every font.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// Like in [`Part`].
    pub scale: f64,
    /// What is in the middle of the pane, in cells of the arrangement.
    pub middle: (f64, f64),
}

/// The arrangement and the area in which it is shown. Zooming and moving start from it.
#[derive(Debug, Clone)]
pub struct Sheet {
    pub layout: Arc<Layout>,
    pub area: Rect,
    /// The size of a cell of the terminal, in pixels.
    pub cell: (u16, u16),
}

/// From the first to the last of something in one direction.
type Range = (f64, f64);

/// The corners of something, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Frame {
    /// The square of the distance to a point, which is nothing inside.
    fn distance(&self, (x, y): (f64, f64)) -> f64 {
        let beside = (self.left - x).max(x - self.right).max(0.0);
        let below = (self.top - y).max(y - self.bottom).max(0.0);
        beside * beside + below * below
    }

    fn distance_to_center(&self, (x, y): (f64, f64)) -> f64 {
        let center = (
            f64::midpoint(self.left, self.right),
            f64::midpoint(self.top, self.bottom),
        );
        (center.0 - x).powi(2) + (center.1 - y).powi(2)
    }
}

impl Part {
    /// Shows everything in the middle, as large as it fits.
    pub fn whole(layout: &Layout, cell: (u16, u16), columns: u16, rows: u16) -> Self {
        let cell = (f64::from(cell.0), f64::from(cell.1));
        let (width, height) = (f64::from(columns) * cell.0, f64::from(rows) * cell.1);
        let whole = (layout.width as f64 * cell.0, layout.height as f64 * cell.1);
        let room = |length: f64, cell: f64| (length - 2.0 * MARGIN * cell).max(1.0);
        let fits = (room(width, cell.0) / whole.0).min(room(height, cell.1) / whole.1);
        let scale = fits.min(LARGEST);
        Self {
            cell,
            scale,
            left: (width - whole.0 * scale) / 2.0,
            top: (height - whole.1 * scale) / 2.0,
        }
    }

    /// The size of a cell of the arrangement.
    pub fn unit(&self) -> (f64, f64) {
        (self.cell.0 * self.scale, self.cell.1 * self.scale)
    }

    /// Whether the boxes have the state and the title below each other.
    pub fn is_large(&self) -> bool {
        self.scale >= READABLE
    }

    /// Where a place of the arrangement is. Its cells begin at whole numbers.
    pub fn place(&self, x: f64, y: f64) -> (f64, f64) {
        let unit = self.unit();
        (self.left + x * unit.0, self.top + y * unit.1)
    }

    pub fn frame(&self, node: &Node) -> Frame {
        let (x, y) = (node.x as f64, node.y as f64);
        let (left, top) = self.place(x + FREE.0, y + FREE.1);
        let (right, bottom) = self.place(
            x + BOX_WIDTH as f64 - FREE.0,
            y + BOX_HEIGHT as f64 - FREE.1,
        );
        Frame {
            left,
            top,
            right,
            bottom,
        }
    }

    /// The corners of a line between the edges of its boxes.
    pub fn corners(&self, line: &choreographer_core::layout::Line) -> Vec<(f64, f64)> {
        let last = line.points.len() - 1;
        let corners = line.points.iter().enumerate().map(|(index, &(x, y))| {
            let x = match index {
                0 => x as f64 - FREE.0,
                _ if index == last && line.arrives => x as f64 + 1.0 + FREE.0,
                _ if index == last => x as f64 + 1.0,
                _ => x as f64 + 0.5,
            };
            self.place(x, y as f64 + 0.5)
        });
        corners.collect()
    }

    /// The cells that the graph touches, within an area that begins at 0.
    pub fn cells(&self, layout: &Layout, columns: u16, rows: u16) -> Rect {
        let (right, bottom) = self.place(layout.width as f64, layout.height as f64);
        let (left, right) = range(self.left, right, self.cell.0, columns);
        let (top, bottom) = range(self.top, bottom, self.cell.1, rows);
        Rect::new(left, top, right - left, bottom - top)
    }

    /// The task that a click hits in each cell, as parts of rows. If several boxes share a cell,
    /// it is the nearest one to its center.
    pub fn targets(&self, layout: &Layout, columns: u16, rows: u16) -> Vec<(Rect, TaskId)> {
        let width = usize::from(columns);
        let mut nearest: Vec<Option<(f64, f64, TaskId)>> = vec![None; width * usize::from(rows)];
        for node in &layout.nodes {
            let frame = self.frame(node);
            let (left, right) = range(frame.left, frame.right, self.cell.0, columns);
            let (top, bottom) = range(frame.top, frame.bottom, self.cell.1, rows);
            for (x, y) in (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y))) {
                let center = (
                    (f64::from(x) + 0.5) * self.cell.0,
                    (f64::from(y) + 0.5) * self.cell.1,
                );
                let (near, middle) = (frame.distance(center), frame.distance_to_center(center));
                let best = &mut nearest[usize::from(y) * width + usize::from(x)];
                if best.is_none_or(|best| (near, middle) < (best.0, best.1)) {
                    *best = Some((near, middle, node.task));
                }
            }
        }
        let mut targets: Vec<(Rect, TaskId)> = Vec::new();
        for (index, found) in nearest.iter().enumerate() {
            let Some((.., task)) = *found else {
                continue;
            };
            let (x, y) = ((index % width) as u16, (index / width) as u16);
            match targets.last_mut() {
                Some((area, before)) if *before == task && area.y == y && area.right() == x => {
                    area.width += 1;
                }
                _ => targets.push((Rect::new(x, y, 1, 1), task)),
            }
        }
        targets
    }
}

impl Sheet {
    pub fn whole(&self) -> Part {
        Part::whole(&self.layout, self.cell, self.area.width, self.area.height)
    }

    /// Whether this is larger than showing everything. The pane can have grown since it was chosen.
    pub fn is_zoomed(&self, place: Place) -> bool {
        place.scale > self.whole().scale * 1.001
    }

    /// Without a place, or if it is not larger, this shows everything.
    pub fn part(&self, place: Option<Place>) -> Part {
        let Some(place) = place.filter(|place| self.is_zoomed(*place)) else {
            return self.whole();
        };
        let cell = (f64::from(self.cell.0), f64::from(self.cell.1));
        let (width, height) = self.size();
        let scale = place.scale;
        Part {
            cell,
            scale,
            left: width / 2.0 - place.middle.0 * cell.0 * scale,
            top: height / 2.0 - place.middle.1 * cell.1 * scale,
        }
    }

    /// The area in pixels.
    fn size(&self) -> (f64, f64) {
        let pixels = |cells: u16, cell: u16| f64::from(cells) * f64::from(cell);
        (
            pixels(self.area.width, self.cell.0),
            pixels(self.area.height, self.cell.1),
        )
    }

    /// The middle of a cell of the terminal, in pixels of the area.
    pub fn point(&self, column: u16, row: u16) -> (f64, f64) {
        let pixels = |at: u16, start: u16, cell: u16| {
            (f64::from(at) - f64::from(start) + 0.5) * f64::from(cell)
        };
        (
            pixels(column, self.area.x, self.cell.0),
            pixels(row, self.area.y, self.cell.1),
        )
    }

    /// The middle of a task as far as it is visible, otherwise the middle of the area.
    pub fn center(&self, place: Option<Place>, task: Option<TaskId>) -> (f64, f64) {
        let (width, height) = self.size();
        let frame = task.and_then(|task| self.layout.node(task));
        let frame = frame.map(|node| self.part(place).frame(node));
        let is_visible = |frame: &Frame| {
            frame.right > 0.0 && frame.left < width && frame.bottom > 0.0 && frame.top < height
        };
        match frame.filter(is_visible) {
            Some(frame) => (
                f64::midpoint(frame.left, frame.right).clamp(0.0, width),
                f64::midpoint(frame.top, frame.bottom).clamp(0.0, height),
            ),
            None => (width / 2.0, height / 2.0),
        }
    }

    /// Changes the scale, and keeps what is at a point in pixels. Nothing if everything is visible
    /// then.
    pub fn zoom(&self, place: Option<Place>, point: (f64, f64), factor: f64) -> Option<Place> {
        let before = self.part(place);
        let scale = (before.scale * factor).min(CLOSEST);
        let by = scale / before.scale;
        let after = Part {
            scale,
            left: point.0 - (point.0 - before.left) * by,
            top: point.1 - (point.1 - before.top) * by,
            ..before
        };
        let ((width, height), unit) = (self.size(), after.unit());
        let place = Place {
            scale,
            middle: (
                (width / 2.0 - after.left) / unit.0,
                (height / 2.0 - after.top) / unit.1,
            ),
        };
        self.is_zoomed(place).then(|| self.limit(place))
    }

    /// Moves the visible part by cells of the terminal.
    pub fn pan(&self, place: Place, x: f64, y: f64) -> Place {
        let middle = (
            place.middle.0 + x / place.scale,
            place.middle.1 + y / place.scale,
        );
        self.limit(Place { middle, ..place })
    }

    /// What is visible, in cells of the arrangement.
    fn visible(&self, place: Place) -> (Range, Range) {
        let range = |middle: f64, cells: u16| {
            let half = f64::from(cells) / 2.0 / place.scale;
            (middle - half, middle + half)
        };
        (
            range(place.middle.0, self.area.width),
            range(place.middle.1, self.area.height),
        )
    }

    /// The middle of the area stays within the graph, and something of the graph is visible.
    pub fn limit(&self, mut place: Place) -> Place {
        place.middle.0 = place.middle.0.clamp(0.0, self.layout.width as f64);
        place.middle.1 = place.middle.1.clamp(0.0, self.layout.height as f64);
        let (across, down) = self.visible(place);
        let least = LEAST / place.scale;
        let boxes = self.layout.nodes.iter().map(area_of);
        let lines = self.layout.lines.iter().flat_map(|line| {
            line.points.windows(2).map(|ends| {
                let range = |a: usize, b: usize| (a.min(b) as f64, a.max(b) as f64 + 1.0);
                let ((x1, y1), (x2, y2)) = (ends[0], ends[1]);
                (range(x1, x2), range(y1, y2))
            })
        });
        let ways =
            (boxes.chain(lines)).map(|(x, y)| (toward(across, x, least), toward(down, y, least)));
        let length = |way: &(f64, f64)| way.0.abs() + way.1.abs();
        if let Some((x, y)) = ways.min_by(|a, b| length(a).total_cmp(&length(b))) {
            place.middle.0 += x;
            place.middle.1 += y;
        }
        place
    }

    /// Moves the visible part only as far as needed to show a task.
    pub fn show(&self, mut place: Place, task: TaskId) -> Place {
        if let Some(node) = self.layout.node(task).filter(|_| self.is_zoomed(place)) {
            let ((x, y), (across, down)) = (area_of(node), self.visible(place));
            place.middle.0 += reveal(across, x);
            place.middle.1 += reveal(down, y);
        }
        place
    }

    /// Keeps things where they were when the arrangement or the area has changed: the selected
    /// task if it was visible, otherwise what was next to the middle.
    pub fn follow(&self, mut place: Place, before: &Self, selected: Option<TaskId>) -> Place {
        if self.layout != before.layout {
            let (across, down) = before.visible(place);
            let is_visible = |node: &&Node| {
                let (x, y) = area_of(node);
                toward(across, x, 0.0) == 0.0 && toward(down, y, 0.0) == 0.0
            };
            let distance = |node: &Node| {
                let (x, y) = area_of(node);
                let middle = (f64::midpoint(x.0, x.1), f64::midpoint(y.0, y.1));
                (middle.0 - place.middle.0).hypot(middle.1 - place.middle.1)
            };
            let selected = selected.and_then(|task| before.layout.node(task));
            let selected = selected.filter(is_visible);
            let nodes = selected.into_iter().chain(&before.layout.nodes);
            let kept = nodes.filter_map(|old| Some((old, self.layout.node(old.task)?)));
            let nearest = kept.min_by(|(a, _), (b, _)| {
                let rank = |node: &Node| (Some(node.task) != selected.map(|one| one.task)) as u8;
                (rank(a).cmp(&rank(b))).then(distance(a).total_cmp(&distance(b)))
            });
            if let Some((old, new)) = nearest {
                place.middle.0 += new.x as f64 - old.x as f64;
                place.middle.1 += new.y as f64 - old.y as f64;
            }
        }
        let same = Rect {
            height: before.area.height,
            ..self.area
        };
        if same == before.area {
            // The details of a task have opened or closed below. A second click has to find it.
            let more = f64::from(self.area.height) - f64::from(before.area.height);
            place.middle.1 += more / 2.0 / place.scale;
        }
        place
    }
}

/// The cells of the arrangement that a box takes.
fn area_of(node: &Node) -> (Range, Range) {
    let (x, y) = (node.x as f64, node.y as f64);
    ((x, x + BOX_WIDTH as f64), (y, y + BOX_HEIGHT as f64))
}

/// How far the visible part has to move until it has `least` of something. Nothing if a part of
/// that is visible already.
fn toward(visible: Range, thing: Range, least: f64) -> f64 {
    if visible.1 <= thing.0 {
        thing.0 - visible.1 + least
    } else if visible.0 >= thing.1 {
        thing.1 - visible.0 - least
    } else {
        0.0
    }
}

/// How far the visible part has to move until all of something is visible, or its start if it is
/// larger.
fn reveal(visible: Range, thing: Range) -> f64 {
    if thing.0 < visible.0 || thing.1 - thing.0 > visible.1 - visible.0 {
        thing.0 - visible.0
    } else {
        (thing.1 - visible.1).max(0.0)
    }
}

/// The first cell that something touches, and the one after the last.
fn range(start: f64, end: f64, cell: f64, count: u16) -> (u16, u16) {
    let first = (start / cell).floor().clamp(0.0, count.into()) as u16;
    let last = (end / cell).ceil().clamp(first.into(), count.into()) as u16;
    (first, last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::connected;

    fn layout(needs: &[&[i64]]) -> Layout {
        Layout::new(&connected(needs).tasks.iter().collect::<Vec<_>>())
    }

    #[test]
    fn the_whole_graph_is_in_the_middle_and_not_too_large() {
        let layout = layout(&[&[], &[1], &[1]]);
        for (columns, rows) in [(20, 5), (75, 40), (200, 60)] {
            let part = Part::whole(&layout, (10, 20), columns, rows);
            assert!(part.scale <= LARGEST);
            let end = part.place(layout.width as f64, layout.height as f64);
            let right = f64::from(columns) * 10.0 - end.0;
            let bottom = f64::from(rows) * 20.0 - end.1;
            assert!(part.left > 0.0 && (part.left - right).abs() < 0.01);
            assert!(part.top > 0.0 && (part.top - bottom).abs() < 0.01);
        }
        assert_eq!(Part::whole(&layout, (10, 20), 200, 60).scale, LARGEST);
    }

    #[test]
    fn a_click_finds_the_nearest_box_at_every_scale() {
        // One column of ten tasks.
        let layout = layout(&[&[] as &[i64]; 10]);
        let cell = (10.0, 20.0);
        for scale in [1.15, 0.5, 0.12, 0.05] {
            let (left, top) = (33.0, 7.0);
            let part = Part {
                cell,
                scale,
                left,
                top,
            };
            let targets = part.targets(&layout, 60, 60);
            let mut found = 0;
            for (area, task) in &targets {
                for position in area.positions() {
                    let center = (
                        (f64::from(position.x) + 0.5) * cell.0,
                        (f64::from(position.y) + 0.5) * cell.1,
                    );
                    let distance = |node: &Node| part.frame(node).distance(center);
                    let hit = distance(layout.node(*task).unwrap());
                    assert!(layout.nodes.iter().all(|node| distance(node) >= hit));
                    found += 1;
                }
            }
            assert!(found > 0, "{scale}");
            // Each cell belongs to one task only.
            let cells: std::collections::BTreeSet<_> = targets
                .iter()
                .flat_map(|(area, _)| area.positions().map(|cell| (cell.x, cell.y)))
                .collect();
            assert_eq!(cells.len(), found);
            // Several boxes share a cell only in the smallest ones.
            let tasks: std::collections::BTreeSet<_> = targets.iter().map(|one| one.1).collect();
            assert_eq!(tasks.len() == 10, scale > 0.3, "{scale}: {tasks:?}");
        }
    }
}
