//! Drawing the cards of the board while they glide to another place.
//!
//! The columns are drawn with all cards at their final places, where the mouse finds them. Those
//! that are still on their way are then taken away there and drawn where they are now.

use super::board::lines;
use super::slide::empty_if_wide;
use crate::app::{App, Selection};
use crate::board::{Card, Cards, Column, Place, Shape};
use crate::glide::{DURATION, Glide, Kind, Spot, find};
use crate::theme;
use ratatui::Frame;
use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;
use ratatui::widgets::Widget;

/// Call this when all columns are drawn. `columns` has those that are visible, with the parts for
/// their cards.
pub fn draw_glides(
    frame: &mut Frame<'_>,
    app: &App,
    cards: &Cards,
    columns: &[(Place, Rect)],
    board: Rect,
) {
    let Some(now) = app.animations.now() else {
        app.glides.stop();
        return;
    };
    let spots = spots(app, cards, columns, board);
    let held = app.dragging.held().map(|held| Selection::Task(held.task));
    let has_shades = app.pulse.has_shades;
    let screen = frame.area().as_size();
    let animations = &app.animations;
    let before = app
        .glides
        .advance(spots.clone(), screen, held, has_shades, animations);
    if let Some(before) = before {
        let places = before.iter().map(|spot| (spot.part(), spot.selection));
        let until = now + DURATION + app.caution;
        app.hits.borrow_mut().rearrange(places, now, until);
    }

    let glides = app.glides.all();
    let glides = glides.iter().filter_map(|glide| {
        let spot = find(&spots, glide.selection)?;
        let mut cards = cards.column(spot.column).iter();
        let card = cards.find(|card| card.selection == glide.selection)?;
        Some((glide, spot, card))
    });
    let (moving, still): (Vec<_>, Vec<_>) = glides.partition(|(glide, ..)| glide.is_moving(now));
    let buffer = frame.buffer_mut();
    for (glide, spot, _) in still {
        for position in spot.part().positions() {
            let cell = &mut buffer[position];
            match glide.kind {
                Kind::New => theme::appear(cell, theme::PANE, glide.done(now)),
                _ => theme::land(cell, glide.faded(now), has_shades),
            }
        }
    }
    let pane = Style::new().bg(theme::PANE).fg(theme::TEXT);
    for (_, spot, _) in &moving {
        for position in spot.part().positions() {
            buffer[position] = Cell::EMPTY;
            buffer[position].set_style(pane);
        }
    }
    for is_above in [false, true] {
        let layer = moving.iter();
        let layer = layer.filter(|(glide, ..)| (glide.kind == Kind::Moved) == is_above);
        for (glide, spot, card) in layer {
            let area = if glide.is_across { board } else { spot.inner };
            let drawn = draw_card(app, glide, spot, card);
            let part = lay(buffer, &drawn, glide.place(spot, now), area);
            app.hits.borrow_mut().cover(part);
        }
    }
}

/// Where all cards belong, column by column.
fn spots(app: &App, cards: &Cards, columns: &[(Place, Rect)], board: Rect) -> Vec<Spot> {
    let shown = app.dragging.shown();
    let mut spots = Vec::new();
    for column in Column::ALL {
        let place = columns.iter().find(|(place, _)| place.column == column);
        let shown = shown.iter().find(|shown| shown.column == column);
        let open = place.filter(|(place, _)| place.shape == Shape::Cards);
        if let (Some((_, inner)), Some(shown)) = (open, shown) {
            spots.extend(shown.cards.iter().map(|(selection, lines)| {
                let line = lines.start as i32 - shown.first as i32;
                let height = lines.len() as u16;
                let lowest = inner.height.saturating_sub(height);
                Spot {
                    selection: *selection,
                    column,
                    inner: *inner,
                    line: Some(line),
                    height,
                    at: (
                        inner.x.into(),
                        i32::from(inner.y)
                            + match line {
                                // A part of it is visible.
                                _ if line < inner.height.into() && line + i32::from(height) > 0 => {
                                    line
                                }
                                _ => line.clamp(0, lowest.into()),
                            },
                    ),
                }
            }));
            continue;
        }
        let (inner, x) = match place {
            Some((_, inner)) => (*inner, i32::from(inner.x)),
            // It is beyond the left or the right edge of the board, as wide as the closest one.
            None => {
                let is_left =
                    |(first, _): &&(Place, Rect)| (column as usize) < first.column as usize;
                match (columns.first().filter(is_left), columns.last()) {
                    (Some((_, inner)), _) => (*inner, i32::from(board.x) - i32::from(inner.width)),
                    (None, Some((_, inner))) => (*inner, board.right().into()),
                    (None, None) => continue,
                }
            }
        };
        spots.extend(cards.column(column).iter().map(|card| Spot {
            selection: card.selection,
            column,
            inner,
            line: None,
            height: 0,
            at: (x, inner.y.into()),
        }));
    }
    spots
}

/// The whole card, as it will be at its new place.
fn draw_card(app: &App, glide: &Glide, spot: &Spot, card: &Card) -> Buffer {
    let width = spot.inner.width;
    let lines = lines(app, spot.column, card, width.into());
    let area = Rect::new(0, 0, width, lines.len() as u16);
    let mut buffer = Buffer::empty(area);
    let is_selected = app.selection == Some(card.selection);
    let background = if is_selected {
        theme::SELECTED
    } else {
        theme::RAISED
    };
    buffer.set_style(area, Style::new().bg(background).fg(theme::TEXT));
    for (line, row) in lines.into_iter().zip(area.rows()) {
        line.render(row, &mut buffer);
    }
    if glide.kind == Kind::Moved {
        buffer.set_style(area, Style::new().bg(theme::LIFTED).fg(theme::TEXT));
    }
    buffer
}

/// Lays a card over what is drawn, as far as it is inside of an area. Returns that part.
fn lay(buffer: &mut Buffer, card: &Buffer, (x, y): (i32, i32), area: Rect) -> Rect {
    let clip = |start: i32, size: u16, from: u16, to: u16| {
        let first = start.clamp(from.into(), to.into());
        let end = (start + i32::from(size)).clamp(from.into(), to.into());
        (first as u16, (end - first) as u16)
    };
    let (left, width) = clip(x, card.area.width, area.x, area.right());
    let (top, height) = clip(y, card.area.height, area.y, area.bottom());
    let part = Rect::new(left, top, width, height);
    for position in part.positions() {
        let from = Position::new(
            (i32::from(position.x) - x) as u16,
            (i32::from(position.y) - y) as u16,
        );
        buffer[position] = card[from].clone();
    }
    if !part.is_empty() {
        // Half of a wide character cannot be drawn.
        for row in part.rows() {
            empty_if_wide(buffer, row.right() - 1, row.y);
            if row.x > area.x {
                empty_if_wide(buffer, row.x - 1, row.y);
            }
        }
    }
    part
}

#[cfg(test)]
mod tests;
