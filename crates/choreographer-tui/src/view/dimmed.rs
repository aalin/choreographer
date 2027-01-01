//! Dims the inactive panes in the focus mode. This changes the cells of panes that are complete,
//! before boxes are drawn above them.

use super::is_covered;
use crate::app::App;
use crate::graphics;
use crate::panes::{GAP, Pane};
use crate::theme;
use ratatui::Frame;
use ratatui::layout::Rect;
use std::collections::HashMap;

/// `panes` are next to each other, and the visible parts of the `sheets` that slide are above them.
pub fn draw(frame: &mut Frame<'_>, app: &App, panes: &[(Pane, Rect)], sheets: &[(Pane, Rect)]) {
    let all = [panes, sheets].concat();
    let strengths = app.dimmed(&all, is_covered(app));
    if strengths.iter().all(|strength| *strength <= 0.0) {
        return;
    }
    let of = |pane: Pane| strengths[pane.number() - 1];
    // A border belongs to both panes, so it is only dimmed as much as the brighter one.
    let between = |one: Pane, other: Pane| of(one).min(of(other));

    // What is above something else comes later.
    let mut parts: Vec<(Rect, f32)> = panes
        .iter()
        .map(|(pane, area)| (*area, of(*pane)))
        .collect();
    for pair in panes.windows(2) {
        let [(left, area), (right, _)] = pair else {
            continue;
        };
        let held = match left {
            Pane::Tasks => Pane::Tasks,
            _ => Pane::Planner,
        };
        if app.panes.grabbed() != Some(held) {
            let border = Rect::new(area.right(), area.y, GAP, area.height);
            parts.push((border, between(*left, *right)));
        }
    }
    for (pane, area) in sheets.iter().filter(|(_, area)| !area.is_empty()) {
        let (x, beside) = match pane {
            Pane::Planner => (area.x, panes.last()),
            _ => (area.right() - GAP, panes.first()),
        };
        let border = Rect {
            x,
            width: GAP,
            ..*area
        };
        let beside = beside.map_or(*pane, |(beside, _)| *beside);
        parts.push((*area, of(*pane)));
        parts.push((border, between(*pane, beside)));
    }

    // Few colors are on the screen, and each has to be checked for its contrast.
    let mut known = HashMap::new();
    let screen = frame.area();
    for (index, (area, strength)) in parts.iter().enumerate() {
        if *strength <= 0.0 {
            continue;
        }
        for position in area.intersection(screen).positions() {
            let is_below = |(above, _): &(Rect, f32)| above.contains(position);
            if parts[index + 1..].iter().any(is_below) {
                continue;
            }
            let cell = &mut frame.buffer_mut()[position];
            let (text, background) = *known
                .entry((cell.fg, cell.bg, strength.to_bits()))
                .or_insert_with(|| theme::dim(cell.fg, cell.bg, *strength));
            // The color of the text names the picture for the terminal.
            if !graphics::is_placeholder(cell.symbol()) {
                cell.fg = text;
            }
            cell.bg = background;
        }
    }
}
