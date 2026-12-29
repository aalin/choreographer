//! How far the bar of a worker's steps has grown. `view/progress.rs` draws it.
//!
//! Each drawing compares the bar with the one in the drawing before. So one that was not visible
//! there, or belonged to other work, starts with its value.

use crate::animation::{Animations, Movement};
use choreographer_core::assignment::AssignmentId;
use std::cell::Cell;
use std::time::Duration;

const DURATION: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, Copy)]
struct Bar {
    work: AssignmentId,
    size: usize,
    filled: usize,
    movement: Option<Movement>,
}

#[derive(Debug, Default)]
pub struct Bars {
    before: Cell<Option<Bar>>,
    now: Cell<Option<Bar>>,
}

impl Bars {
    /// Call this before each drawing.
    pub fn start_frame(&self) {
        self.before.set(self.now.take());
    }

    /// The next bar starts with its value.
    pub fn stop(&self) {
        self.now.set(None);
    }

    /// How many of the `size` columns of a bar are filled in this frame, on the way to `filled`.
    pub fn grow(
        &self,
        animations: &Animations,
        work: AssignmentId,
        size: usize,
        filled: usize,
    ) -> f32 {
        let to = filled as f32;
        let Some(now) = animations.now() else {
            return to;
        };
        let before = self.before.get();
        let before = before.filter(|bar| (bar.work, bar.size) == (work, size));
        let mut movement = before.and_then(|bar| bar.movement);
        if let Some(before) = before.filter(|bar| bar.filled != filled) {
            let from = movement.map_or(before.filled as f32, |movement| movement.at(now));
            movement = Some(Movement::new(from, to, now, DURATION));
        }
        let movement = movement.filter(|movement| !movement.is_over(now));
        self.now.set(Some(Bar {
            work,
            size,
            filled,
            movement,
        }));
        movement.map_or(to, |movement| {
            movement.request(animations);
            movement.at(now)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn a_bar_grows_from_where_it_was_but_only_if_it_was_visible() {
        let animations = Animations::new(true);
        let (bars, start) = (Bars::default(), Instant::now());
        let draw = |time, work, size, filled| {
            animations.set_time(start + Duration::from_millis(time));
            animations.start_frame();
            bars.start_frame();
            let shown = bars.grow(&animations, AssignmentId(work), size, filled);
            (shown, animations.idle(start).is_some())
        };
        assert_eq!(draw(0, 1, 12, 3), (3.0, false), "the first time");
        assert_eq!(draw(10, 1, 12, 6), (3.0, true));
        let (half, _) = draw(100, 1, 12, 6);
        assert!(3.0 < half && half < 6.0, "{half}");
        // Another step on the way.
        assert_eq!(draw(100, 1, 12, 9), (half, true));
        assert_eq!(draw(400, 1, 12, 9), (9.0, false));

        assert_eq!(draw(500, 2, 12, 3), (3.0, false), "another task");
        assert_eq!(draw(510, 2, 10, 5), (5.0, false), "other steps");
        // A drawing without the bar.
        bars.start_frame();
        assert_eq!(draw(520, 2, 10, 8), (8.0, false));

        let animations = Animations::new(false);
        animations.set_time(start);
        bars.start_frame();
        assert_eq!(bars.grow(&animations, AssignmentId(2), 10, 10), 10.0);
    }
}
