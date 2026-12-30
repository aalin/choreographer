//! The places of rectangles in a map, each as large as its share, and as square as possible.

use ratatui::layout::Rect;

/// A cell of a terminal is about twice as high as it is wide.
const HEIGHT: f64 = 2.0;

/// A rectangle, and how many items it stands for, beginning with this one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub area: Rect,
    pub first: usize,
    pub count: usize,
}

/// Fills an area with sizes that are sorted, the largest first. Those that would get less than
/// `least` columns and rows are in one rectangle together, which is the last. If even that is too
/// small, it is missing, so the caller has to say what the places do not have.
pub fn layout(sizes: &[u64], area: Rect, least: (u16, u16)) -> Vec<Place> {
    let sizes: Vec<_> = sizes.iter().copied().take_while(|size| *size > 0).collect();
    if sizes.is_empty() || area.is_empty() {
        return Vec::new();
    }
    let fits = |area: &Rect| area.width >= least.0 && area.height >= least.1;
    let cells = usize::from(area.width) * usize::from(area.height);
    let most = cells / usize::from(least.0 * least.1).max(1);
    for single in (1..=sizes.len().min(most.max(1))).rev() {
        let rest: u64 = sizes[single..].iter().sum();
        let mut shown = sizes[..single].to_vec();
        // It is the last one also if it is larger than others.
        shown.extend((rest > 0).then_some(rest));
        let areas = squarify(&shown, area);
        if areas[..single].iter().all(fits) && areas[single..].iter().all(fits) {
            return places(&areas, single, sizes.len());
        }
    }
    // The first ones need so much that nothing else is visible.
    for single in (1..=sizes.len().min(most.max(1))).rev() {
        let areas = squarify(&sizes[..single], area);
        if single == 1 || areas.iter().all(fits) {
            return places(&areas, single, single);
        }
    }
    Vec::new()
}

fn places(areas: &[Rect], single: usize, all: usize) -> Vec<Place> {
    let places = areas.iter().enumerate().map(|(index, area)| Place {
        area: *area,
        first: index,
        count: if index < single { 1 } else { all - single },
    });
    places.collect()
}

/// Puts rectangles in rows along the shorter side of what is left, each row with as many as make it
/// more square. Neighbours share their edges before these are rounded, so there is no gap and
/// nothing overlaps.
fn squarify(sizes: &[u64], area: Rect) -> Vec<Rect> {
    let total: f64 = sizes.iter().map(|size| *size as f64).sum();
    let (mut x, mut y) = (0.0, 0.0);
    let (right, bottom) = (f64::from(area.width), f64::from(area.height) * HEIGHT);
    let scale = right * bottom / total;
    let sizes: Vec<_> = sizes.iter().map(|size| *size as f64 * scale).collect();
    let mut areas = Vec::new();
    let mut rest = &sizes[..];
    while !rest.is_empty() {
        let (width, height) = (right - x, bottom - y);
        let is_column = width >= height;
        let side = width.min(height).max(f64::MIN_POSITIVE);
        let worst = |row: &[f64]| {
            let thickness = row.iter().sum::<f64>() / side;
            let ratios = row.iter().map(|size| {
                let length = size / thickness;
                (length / thickness).max(thickness / length)
            });
            ratios.fold(0.0, f64::max)
        };
        let mut count = 1;
        while count < rest.len() && worst(&rest[..=count]) <= worst(&rest[..count]) {
            count += 1;
        }
        let (row, others) = rest.split_at(count);
        rest = others;
        let is_last = rest.is_empty();
        let thickness = row.iter().sum::<f64>() / side;
        let end = match (is_column, is_last) {
            (true, true) => right,
            (false, true) => bottom,
            (true, false) => x + thickness,
            (false, false) => y + thickness,
        };
        let mut start = if is_column { y } else { x };
        for (index, size) in row.iter().enumerate() {
            let next = match (index + 1 == count, is_column) {
                (true, true) => bottom,
                (true, false) => right,
                _ => start + size / thickness,
            };
            areas.push(match is_column {
                true => rounded(area, [x, start, end, next]),
                false => rounded(area, [start, y, next, end]),
            });
            start = next;
        }
        if is_column {
            x = end;
        } else {
            y = end;
        }
    }
    areas
}

