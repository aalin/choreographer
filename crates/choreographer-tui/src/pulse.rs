//! How strongly NEEDS YOU lights up. `view/status.rs` draws it.
//!
//! Like the slides, this belongs to drawing: each drawing compares what waits for the user with
//! what waited at the one before.

use crate::app::App;
use crate::notify::{Subject, subjects};
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

const PERIOD: Duration = Duration::from_millis(2500);
/// How strong the soft pulse gets. A flash gets to 1.
const SOFT: f32 = 1.0 / 3.0;
/// Each new frame draws the whole screen, so there are only as many as it needs to look soft.
const FRAME: Duration = Duration::from_millis(125);

/// Something new flashes this often, and only once while the user deals with something.
const FLASHES: u32 = 3;
const FLASH: Duration = Duration::from_millis(660);
const FLASH_FRAME: Duration = Duration::from_millis(50);

#[derive(Debug, Default)]
pub struct Pulse {
    /// Whether the terminal has colors between two others.
    pub has_shades: bool,
    /// The terminal has reported that the user looks at something else. Its notifications tell
    /// them then, and what is new flashes when they come back.
    pub is_away: bool,
    /// What waited at the last drawing.
    known: RefCell<Vec<Subject>>,
    /// When the last flashes began. Nothing if they are over.
    flash: Cell<Option<Instant>>,
    /// When the soft pulse began. Nothing while the label is still.
    start: Cell<Option<Instant>>,
}

impl Pulse {
    /// The daemon has sent everything, at the start or after a new connection. Nothing in it is
    /// news.
    pub fn opened(&self, app: &App) {
        self.known.replace(subjects(app));
        self.flash.set(None);
    }

    /// How strong the label is in this frame, from 0 to 1. Asks for the next frame if it moves.
    pub fn strength(&self, app: &App) -> f32 {
        let Some(now) = app
            .animations
            .now()
            .filter(|_| self.has_shades && !self.is_away)
        else {
            self.start.set(None);
            return 0.0;
        };
        let waiting = subjects(app);
        let before = self.known.replace(waiting.clone());
        if waiting.iter().any(|one| !before.contains(one)) {
            self.flash.set(Some(now));
            self.start.set(None);
        }
        let is_calm = waiting.is_empty() || app.form.is_some() || app.deciding().is_some();
        let flashes = match (waiting.is_empty(), is_calm) {
            (true, _) => 0,
            (_, true) => 1,
            _ => FLASHES,
        };
        if let Some(flash) = self.flash.get() {
            let passed = now.saturating_duration_since(flash);
            if passed < FLASH * flashes {
                app.animations.request(FLASH_FRAME);
                return wave(passed, FLASH);
            }
            self.flash.set(None);
        }
        if is_calm {
            self.start.set(None);
            return 0.0;
        }
        let start = self.start.get().unwrap_or(now);
        self.start.set(Some(start));
        app.animations.request(FRAME);
        SOFT * wave(now.saturating_duration_since(start), PERIOD)
    }
}

