//! Which part of the graph the picture shows, and how large. Both the drawing and the clicks are
//! calculated from it.

use crate::graph::{BOX_HEIGHT, BOX_WIDTH, Layout, Node};
use choreographer_core::graph::TaskId;
use ratatui::layout::Rect;

/// Texts are at most so much larger than those of the terminal, also if there are few tasks.
const LARGEST: f64 = 1.15;
/// Smaller boxes have only the number, because nobody could read the title.
const READABLE: f64 = 0.65;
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

    pub fn has_titles(&self) -> bool {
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
    pub fn corners(&self, line: &crate::graph::Line) -> Vec<(f64, f64)> {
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

/// The first cell that something touches, and the one after the last.
fn range(start: f64, end: f64, cell: f64, count: u16) -> (u16, u16) {
    let first = (start / cell).floor().clamp(0.0, count.into()) as u16;
    let last = (end / cell).ceil().clamp(first.into(), count.into()) as u16;
    (first, last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::tests::graph;

    fn layout(needs: &[&[i64]]) -> Layout {
        Layout::new(&graph(needs).tasks.iter().collect::<Vec<_>>())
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