fn rounded(area: Rect, [left, top, right, bottom]: [f64; 4]) -> Rect {
    let column = |x: f64| (x.round() as u16).min(area.width);
    let row = |y: f64| ((y / HEIGHT).round() as u16).min(area.height);
    let (x, y) = (column(left), row(top));
    Rect::new(
        area.x + x,
        area.y + y,
        column(right).saturating_sub(x),
        row(bottom).saturating_sub(y),
    )
}

/// The rectangle to which an arrow key leads: the closest one that begins beyond the edge. What is
/// beside the current one comes before what is only further away in the same direction.
pub fn neighbor(areas: &[Rect], from: usize, (x, y): (i32, i32)) -> Option<usize> {
    let edges = |area: Rect| {
        let across = [i32::from(area.x), i32::from(area.right())];
        let down = [i32::from(area.y) * 2, i32::from(area.bottom()) * 2];
        // Along the movement, and across it.
        if x != 0 {
            [across, down]
        } else {
            [down, across]
        }
    };
    let here = edges(*areas.get(from)?);
    let is_forward = x + y > 0;
    let others = areas.iter().enumerate().filter_map(|(index, area)| {
        let there = edges(*area);
        let distance = match is_forward {
            true => there[0][0] - here[0][1],
            false => here[0][0] - there[0][1],
        };
        // How far it is to the side of the current one.
        let aside = (there[1][0] - here[1][1]).max(here[1][0] - there[1][1]) + 1;
        let start = (there[1][0] - here[1][0]).abs();
        (index != from && distance >= 0).then_some(((aside.max(0) * 4 + distance, start), index))
    });
    others.min().map(|(_, index)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn areas_match_the_shares_and_cover_everything_once() {
        let all = Rect::new(3, 5, 116, 30);
        let sizes = [1_600_000, 326_000, 253_000, 241_000, 90_000, 60_000];
        let places = layout(&sizes, all, (8, 2));
        assert_eq!(places.len(), sizes.len());
        let total: u64 = sizes.iter().sum();
        for place in &places {
            let share = sizes[place.first] as f64 / total as f64;
            let shown = f64::from(place.area.area()) / f64::from(all.area());
            assert!((share - shown).abs() < 0.02, "{share} is shown as {shown}");
        }
        for position in all.positions() {
            let here = places.iter().filter(|one| one.area.contains(position));
            assert_eq!(here.count(), 1, "{position:?}");
        }
        let covered: u32 = places.iter().map(|one| one.area.area()).sum();
        assert_eq!(covered, all.area(), "nothing is outside");
    }

    #[test]
    fn what_is_too_small_is_combined_or_left_out() {
        let all = Rect::new(0, 0, 60, 12);
        let mut sizes = vec![5000, 3000];
        sizes.extend([20; 60]);
        sizes.push(0);
        let places = layout(&sizes, all, (8, 2));
        assert!(
            places
                .iter()
                .all(|one| one.area.width >= 8 && one.area.height >= 2)
        );
        let last = places.last().unwrap();
        assert!(last.count > 1);
        assert_eq!(last.first + last.count, 62, "without the one of nothing");

        let places = layout(&[1_000_000, 1], all, (8, 2));
        let expected = Place {
            area: all,
            first: 0,
            count: 1,
        };
        assert_eq!(places, [expected]);
        assert_eq!(layout(&[0, 0], all, (8, 2)), []);
        assert_eq!(layout(&[1], Rect::new(0, 0, 0, 5), (8, 2)), []);
    }

    #[test]
    fn arrows_lead_to_what_is_beside() {
        let areas = [
            Rect::new(0, 0, 40, 20),
            Rect::new(40, 0, 20, 10),
            Rect::new(40, 10, 20, 10),
            Rect::new(60, 0, 10, 20),
        ];
        let go = |from, way| neighbor(&areas, from, way);
        assert_eq!(go(0, (1, 0)), Some(1));
        assert_eq!(go(1, (0, 1)), Some(2));
        assert_eq!(go(2, (1, 0)), Some(3));
        assert_eq!(go(3, (-1, 0)), Some(1));
        assert_eq!(go(2, (-1, 0)), Some(0));
        assert_eq!(go(0, (0, 1)), None);
    }
}
