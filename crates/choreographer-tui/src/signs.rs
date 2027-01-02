//! The moving sign of what an agent works on. It takes the place of the still symbol.
//!
//! What draws the symbol only marks it with [`moving`]. When the frame is complete, [`draw`] looks
//! for the marks. So all signs move together, and none asks for a frame if it is scrolled away or
//! covered.

use crate::app::{App, Connection, is_running};
use crate::theme;
use choreographer_core::assignment::{Assignment, AssignmentState};
use ratatui::buffer::{Buffer, Cell};
use ratatui::style::Style;
use ratatui::text::Span;
use std::time::{Duration, Instant};

/// Each step draws the whole screen, so there are only four in a second.
const STEP: Duration = Duration::from_millis(250);
/// They have one column like the still symbol, and differ in their shape and not in the color.
const STEPS: [&str; 4] = ["\u{25d0}", "\u{25d3}", "\u{25d1}", "\u{25d2}"];
/// How the notes of the daemon begin that say what a run waits for.
const WAITS: [&str; 2] = ["Waits for its turn to run ", "Waits for a benchmark "];

#[derive(Debug, Default)]
pub struct Signs {
    /// When the first visible sign appeared.
    start: std::cell::Cell<Option<Instant>>,
}

/// Whether an agent or a command works on this now, and does not wait for anything.
pub fn works(app: &App, work: &Assignment) -> bool {
    let latest = app.latest.get(&work.id);
    app.connection == Connection::Connected
        && work.state != AssignmentState::NeedsInput
        && is_running(work)
        && latest.is_none_or(|line| !WAITS.iter().any(|waits| line.starts_with(waits)))
}

/// Marks a symbol of one column, so that it moves.
pub fn moving(symbol: Span<'static>) -> Span<'static> {
    symbol.patch_style(Style::new().underline_color(theme::MOVING))
}

/// Replaces all marked symbols by the sign of this moment.
pub fn draw(buffer: &mut Buffer, app: &App) {
    let marked = |cell: &&mut Cell| cell.underline_color == theme::MOVING;
    let mut cells = buffer.content.iter_mut().filter(marked).peekable();
    let now = app.animations.now().filter(|_| !app.pulse.is_away);
    let sign = now.filter(|_| cells.peek().is_some()).map(|now| {
        let start = app.signs.start.get().unwrap_or(now);
        app.signs.start.set(Some(start));
        let passed = now.saturating_duration_since(start).as_millis();
        let step = STEP.as_millis();
        let rest = Duration::from_millis((step - passed % step) as u64);
        app.animations.request(rest);
        STEPS[(passed / step) as usize % STEPS.len()]
    });
    if sign.is_none() {
        app.signs.start.set(None);
    }
    for cell in cells {
        cell.underline_color = Cell::EMPTY.underline_color;
        if let Some(sign) = sign {
            cell.set_symbol(sign);
        }
    }
}

#[cfg(test)]
mod tests;
