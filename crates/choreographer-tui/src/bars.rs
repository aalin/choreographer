//! How far the bars have grown: the steps of a worker, and the milestones of the list of tasks.
//! `view/progress.rs` and `view/plan.rs` draw them.
//!
//! Each drawing compares a bar with the same bar in the drawing before. So one that was not visible
//! there, or belonged to other work, starts with its value.

use crate::animation::{Animations, Movement};
use choreographer_core::assignment::AssignmentId;
use choreographer_core::graph::MilestoneId;
use std::cell::RefCell;
use std::time::Duration;

const DURATION: Duration = Duration::from_millis(300);

/// What a bar shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarKey {
    /// The steps of a worker.
    Steps(AssignmentId),
    /// The finished tasks of a milestone.
    Milestone(MilestoneId),
}

#[derive(Debug, Clone, Copy)]
struct Bar {
    key: BarKey,
    size: usize,
    filled: usize,
    movement: Option<Movement>,
}

#[derive(Debug, Default)]
pub struct Bars {
    before: RefCell<Vec<Bar>>,
    now: RefCell<Vec<Bar>>,
}

impl Bars {
    /// Call this before each drawing.
    pub fn start_frame(&self) {
        self.before.replace(self.now.take());
    }

    /// The next bars start with their values.
    pub fn stop(&self) {
        self.now.borrow_mut().clear();
    }

    /// How many of the `size` parts of a bar are filled in this frame, on the way to `filled`.
    pub fn grow(&self, animations: &Animations, key: BarKey, size: usize, filled: usize) -> f32 {
        let to = filled as f32;
        let Some(now) = animations.now() else {
            return to;
        };
        let before = self
            .before
            .borrow()
            .iter()
            .copied()
            .find(|bar| (bar.key, bar.size) == (key, size));
        let mut movement = before.and_then(|bar| bar.movement);
        if let Some(before) = before.filter(|bar| bar.filled != filled) {
            let from = movement.map_or(before.filled as f32, |movement| movement.at(now));
            movement = Some(Movement::new(from, to, now, DURATION));
        }
        let movement = movement.filter(|movement| !movement.is_over(now));
        self.now.borrow_mut().push(Bar {
            key,
            size,
            filled,
            movement,
        });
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
            let key = BarKey::Steps(AssignmentId(work));
            let shown = bars.grow(&animations, key, size, filled);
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
        let key = BarKey::Steps(AssignmentId(2));
        assert_eq!(bars.grow(&animations, key, 10, 10), 10.0);
    }

    #[test]
    fn two_bars_in_one_drawing_grow_independently() {
        let animations = Animations::new(true);
        let (bars, start) = (Bars::default(), Instant::now());
        let steps = BarKey::Steps(AssignmentId(1));
        let milestone = BarKey::Milestone(MilestoneId(1));
        let draw =
            |time, [(a, a_size, a_filled), (b, b_size, b_filled)]: [(BarKey, usize, usize); 2]| {
                animations.set_time(start + Duration::from_millis(time));
                animations.start_frame();
                bars.start_frame();
                let a = bars.grow(&animations, a, a_size, a_filled);
                let b = bars.grow(&animations, b, b_size, b_filled);
                (a, b)
            };
        assert_eq!(draw(0, [(steps, 12, 3), (milestone, 80, 8)]), (3.0, 8.0));
        let (a, b) = draw(10, [(steps, 12, 6), (milestone, 80, 16)]);
        assert_eq!((a, b), (3.0, 8.0));
        let (a, b) = draw(100, [(steps, 12, 6), (milestone, 80, 16)]);
        assert!(3.0 < a && a < 6.0, "{a}");
        assert!(8.0 < b && b < 16.0, "{b}");
        assert_eq!(
            draw(400, [(steps, 12, 6), (milestone, 80, 16)]),
            (6.0, 16.0)
        );
    }
}
