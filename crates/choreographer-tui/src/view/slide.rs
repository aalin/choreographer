//! Drawing the side panes while they slide in or out.
//!
//! A pane slides over the others like a sheet of paper. It has its final width from the start,
//! and the edge of the screen cuts it off. The panes below are laid out as if it was hidden: this
//! is their new layout if it hides, and still the old one if it appears. So their text moves only
//! once, and a pane that turns around needs no other layout.

use super::{borders, chat, draw_frame, draw_keys, pane_hints, plan};
use crate::app::App;
use crate::panes::{GAP, Pane, Place};
use crate::selection::Region;
use crate::slide::Sliding;
use crate::theme;
use ratatui::Frame;
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Span;

/// The columns at the outer edge of a title with the button that hides and shows the pane, and the
/// free ones beside it.
const CORNER: u16 = 5;

/// A complete side pane with its border.
pub struct Sheet {
    pane: Pane,
    /// Where it is on the screen when it does not move.
    area: Rect,
    visible: u16,
    /// Row by row.
    cells: Vec<Cell>,
}

/// Draws the panes that slide, and takes them off the screen again. This has to happen before
/// anything else is drawn there.
pub fn draw_sheets(frame: &mut Frame<'_>, app: &App, area: Rect) -> Vec<Sheet> {
    let sliding = app.animations.now().map(|now| app.slides.sliding(now));
    let sliding = sliding.unwrap_or_default();
    keep_in_view(app, !sliding.is_empty());
    let sliding = sliding.into_iter();
    sliding
        .map(|sliding| draw_sheet(frame, app, area, sliding))
        .collect()
}

/// What was selected during a movement is moved into view again at its end.
fn keep_in_view(app: &App, is_moving: bool) {
    let mut revealed = app.slides.revealed.take();
    for (reveal, revealed) in [&app.reveal, &app.trail.reveal]
        .into_iter()
        .zip(&mut revealed)
    {
        *revealed |= reveal.get();
        if !is_moving && *revealed {
            reveal.set(true);
        }
    }
    if is_moving {
        app.slides.revealed.set(revealed);
    }
}

fn draw_sheet(frame: &mut Frame<'_>, app: &App, area: Rect, sliding: Sliding) -> Sheet {
    let Sliding {
        pane,
        width,
        visible,
    } = sliding;
    let sheet = Rect {
        x: match pane {
            Pane::Planner => area.right().saturating_sub(width + GAP),
            _ => area.x,
        },
        width: width + GAP,
        ..area
    };
    let sheet = sheet.intersection(area);
    let (x, border) = match pane {
        Pane::Planner => (sheet.x + GAP, sheet.x),
        _ => (sheet.x, sheet.right() - GAP),
    };
    let inside = Rect {
        x,
        width: sheet.width - GAP,
        ..sheet
    };
    let border = Rect {
        x: border,
        width: GAP,
        ..sheet
    };

    let is_shown = app.panes.is_visible(pane);
    app.hits.borrow_mut().start_sheet();
    let tabs = vec![pane];
    let inner = draw_frame(frame, app, &Place { shown: pane, tabs }, inside);
    let has_more = match pane {
        Pane::Planner => chat::draw_planner(frame, app, inner),
        _ => plan::draw_tasks(frame, app, inner),
    };
    let hints = pane_hints(app, pane, has_more.is_some());
    draw_keys(frame, app, inside, inside.width, &hints);
    borders::draw_handle(frame.buffer_mut(), border, false);
    app.hits.borrow_mut().end_sheet(is_shown);
    if pane == Pane::Planner {
        app.selecting.borrow_mut().cover(Region::Conversation);
    }

    let empty = Style::new().fg(theme::TEXT).bg(theme::BACKGROUND);
    let mut cells = Vec::with_capacity(sheet.area() as usize);
    for position in sheet.positions() {
        let cell = std::mem::replace(&mut frame.buffer_mut()[position], Cell::EMPTY);
        frame.buffer_mut()[position].set_style(empty);
        cells.push(cell);
    }
    Sheet {
        pane,
        area: sheet,
        visible: visible.min(sheet.width),
        cells,
    }
}

/// Lays the visible parts of the sheets over the other panes. The mouse does nothing there, except
/// on the buttons that hide and show the panes, which do not move. Returns where these parts are.
pub fn lay_over(
    frame: &mut Frame<'_>,
    app: &App,
    area: Rect,
    sheets: Vec<Sheet>,
) -> Vec<(Pane, Rect)> {
    let mut parts = Vec::new();
    if let (Some(now), Some(end)) = (app.animations.now(), app.slides.end()) {
        app.hits.borrow_mut().slide(now, end + app.caution);
    }
    let mut corners = Vec::new();
    for sheet in sheets {
        let hidden = sheet.area.width - sheet.visible;
        let (x, first) = match sheet.pane {
            Pane::Planner => (sheet.area.x + hidden, 0),
            _ => (sheet.area.x, hidden),
        };
        let part = Rect {
            x,
            width: sheet.visible,
            ..sheet.area
        };
        let rows = sheet.cells.chunks(usize::from(sheet.area.width).max(1));
        for (row, cells) in part.rows().zip(rows) {
            let cells = cells[usize::from(first)..].iter();
            for (position, cell) in row.positions().zip(cells) {
                frame.buffer_mut()[position] = cell.clone();
            }
            // Half of a wide character cannot be drawn.
            if row.width > 0 {
                empty_if_wide(frame.buffer_mut(), row.right() - 1, row.y);
                if row.x > area.x {
                    empty_if_wide(frame.buffer_mut(), row.x - 1, row.y);
                }
            }
        }
        app.hits.borrow_mut().cover(part);
        parts.push((sheet.pane, part));
        // Without these columns, parts of the title would appear on both sides of the button.
        let corner = Rect {
            height: sheet.area.height.min(1),
            ..sheet.area
        };
        let positions = corner.positions().zip(sheet.cells);
        let cells: Vec<_> = match sheet.pane {
            Pane::Planner => positions
                .skip(usize::from(corner.width.saturating_sub(CORNER)))
                .collect(),
            _ => positions.take(CORNER.into()).collect(),
        };
        corners.push((sheet.pane, cells));
    }
    // Like in the title of a pane, the last column stays free.
    let line = Rect::new(area.x, area.y, area.width.saturating_sub(1), 1).intersection(area);
    for (pane, cells) in corners {
        for (position, cell) in cells {
            frame.buffer_mut()[position] = cell;
        }
        borders::draw_toggle(
            frame,
            &mut app.hits.borrow_mut(),
            pane,
            app.panes.is_visible(pane),
            line,
        );
    }
    parts
}

pub fn empty_if_wide(buffer: &mut Buffer, x: u16, y: u16) {
    let cell = &mut buffer[(x, y)];
    if Span::raw(cell.symbol()).width() > 1 {
        cell.set_symbol(" ");
    }
}

#[cfg(test)]
mod tests;
