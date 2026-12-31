//! The state of the view of what tokens and dollars were spent on, and how its bars are filled. The
//! core's `spent.rs` calculates the numbers. `usage/map.rs` finds the places in the map.

pub mod context;
pub mod map;

use crate::animation::{Animations, Movement};
use choreographer_core::spent::{By, Measure, Numbers, Of, Period};
use choreographer_core::usage::Spending;
use context::Context;
use jiff::tz::TimeZone;
use ratatui::layout::Rect;
use std::cell::{Cell, RefCell};
use std::time::Duration;

/// How long bars grow.
const GROWTH: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Shape {
    #[default]
    List,
    Map,
}

/// How the cells of a bar are filled, from its start: the index of a part, and how many eighths of
/// the cell. `scale` fills all cells. `grown` is 1 when the bar has its size.
pub fn bar(parts: [u64; 3], scale: u64, cells: usize, grown: f32) -> Vec<(usize, u8)> {
    let size = parts.into_iter().fold(0, u64::saturating_add);
    if size == 0 || scale == 0 {
        return Vec::new();
    }
    let full = size as f64 / scale as f64 * cells as f64;
    // Something is never drawn as nothing.
    let eighths = (full * f64::from(grown) * 8.0).round().max(1.0) as usize;
    let eighths = eighths.min(cells * 8);
    let part = |cell: usize| {
        let mut here = (cell as f64 + 0.5) / full * size as f64;
        let part = parts.iter().position(|part| {
            here -= *part as f64;
            here < 0.0
        });
        // The middle of the last cell can be behind the end.
        part.or_else(|| parts.iter().rposition(|part| *part > 0))
            .unwrap_or(0)
    };
    let cells = (0..eighths.div_ceil(8)).map(|cell| {
        let filled = (eighths - cell * 8).min(8) as u8;
        (part(cell), filled)
    });
    cells.collect()
}

/// The request for the numbers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Request {
    #[default]
    None,
    /// It is on its way, and has no number yet.
    Sent,
    Waits(u64),
}

/// A rectangle of the map as it was drawn. What is too small is in one together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tile {
    pub area: Rect,
    pub of: Vec<Of>,
    /// The milestone around it, if the map shows milestones.
    pub within: Option<Of>,
}

/// The view while it is open, and what the user chose in it, which stays when it is closed.
#[derive(Debug, Default)]
pub struct Spent {
    is_open: bool,
    pub numbers: Option<Numbers>,
    /// Why the numbers did not arrive.
    pub problem: Option<String>,
    request: Request,
    /// Something was used since the last request.
    is_old: bool,
    pub period: Period,
    pub by: By,
    pub shape: Shape,
    /// It has no meaning in dollars, but comes back with the tokens.
    pub with_cached: bool,
    pub in_dollars: bool,
    /// The milestone whose tasks are shown.
    pub within: Option<Of>,
    /// What the runs are shown of.
    pub details: Option<Of>,
    /// What fills the context of an agent, instead of the runs.
    pub context: Option<Context>,
    pub selected: Option<Of>,
    /// The chosen column of the chart.
    pub column: Option<usize>,
    /// The first visible row, and that of the details.
    pub top: Cell<usize>,
    pub details_top: Cell<usize>,
    /// The next drawing has to show the selected row.
    pub reveal: Cell<bool>,
    /// What the last drawing had.
    pub tiles: RefCell<Vec<Tile>>,
    pub columns: Cell<usize>,
    has_changed: Cell<bool>,
    growth: Cell<Option<Movement>>,
}

impl Spent {
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn open(&mut self) {
        self.is_open = true;
        self.is_old = true;
        self.problem = None;
        self.within = None;
        self.details = None;
        self.context = None;
        self.column = None;
        self.top.set(0);
        self.grow();
    }

    pub fn close(&mut self) {
        self.is_open = false;
        self.context = None;
    }

    pub fn measure(&self) -> Measure {
        match (self.in_dollars, self.with_cached) {
            (true, _) => Measure::Dollars,
            (false, true) => Measure::WithCached,
            (false, false) => Measure::Tokens,
        }
    }

    /// The bars grow from nothing with the next drawing.
    pub fn grow(&self) {
        self.has_changed.set(true);
    }

    /// The part of their size that all bars have in this frame.
    pub fn grown(&self, animations: &Animations) -> f32 {
        let has_changed = self.has_changed.take();
        let Some(now) = animations.now() else {
            self.growth.set(None);
            return 1.0;
        };
        if has_changed {
            self.growth.set(Some(Movement::new(0.0, 1.0, now, GROWTH)));
        }
        let growth = self.growth.get().filter(|growth| !growth.is_over(now));
        self.growth.set(growth);
        growth.map_or(1.0, |growth| {
            growth.request(animations);
            growth.at(now)
        })
    }

    /// Something ended, so there are new numbers.
    pub fn changed(&mut self) {
        self.is_old = true;
        if let Some(context) = &mut self.context {
            context.changed();
        }
    }

    /// Whether to ask for the numbers now. There is only one request at a time.
    pub fn asks(&mut self) -> bool {
        let asks = self.is_open && self.is_old && self.request == Request::None;
        if asks {
            self.request = Request::Sent;
            self.is_old = false;
        }
        asks
    }

    /// The request got this number, or could not be sent.
    pub fn requested(&mut self, request: Option<u64>) {
        self.request = request.map_or(Request::None, Request::Waits);
    }

    /// The daemon went away, and the answer with it.
    pub fn disconnected(&mut self) {
        self.request = Request::None;
        self.is_old = true;
        if let Some(context) = &mut self.context {
            context.disconnected();
        }
    }

    /// The first visible line of what the details show.
    pub fn details_line(&self) -> &Cell<usize> {
        match &self.context {
            Some(context) => &context.top,
            None => &self.details_top,
        }
    }

    /// Whether this answers the request for the numbers.
    pub fn answered(&mut self, request: u64, problem: Option<&str>) -> bool {
        if self.request != Request::Waits(request) {
            return false;
        }
        self.request = Request::None;
        self.problem = problem.map(str::to_owned);
        true
    }

    pub fn arrived(&mut self, spending: Spending, zone: &TimeZone) {
        if self.numbers.is_none() {
            self.grow();
        }
        self.numbers = Some(Numbers::new(spending, zone));
    }
}

#[cfg(test)]
pub mod tests;
