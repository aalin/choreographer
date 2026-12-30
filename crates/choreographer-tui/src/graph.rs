//! Where the tasks of a graph and the lines between them are drawn.
//!
//! Every task is in the column after the last task it depends on, so work flows from left to
//! right. A line that passes a column gets a lane there, so that it never crosses a task.

use choreographer_core::graph::{Task, TaskId};
use std::collections::{BTreeMap, BTreeSet};

pub const BOX_WIDTH: usize = 32;
pub const BOX_HEIGHT: usize = 3;
/// A box or a lane, with the space below it. Both are even, see [`Rows::shift`].
const BOX_ROWS: usize = 4;
const LANE_ROWS: usize = 2;
/// How often the order in the columns is improved.
const SWEEPS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Node {
    pub task: TaskId,
    pub column: usize,
    pub x: usize,
    pub y: usize,
}

/// A part of the way from one task to others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub from: TaskId,
    /// All tasks that this part leads to.
    pub to: Vec<TaskId>,
    /// The corners, including both ends.
    pub points: Vec<(usize, usize)>,
    /// It ends at a task, not in a lane.
    pub arrives: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Layout {
    pub nodes: Vec<Node>,
    pub lines: Vec<Line>,
    pub width: usize,
    pub height: usize,
}

#[derive(Debug, Clone, Copy)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// A task or a lane for its lines. No column has two items for the same task, so the index of
/// the task identifies an item within its column.
#[derive(Clone, Copy)]
struct Item {
    task: usize,
    is_lane: bool,
}

/// The rows at which lines meet the items of a column.
struct Rows {
    centers: BTreeMap<usize, usize>,
    /// 0 or 1. Columns with a different shift have no row in common.
    shift: usize,
}

impl Layout {
    /// Arranges these tasks. What they need besides is ignored.
    pub fn new(tasks: &[&Task]) -> Self {
        let (columns, needs) = dependencies(tasks);
        let mut layers = layers(&columns, &needs);
        let links: Vec<_> = layers
            .windows(2)
            .map(|pair| links(&pair[0], &pair[1], &needs))
            .collect();
        sort(&mut layers, &links);

        let id = |task: usize| tasks[task].id;
        let mut layout = Self::default();
        let mut x = 0;
        let mut previous: Option<Rows> = None;
        for (column, layer) in layers.iter().enumerate() {
            let mut rows = Rows::new(layer, previous.as_ref(), &links, column, 0);
            if let Some(before) = &previous {
                let links = &links[column - 1];
                let tracks = tracks(links, before, &rows).unwrap_or_else(|| {
                    // Without common rows there is always an order.
                    rows = Rows::new(layer, Some(before), std::slice::from_ref(links), 1, 1);
                    tracks(links, before, &rows).unwrap_or_default()
                });
                let start = x;
                x += 2 * tracks.len() + 3;
                for &(from, to) in links {
                    let (from_y, to_y) = (before.centers[&from], rows.centers[&to]);
                    let arrives = layer.iter().any(|item| item.task == to && !item.is_lane);
                    let end = if arrives { x - 1 } else { x + BOX_WIDTH - 1 };
                    let mut points = vec![(start, from_y)];
                    if from_y != to_y {
                        let track = tracks.iter().position(|task| *task == from);
                        let track = start + 1 + 2 * track.unwrap_or(0);
                        points.extend([(track, from_y), (track, to_y)]);
                    }
                    points.push((end, to_y));
                    let to = if arrives {
                        vec![id(to)]
                    } else {
                        let all = 0..columns.len();
                        let later = all.filter(|t| columns[*t] > column);
                        let later = later.filter(|t| needs[*t].contains(&from));
                        later.map(id).collect()
                    };
                    layout.lines.push(Line {
                        from: id(from),
                        to,
                        points,
                        arrives,
                    });
                }
            }
            for item in layer.iter().filter(|item| !item.is_lane) {
                let y = rows.centers[&item.task] - 1;
                layout.height = layout.height.max(y + BOX_HEIGHT);
                layout.nodes.push(Node {
                    task: id(item.task),
                    column,
                    x,
                    y,
                });
            }
            let lowest = rows.centers.values().max().map_or(0, |center| center + 1);
            layout.height = layout.height.max(lowest);
            x += BOX_WIDTH;
            layout.width = x;
            previous = Some(rows);
        }
        layout
    }