/// Goes softly from 0 to 1 and back in each period.
fn wave(passed: Duration, period: Duration) -> f32 {
    let part = (passed.as_millis() % period.as_millis()) as f32 / period.as_millis() as f32;
    (1.0 - (part * std::f32::consts::TAU).cos()) / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::Animations;
    use crate::app::Message;
    use crate::app::tests::{event, planned_work, press};
    use crate::theme;
    use crate::view::tests::cells;
    use choreographer_core::assignment::AssignmentState::{self, InReview, NeedsInput, Running};
    use choreographer_core::protocol::Event;
    use ratatui::crossterm::event::KeyCode;

    /// A TUI with a clock that only the test moves.
    struct Tui {
        app: App,
        now: Instant,
    }

    impl Tui {
        /// With work that is known from the start.
        fn new(states: &[AssignmentState]) -> Self {
            let mut app = planned_work(states);
            app.animations = Animations::new(true);
            app.pulse.has_shades = true;
            app.pulse.opened(&app);
            let now = Instant::now();
            Self { app, now }
        }

        /// Draws all frames of this time. Returns the highest strength, and how many there were.
        fn run(&mut self, milliseconds: u64) -> (f32, usize) {
            let end = self.now + Duration::from_millis(milliseconds);
            let (mut highest, mut frames) = (0.0_f32, 0);
            while self.now < end {
                self.app.animations.set_time(self.now);
                self.app.animations.start_frame();
                highest = highest.max(self.app.pulse.strength(&self.app));
                frames += 1;
                match self.app.animations.idle(self.now) {
                    Some(idle) => self.now += idle,
                    None => self.now = end,
                }
            }
            self.now = end;
            (highest, frames)
        }

        fn change(&mut self, index: usize, state: AssignmentState) {
            let mut assignment = self.app.assignments[index].clone();
            assignment.state = state;
            event(&mut self.app, Event::AssignmentChanged { assignment });
        }
    }

    const STILL: (f32, usize) = (0.0, 1);

    #[test]
    fn it_pulses_softly_with_few_frames_while_something_waits() {
        let mut tui = Tui::new(&[NeedsInput, Running]);
        let (highest, frames) = tui.run(10_000);
        assert!((highest - SOFT).abs() < 0.01, "{highest}");
        assert_eq!(frames, 80);

        tui.change(0, Running);
        assert_eq!(tui.run(10_000), STILL);
    }

    #[test]
    fn something_new_flashes_and_then_pulses() {
        let mut tui = Tui::new(&[NeedsInput, Running]);
        tui.run(3000);
        tui.change(1, InReview);
        for _ in 0..FLASHES {
            assert!(tui.run(660).0 > 0.95);
        }
        assert!((tui.run(5000).0 - SOFT).abs() < 0.01);
    }

    #[test]
    fn the_same_work_is_new_again_after_nothing_waited() {
        let mut tui = Tui::new(&[NeedsInput]);
        for (state, is_new) in [(NeedsInput, false), (Running, false), (NeedsInput, true)] {
            tui.change(0, state);
            tui.app.animations.set_time(tui.now);
            cells(&tui.app, 120, 40);
            assert_eq!(tui.app.pulse.flash.get().is_some(), is_new);
        }
    }

    #[test]
    fn it_is_still_while_the_user_decides_or_writes() {
        let mut tui = Tui::new(&[NeedsInput, Running, Running]);
        tui.run(1000);
        press(&mut tui.app, 'o');
        tui.app.update(Message::Key(KeyCode::Esc.into()));
        assert!(tui.app.form.is_none() && tui.app.deciding().is_some());
        assert_eq!(tui.run(5000), STILL);

        // Something new flashes once.
        tui.change(1, InReview);
        assert!(tui.run(660).0 > 0.95);
        assert_eq!(tui.run(5000), STILL);

        let mut tui = Tui::new(&[NeedsInput, Running]);
        press(&mut tui.app, 'm');
        assert!(tui.app.form.is_some() && tui.app.deciding().is_none());
        assert_eq!(tui.run(5000), STILL);
        tui.app.update(Message::Key(KeyCode::Esc.into()));
        assert!(tui.run(5000).0 > 0.3);
    }

    #[test]
    fn it_waits_until_the_user_comes_back() {
        let mut tui = Tui::new(&[NeedsInput, Running]);
        tui.app.pulse.is_away = true;
        tui.change(1, InReview);
        assert_eq!(tui.run(5000), STILL);
        tui.app.pulse.is_away = false;
        assert!(tui.run(660).0 > 0.95);
    }

    #[test]
    fn nothing_moves_without_animations_or_shades() {
        let mut tui = Tui::new(&[NeedsInput]);
        tui.app.animations = Animations::new(false);
        assert_eq!(tui.run(5000), STILL);
        let mut tui = Tui::new(&[NeedsInput]);
        tui.app.pulse.has_shades = false;
        assert_eq!(tui.run(5000), STILL);
        assert_eq!(Tui::new(&[Running]).run(5000), STILL);
    }

    #[test]
    fn only_the_colors_of_the_label_change() {
        let tui = Tui::new(&[NeedsInput]);
        let draw = |milliseconds| {
            let now = tui.now + Duration::from_millis(milliseconds);
            tui.app.animations.set_time(now);
            cells(&tui.app, 120, 40)
        };
        let (still, bright) = (draw(0), draw(1250));
        let label = " NEEDS YOU 1 ".len();
        for (y, (row, others)) in still.iter().zip(&bright).enumerate() {
            for (x, (cell, other)) in row.iter().zip(others).enumerate() {
                assert_eq!(cell.symbol(), other.symbol());
                let is_label = y == 1 && x < label;
                assert_eq!(cell.bg != other.bg, is_label, "{x} {y}");
            }
        }
        assert_eq!(still[1][0].bg, theme::NEEDS_YOU_ROW);
    }
}
