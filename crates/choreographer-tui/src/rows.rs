//! Puts items next to each other in a few lines at the top of the screen.

use std::cell::Cell;

/// The columns between two items.
const GAP: usize = 1;
/// An item is not cut below this width. Others are left out instead.
const MIN: usize = 22;
/// Items get another line before they are cut below this width.
const COMFORTABLE: usize = 34;
/// The space for a button such as " +12 more ".
const MORE: usize = 11;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Needs,
    Now,
}

/// Which items of a row are shown, if not all fit.
#[derive(Debug, Default)]
pub struct Pages {
    first: Cell<usize>,
    count: Cell<usize>,
}

impl Pages {
    /// Shows the items after those that are visible, and at the end the first ones again.
    pub fn next(&self) {
        self.first.set(self.first.get() + self.count.get().max(1));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    pub index: usize,
    pub line: usize,
    pub x: usize,
    pub width: usize,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Packed {
    pub items: Vec<Placed>,
    pub lines: usize,
    /// How many items are not visible, and where the button for them starts, in the last line.
    pub more: Option<(usize, usize)>,
}

/// Places items with these widths in at most `lines` lines.
pub fn pack(widths: &[usize], width: usize, lines: usize, pages: &Pages) -> Packed {
    let caps = |from: usize| (from.min(width)..=width).rev();
    let one = caps(COMFORTABLE).map(|cap| (cap, 1));
    let several = caps(MIN).map(|cap| (cap, lines));
    for (cap, lines) in one.chain(several) {
        // With many items, most widths are out of the question.
        let least: usize = widths.iter().map(|item| (*item).min(cap) + GAP).sum();
        if least > (width + GAP) * lines {
            continue;
        }
        let items = place(widths, 0, width, cap, lines, 0);
        if items.len() == widths.len() {
            pages.first.set(0);
            return packed(items, None);
        }
    }
    if pages.first.get() >= widths.len() {
        pages.first.set(0);
    }
    let first = pages.first.get();
    let items = place(widths, first, width, MIN.min(width), lines, MORE);
    pages.count.set(items.len());
    let last = items.last().filter(|item| item.line + 1 == lines);
    let x = last.map_or(0, |item| item.x + item.width + GAP);
    let more = widths.len() - items.len();
    let mut packed = packed(items, Some((more, x)));
    packed.lines = lines;
    packed
}

fn packed(items: Vec<Placed>, more: Option<(usize, usize)>) -> Packed {
    let lines = items.last().map_or(1, |item| item.line + 1);
    Packed { items, lines, more }
}

/// `reserve` columns at the end of the last line stay free.
fn place(
    widths: &[usize],
    first: usize,
    width: usize,
    cap: usize,
    lines: usize,
    reserve: usize,
) -> Vec<Placed> {
    let mut items = Vec::new();
    let (mut line, mut x) = (0, 0);
    for (index, item) in widths.iter().enumerate().skip(first) {
        let item = (*item).min(cap);
        let room = |line| width.saturating_sub(if line + 1 == lines { reserve } else { 0 });
        if x > 0 && x + item > room(line) {
            (line, x) = (line + 1, 0);
        }
        if line >= lines || item > room(line) {
            break;
        }
        items.push(Placed {
            index,
            line,
            x,
            width: item,
        });
        x += item + GAP;
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_are_cut_before_they_are_left_out() {
        let pages = Pages::default();
        let pack = |widths: &[usize], width, lines| {
            let packed = pack(widths, width, lines, &pages);
            let mut ends = vec![0; lines];
            for item in &packed.items {
                assert!(item.x >= ends[item.line] && item.x + item.width <= width);
                ends[item.line] = item.x + item.width;
            }
            let indexes: Vec<_> = packed.items.iter().map(|item| item.index).collect();
            (indexes, packed.lines, packed.more.map(|(more, _)| more))
        };
        assert_eq!(pack(&[], 80, 2), (vec![], 1, None));
        assert_eq!(pack(&[50, 50], 80, 2), (vec![0, 1], 1, None));
        assert_eq!(pack(&[50; 3], 80, 2), (vec![0, 1, 2], 2, None));
        assert_eq!(pack(&[50; 3], 80, 1), (vec![0, 1, 2], 1, None));
        assert_eq!(pack(&[50; 5], 60, 1), (vec![0, 1], 1, Some(3)));
        pages.next();
        assert_eq!(pack(&[50; 5], 60, 1), (vec![2, 3], 1, Some(3)));
        pages.next();
        assert_eq!(pack(&[50; 5], 60, 1), (vec![4], 1, Some(4)));
        pages.next();
        assert_eq!(pack(&[50; 5], 60, 1).0, [0, 1], "it starts again");
        for width in 0..40 {
            pack(&[50; 5], width, 1);
            pack(&[3, 90], width, 2);
        }
    }
}
