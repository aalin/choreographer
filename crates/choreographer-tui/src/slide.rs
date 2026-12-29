//! Which side panes slide in or out, and how far they are. `view/slide.rs` draws them.
//!
//! Nothing but drawing knows about this. [`Panes`] has its final state at once, and each drawing
//! compares it with the one before. So it does not matter what has hidden or shown a pane.

use crate::animation::{Animations, Movement};
use crate::layout::PaneLayout;
use crate::panes::{GAP, Pane, Panes};
use ratatui::layout::Size;
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

const DURATION: Duration = Duration::from_millis(180);

/// A side pane that slides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sliding {
    pub pane: Pane,
    /// Its width does not change while it slides.
    pub width: u16,
    /// How many columns of the pane and its border are visible.
    pub visible: u16,
}

#[derive(Debug, Clone, Copy, Default)]
struct Side {
    is_shown: bool,
    width: u16,
    /// From 0, hidden, to 1.
    movement: Option<Movement>,
}

#[derive(Debug, Default)]
pub struct Slides {
    sides: RefCell<[Side; 2]>,
    /// The terminal and the widths at the last drawing. Nothing if it showed no panes.
    before: Cell<Option<(Size, PaneLayout)>>,
    /// Whether the graph and the linked tasks have moved what is selected into view while a pane
    /// was sliding. The middle pane can get narrower at the end.
    pub revealed: Cell<[bool; 2]>,
}

const SIDES: [Pane; 2] = [Pane::Tasks, Pane::Planner];

impl Slides {
    /// Compares the panes with those of the last drawing, and starts, turns or ends movements.
    pub fn advance(&self, panes: &Panes, screen: Size, animations: &Animations) {
        let (tasks, planner) = panes.widths(screen.width);
        let Some(now) = animations.now() else {
            return self.stop(panes);
        };
        // Only whether a pane is hidden may differ.
        let layout = PaneLayout {
            tasks_hidden: false,
            planner_hidden: false,
            ..panes.layout()
        };
        let before = self.before.replace(Some((screen, layout)));
        let may_move = !panes.has_jumped.take()
            && panes.grabbed().is_none()
            && before == Some((screen, layout));
        for (side, width) in self.sides.borrow_mut().iter_mut().zip([tasks, planner]) {
            let is_shown = width > 0;
            side.movement
                .take_if(|movement| !may_move || movement.is_over(now));
            if may_move && is_shown != side.is_shown {
                let to = f32::from(u8::from(is_shown));
                match &mut side.movement {
                    Some(movement) => movement.turn(to, now),
                    None => {
                        side.movement = Some(Movement::new(1.0 - to, to, now, DURATION));
                        // One that hides keeps the width that it had.
                        if is_shown {
                            side.width = width;
                        }
                    }
                }
            }
            side.is_shown = is_shown;
            match &side.movement {
                Some(movement) => movement.request(animations),
                None => side.width = width,
            }
        }
        let is_moving = self.sides.borrow().map(|side| side.movement.is_some());
        panes.moving.set(is_moving);
    }

    /// Ends all movements, because the panes are not drawn or because nothing may move.
    pub fn stop(&self, panes: &Panes) {
        self.before.set(None);
        for side in self.sides.borrow_mut().iter_mut() {
            side.movement = None;
        }
        panes.moving.set([false; 2]);
    }

    /// The panes that slide at this time.
    pub fn sliding(&self, now: Instant) -> Vec<Sliding> {
        let sides = self.sides.borrow();
        let sliding = SIDES
            .into_iter()
            .zip(sides.iter())
            .filter_map(|(pane, side)| {
                let columns = f32::from(side.width + GAP) * side.movement?.at(now);
                Some(Sliding {
                    pane,
                    width: side.width,
                    visible: columns.round() as u16,
                })
            });
        sliding.collect()
    }

    /// When the last movement ends.
    pub fn end(&self) -> Option<Instant> {
        let sides = self.sides.borrow();
        let movements = sides.iter().filter_map(|side| side.movement);
        movements.map(|movement| movement.end()).max()
    }
}