    pub fn node(&self, task: TaskId) -> Option<&Node> {
        self.nodes.iter().find(|node| node.task == task)
    }

    /// The nearest task in a direction, or the first task without a start.
    pub fn next(&self, from: Option<TaskId>, direction: Direction) -> Option<TaskId> {
        let Some(from) = from.and_then(|task| self.node(task)) else {
            return self.nodes.first().map(|node| node.task);
        };
        let candidates = self.nodes.iter().filter(|node| match direction {
            Direction::Up => node.column == from.column && node.y < from.y,
            Direction::Down => node.column == from.column && node.y > from.y,
            Direction::Left => node.column + 1 == from.column,
            Direction::Right => node.column == from.column + 1,
        });
        let nearest = candidates.min_by_key(|node| node.y.abs_diff(from.y));
        nearest.map(|node| node.task)
    }
}

/// The column of each task, and what it depends on directly. A dependency that follows from
/// others is left out, because its line would say nothing new.
fn dependencies(tasks: &[&Task]) -> (Vec<usize>, Vec<BTreeSet<usize>>) {
    let numbered = tasks.iter().enumerate();
    let indexes: BTreeMap<_, _> = numbered.map(|(index, task)| (task.id, index)).collect();
    let needs = tasks.iter().map(|task| {
        let needs = task.depends_on.iter();
        needs.filter_map(|id| indexes.get(id).copied()).collect()
    });
    let needs: Vec<BTreeSet<usize>> = needs.collect();

    let mut columns = vec![0; needs.len()];
    let mut all = needs.clone();
    // A graph has no cycles, so a way through it is never longer than this.
    for _ in 0..needs.len() {
        let mut changed = false;
        for task in 0..needs.len() {
            let column = needs[task].iter().map(|need| columns[*need] + 1).max();
            let column = column.unwrap_or(0);
            let mut indirect = all[task].clone();
            for need in &needs[task] {
                indirect.extend(&all[*need]);
            }
            if column != columns[task] || indirect.len() != all[task].len() {
                columns[task] = column;
                all[task] = indirect;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let direct = needs.iter().map(|needs| {
        let is_direct = |need: &&usize| !needs.iter().any(|other| all[*other].contains(need));
        needs.iter().filter(is_direct).copied().collect()
    });
    let direct = direct.collect();
    (columns, direct)
}

fn layers(columns: &[usize], needs: &[BTreeSet<usize>]) -> Vec<Vec<Item>> {
    let count = columns.iter().max().map_or(0, |last| last + 1);
    let mut layers = vec![Vec::new(); count];
    for (task, column) in columns.iter().enumerate() {
        let is_lane = false;
        layers[*column].push(Item { task, is_lane });
        let users = (0..needs.len()).filter(|user| needs[*user].contains(&task));
        let last = users.map(|user| columns[user]).max().unwrap_or(0);
        for layer in layers.iter_mut().take(last).skip(column + 1) {
            let is_lane = true;
            layer.push(Item { task, is_lane });
        }
    }
    layers
}

/// Which items of neighboring columns are connected.
fn links(from: &[Item], to: &[Item], needs: &[BTreeSet<usize>]) -> Vec<(usize, usize)> {
    let mut links = Vec::new();
    for item in to {
        for source in from {
            let is_linked = if item.is_lane {
                source.task == item.task
            } else {
                needs[item.task].contains(&source.task)
            };
            if is_linked {
                links.push((source.task, item.task));
            }
        }
    }
    links
}

/// Moves connected items to similar places in their columns, so that fewer lines cross.
fn sort(layers: &mut [Vec<Item>], links: &[Vec<(usize, usize)>]) {
    for sweep in 0..SWEEPS {
        let forward = sweep % 2 == 0;
        for step in 1..layers.len() {
            let (column, other) = if forward {
                (step, step - 1)
            } else {
                (layers.len() - 1 - step, layers.len() - step)
            };
            let links = &links[column.min(other)];
            let places: BTreeMap<_, _> = layers[other]
                .iter()
                .enumerate()
                .map(|(place, item)| (item.task, place))
                .collect();
            let place = |task: usize| {
                let ends = links.iter().map(|&(from, to)| {
                    let (near, far) = if forward { (to, from) } else { (from, to) };
                    (near, far)
                });
                let ends = ends.filter(|(near, _)| *near == task);
                mean(ends.map(|(_, far)| places[&far] * 1000))
            };
            // Whatever has no connection on this side goes to the end.
            layers[column].sort_by_cached_key(|item| place(item.task).unwrap_or(usize::MAX));
        }
    }
}

fn mean(values: impl Iterator<Item = usize>) -> Option<usize> {
    let (count, sum) = values.fold((0, 0), |(count, sum), value| (count + 1, sum + value));
    (count > 0).then(|| sum / count)
}

impl Rows {
    /// Places items below each other, and next to what they are connected to if possible.
    /// `links[column - 1]` are the links from the previous column.
    fn new(
        layer: &[Item],
        previous: Option<&Self>,
        links: &[Vec<(usize, usize)>],
        column: usize,
        change: usize,
    ) -> Self {
        let shift = previous.map_or(0, |previous| previous.shift) ^ change;
        let mut centers = BTreeMap::new();
        let mut free = 0;
        for item in layer {
            let wanted = previous.and_then(|previous| {
                let links = links[column - 1].iter().filter(|link| link.1 == item.task);
                mean(links.map(|link| previous.centers[&link.0]))
            });
            let wanted = wanted.map_or(0, |center| center.saturating_sub(1 + shift) / 2 * 2);
            let top = wanted.max(free);
            centers.insert(item.task, top + 1 + shift);
            free = top + if item.is_lane { LANE_ROWS } else { BOX_ROWS };
        }
        Self { centers, shift }
    }
}

/// The order, from left to right, in which lines turn between two columns. Each task has its
/// own track.
///
/// When one task's line leaves in the row in which others arrive, it has to turn before they
/// come in. Otherwise the picture would show a connection that does not exist. Returns `None`
/// if no order can do that.
fn tracks(links: &[(usize, usize)], from: &Rows, to: &Rows) -> Option<Vec<usize>> {
    let turns = links
        .iter()
        .filter(|(source, target)| from.centers[source] != to.centers[target]);
    let mut waiting: BTreeSet<usize> = turns.map(|(source, _)| *source).collect();
    let must_precede = |first: usize, second: usize| {
        first != second
            && links.iter().any(|(source, target)| {
                *source == second && to.centers[target] == from.centers[&first]
            })
    };
    let mut order = Vec::new();
    while !waiting.is_empty() {
        let free = waiting.iter().filter(|task| {
            let mut others = waiting.iter();
            !others.any(|other| must_precede(*other, **task))
        });
        // Lines that go down cross less when the lowest one turns first.
        let next = *free.max_by_key(|task| from.centers[task])?;
        waiting.remove(&next);
        order.push(next);
    }
    Some(order)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use choreographer_core::graph::Graph;

    /// A graph with the tasks 1, 2 and so on, and what each of them depends on.
    pub fn graph(needs: &[&[i64]]) -> Graph {
        let task = |(index, needs): (usize, &&[i64])| Task {
            id: TaskId(index as i64 + 1),
            milestone: None,
            title: format!("Task {}", index + 1),
            description: String::new(),
            specification: None,
            paths: Default::default(),
            agent_review: false,
            model: None,
            approach_first: None,
            depends_on: needs.iter().copied().map(TaskId).collect(),
            on_hold: None,
            images: Vec::new(),
            idea: None,
        };
        Graph {
            milestones: Vec::new(),
            tasks: needs.iter().enumerate().map(task).collect(),
            groups: Vec::new(),
        }
    }

    fn arranged(graph: &Graph) -> Layout {
        Layout::new(&graph.tasks.iter().collect::<Vec<_>>())
    }

    fn column(layout: &Layout, task: i64) -> usize {
        layout.node(TaskId(task)).unwrap().column
    }

    /// Checks what must be true for every graph.
    fn check(layout: &Layout) {
        for (index, node) in layout.nodes.iter().enumerate() {
            for other in &layout.nodes[index + 1..] {
                let apart = node.y.abs_diff(other.y) >= BOX_HEIGHT;
                assert!(node.column != other.column || apart, "boxes overlap");
            }
        }
        // All cells of all lines, by the task they come from.
        let mut cells: BTreeMap<(usize, usize, bool), BTreeSet<TaskId>> = BTreeMap::new();
        for line in &layout.lines {
            for pair in line.points.windows(2) {
                let ((x1, y1), (x2, y2)) = (pair[0], pair[1]);
                for x in x1.min(x2)..=x1.max(x2) {
                    for y in y1.min(y2)..=y1.max(y2) {
                        let inside = layout.nodes.iter().any(|node| {
                            (node.x..node.x + BOX_WIDTH).contains(&x)
                                && (node.y..node.y + BOX_HEIGHT).contains(&y)
                        });
                        assert!(!inside, "a line crosses a box");
                    }
                }
                if x1 == x2 {
                    for y in y1.min(y2)..y1.max(y2) {
                        cells.entry((x1, y, true)).or_default().insert(line.from);
                    }
                } else {
                    for x in x1..x2 {
                        cells.entry((x, y1, false)).or_default().insert(line.from);
                    }
                }
            }
        }
        // Only lines that arrive at the same task may run together.
        for ((x, y, vertical), sources) in cells {
            if sources.len() < 2 {
                continue;
            }
            assert!(!vertical, "two tasks share a track");
            let target = layout.nodes.iter().filter(|node| node.x > x);
            let target = target.filter(|node| node.y + 1 == y);
            let target = target.min_by_key(|node| node.x).unwrap().task;
            for source in sources {
                let mut lines = layout.lines.iter();
                let connected = lines.any(|l| l.from == source && l.to.contains(&target));
                assert!(connected, "{source:?} seems to lead to {target:?}");
            }
        }
    }

    #[test]
    fn a_task_comes_after_everything_it_needs() {
        let layout = arranged(&graph(&[&[], &[1], &[1], &[2, 3], &[]]));
        let columns = [1, 2, 3, 4, 5].map(|task| column(&layout, task));
        assert_eq!(columns, [0, 1, 1, 2, 0]);
        check(&layout);
    }

    #[test]
    fn a_dependency_that_follows_from_others_has_no_line() {
        let layout = arranged(&graph(&[&[], &[1], &[1, 2]]));
        let ends: Vec<_> = layout.lines.iter().map(|l| (l.from.0, l.to[0].0)).collect();
        assert_eq!(ends, [(1, 2), (2, 3)]);
    }

    #[test]
    fn a_long_line_passes_other_tasks() {
        let layout = arranged(&graph(&[&[], &[], &[1], &[3], &[2, 4]]));
        assert_eq!(column(&layout, 5), 3);
        assert!(layout.lines.iter().any(|line| !line.arrives));
        check(&layout);
    }

    #[test]
    fn many_graphs_are_drawn_without_wrong_connections() {
        // A simple generator, so that a failure can be repeated.
        let mut state: u64 = 1;
        let mut random = |limit: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (state >> 33) % limit
        };
        for size in (1..40).chain([200]) {
            let needs: Vec<Vec<i64>> = (0..size)
                .map(|task| {
                    let count = random(4).min(task);
                    (0..count).map(|_| random(task) as i64 + 1).collect()
                })
                .collect();
            let needs: Vec<_> = needs.iter().map(Vec::as_slice).collect();
            let layout = arranged(&graph(&needs));
            assert_eq!(layout.nodes.len(), size as usize);
            check(&layout);
        }
    }

    #[test]
    fn the_selection_moves_to_neighbors() {
        let layout = arranged(&graph(&[&[], &[1], &[1]]));
        let next = |from, direction| layout.next(Some(TaskId(from)), direction).map(|t| t.0);
        assert_eq!(layout.next(None, Direction::Down), Some(TaskId(1)));
        assert_eq!(next(1, Direction::Right), Some(2));
        assert_eq!(next(2, Direction::Down), Some(3));
        assert_eq!(next(3, Direction::Left), Some(1));
        assert_eq!(next(3, Direction::Right), None);
    }
}
