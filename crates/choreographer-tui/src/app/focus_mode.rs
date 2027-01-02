//! The focus mode: the pane with the focus keeps its colors, and the others are dimmed, the one
//! under the mouse less. `view/dimmed.rs` changes the colors.
//!
//! Only drawing knows how strong each pane is dimmed at the moment. It compares what each pane
//! should have with the drawing before, so it does not matter what has moved the focus.

use super::App;
use crate::animation::{Animations, Movement};
use crate::form::Purpose;
use crate::panes::Pane;
use choreographer_texts::tui as texts;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Position, Rect};
use std::cell::{Cell, RefCell};
use std::time::Duration;

/// How much an inactive pane is mixed with the background, from 0 to 1: the one under the mouse,
/// and all others. How far this may go with a text is in `theme::DIMMED_CONTRAST`.
pub const UNDER_MOUSE: f32 = 0.2;
pub const INACTIVE: f32 = 0.45;

const DURATION: Duration = Duration::from_millis(150);

pub const KEY: KeyCode = KeyCode::Char('Z');

/// How strong a pane is dimmed.
#[derive(Debug, Clone, Copy)]
struct Strength {
    to: f32,
    movement: Option<Movement>,
}

#[derive(Debug, Default)]
pub struct FocusMode {
    is_on: bool,
    /// What the settings said last. Only a change of it counts more than the key.
    setting: bool,
    /// By the numbers of the panes. Nothing for one that the last drawing did not show.
    strengths: RefCell<[Option<Strength>; 3]>,
    was_drawn: Cell<bool>,
    /// Where the mouse can be on a pane. Later ones are above earlier ones.
    areas: RefCell<Vec<(Pane, Rect)>>,
    /// The pane under the mouse at the last drawing.
    under: Cell<Option<Pane>>,
}

impl FocusMode {
    pub fn is_on(&self) -> bool {
        self.is_on
    }

    /// Takes over the settings. What the key chose stays if this setting is the same as before.
    pub(super) fn set(&mut self, setting: bool) {
        if setting != self.setting {
            (self.is_on, self.setting) = (setting, setting);
        }
    }

    /// Call this before each drawing. Panes that were not visible before get their colors at once.
    pub fn start_frame(&self) {
        if !self.was_drawn.replace(false) {
            self.strengths.take();
        }
        self.areas.borrow_mut().clear();
        self.under.set(None);
    }

    fn pane_at(&self, position: Position) -> Option<Pane> {
        let areas = self.areas.borrow();
        let mut above = areas.iter().rev();
        above
            .find(|(_, area)| area.contains(position))
            .map(|(pane, _)| *pane)
    }

    /// Moves every pane towards what it should have. Returns what they have now, by their numbers.
    fn advance(&self, wanted: [Option<f32>; 3], animations: &Animations) -> [f32; 3] {
        let mut strengths = self.strengths.borrow_mut();
        let now = animations.now();
        let mut current = [0.0; 3];
        for ((strength, wanted), current) in strengths.iter_mut().zip(wanted).zip(&mut current) {
            let Some(to) = wanted else {
                *strength = None;
                continue;
            };
            let strength = strength.get_or_insert(Strength { to, movement: None });
            if strength.to != to {
                strength.movement = now.map(|now| {
                    let from = strength
                        .movement
                        .map_or(strength.to, |movement| movement.at(now));
                    Movement::new(from, to, now, DURATION)
                });
                strength.to = to;
            }
            strength
                .movement
                .take_if(|movement| now.is_none_or(|now| movement.is_over(now)));
            *current = match (strength.movement, now) {
                (Some(movement), Some(now)) => {
                    movement.request(animations);
                    movement.at(now)
                }
                _ => to,
            };
        }
        current
    }
}

impl App {
    /// The pane where the user works. A form gets all keys, so its pane has the focus.
    pub fn active_pane(&self) -> Pane {
        match self.form.as_ref().map(|form| &form.purpose) {
            Some(Purpose::Message) => Pane::Planner,
            Some(_) => Pane::Details,
            None => self.panes.focused(),
        }
    }

    /// Whether the focus mode would change something here.
    pub fn can_dim(&self) -> bool {
        let visible = Pane::ALL
            .into_iter()
            .filter(|one| self.panes.is_visible(*one));
        self.pulse.has_shades && !self.covers_panes() && visible.count() > 1
    }

    pub(super) fn toggle_focus_mode(&mut self) {
        if self.covers_panes() {
            return;
        }
        if self.pulse.has_shades {
            self.focus_mode.is_on = !self.focus_mode.is_on;
        } else {
            self.notice = Some(texts::notices::FOCUS_MODE_COLORS.into());
        }
    }

    /// How strong each pane is dimmed in this drawing, by their numbers. `areas` has all visible
    /// panes, and those that slide at the end. The mouse is on none of them if a box is above.
    pub fn dimmed(&self, areas: &[(Pane, Rect)], is_covered: bool) -> [f32; 3] {
        let mode = &self.focus_mode;
        mode.was_drawn.set(true);
        if !is_covered {
            mode.areas.borrow_mut().extend(areas);
        }
        let under = self.pane_under_mouse();
        mode.under.set(under);
        let is_on = mode.is_on && self.pulse.has_shades && areas.len() > 1;
        let wanted = Pane::ALL.map(|pane| {
            let is_drawn = areas.iter().any(|(one, _)| *one == pane);
            is_drawn.then(|| match is_on && pane != self.active_pane() {
                true if under == Some(pane) => UNDER_MOUSE,
                true => INACTIVE,
                false => 0.0,
            })
        });
        mode.advance(wanted, &self.animations)
    }

    /// Whether the mouse has moved to another pane since the last drawing, and this changes colors.
    pub(super) fn dims_other_pane(&self) -> bool {
        self.focus_mode.is_on
            && self.pulse.has_shades
            && self.pane_under_mouse() != self.focus_mode.under.get()
    }

    fn pane_under_mouse(&self) -> Option<Pane> {
        let position = self.pointer.position()?;
        self.focus_mode.pane_at(position)
    }
}

#[cfg(test)]
mod tests;
