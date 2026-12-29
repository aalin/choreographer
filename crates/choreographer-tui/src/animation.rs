//! The base for everything that moves on the screen.
//!
//! Drawing looks at the time of the frame, draws what moves as it is at this moment, and asks for
//! the next frame. Without such a request nothing moves, and the loop in `lib.rs` waits as long as
//! ever. So an effect that repeats slowly only has to ask for its next frame each time it is
//! drawn, and it ends when it is not drawn any more.

use std::cell::Cell;
use std::time::{Duration, Instant};

/// The time between two frames of something that moves smoothly, about 60 in a second.
const FRAME: Duration = Duration::from_millis(16);

/// The time of the current frame, and when the next one is needed.
#[derive(Debug, Default)]
pub struct Animations {
    is_on: bool,
    now: Cell<Option<Instant>>,
    next: Cell<Option<Instant>>,
}

impl Animations {
    #[cfg(test)]
    pub fn new(is_on: bool) -> Self {
        Self {
            is_on,
            ..Self::default()
        }
    }

    /// Turns all movements on or off. What moves now ends at its target with the next drawing.
    pub fn turn(&mut self, is_on: bool) {
        self.is_on = is_on;
        self.next.set(None);
    }

    /// Everything that is drawn or clicked from now on happens at this time.
    pub fn set_time(&self, now: Instant) {
        self.now.set(Some(now));
    }

    /// The time, or nothing if nothing may move.
    pub fn now(&self) -> Option<Instant> {
        self.now.get().filter(|_| self.is_on)
    }

    /// Call this before each drawing. What still moves asks again.
    pub fn start_frame(&self) {
        self.next.set(None);
    }

    /// Asks for another frame after this time. The earliest request counts.
    pub fn request(&self, after: Duration) {
        if let Some(now) = self.now() {
            let next = now + after;
            self.next
                .set(Some(self.next.get().map_or(next, |one| one.min(next))));
        }
    }

    /// How long nothing has to be drawn, if nothing happens. This is zero if drawing takes longer
    /// than a frame. Then frames are left out, because everything depends on the time.
    pub fn idle(&self, now: Instant) -> Option<Duration> {
        self.next
            .get()
            .map(|next| next.saturating_duration_since(now))
    }
}

/// A value that moves from one number to another. It starts fast and ends softly.
#[derive(Debug, Clone, Copy)]
pub struct Movement {
    from: f32,
    to: f32,
    start: Instant,
    duration: Duration,
}

impl Movement {
    pub fn new(from: f32, to: f32, start: Instant, duration: Duration) -> Self {
        Self {
            from,
            to,
            start,
            duration,
        }
    }

    /// Moves to another number from where it is now.
    pub fn turn(&mut self, to: f32, now: Instant) {
        *self = Self::new(self.at(now), to, now, self.duration);
    }

    pub fn end(&self) -> Instant {
        self.start + self.duration
    }

    pub fn is_over(&self, now: Instant) -> bool {
        now >= self.end()
    }

    pub fn at(&self, now: Instant) -> f32 {
        if self.is_over(now) {
            return self.to;
        }
        let passed = now.saturating_duration_since(self.start);
        let left = 1.0 - passed.as_secs_f32() / self.duration.as_secs_f32();
        self.to + (self.from - self.to) * left.powi(3)
    }

    /// Asks for the next frame, or for the one at the end.
    pub fn request(&self, animations: &Animations) {
        if let Some(now) = animations.now() {
            animations.request(FRAME.min(self.end().saturating_duration_since(now)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn a_movement_starts_fast_and_ends_softly_and_on_time() {
        let start = Instant::now();
        let movement = Movement::new(0.0, 80.0, start, ms(200));
        let at = |time| movement.at(start + ms(time));
        assert_eq!([0, 100, 200, 5000].map(at), [0.0, 70.0, 80.0, 80.0]);
        let steps: Vec<_> = (0..200).map(|time| at(time + 1) - at(time)).collect();
        assert!(steps.windows(2).all(|pair| pair[1] <= pair[0] + 0.001));
        assert!(!movement.is_over(start + ms(199)));
        assert!(movement.is_over(start + ms(200)));
    }

    #[test]
    fn a_movement_turns_around_where_it_is() {
        let start = Instant::now();
        let mut movement = Movement::new(0.0, 1.0, start, ms(200));
        for time in [30, 60, 130] {
            let now = start + ms(time);
            let before = movement.at(now);
            movement.turn(1.0 - movement.to, now);
            assert!((movement.at(now) - before).abs() < 0.001);
            assert_eq!(movement.end(), now + ms(200));
        }
    }

    #[test]
    fn frames_are_only_requested_by_what_moves() {
        let start = Instant::now();
        let animations = Animations::new(true);
        let movement = Movement::new(0.0, 1.0, start, ms(200));
        let frame = |time| {
            animations.set_time(start + ms(time));
            animations.start_frame();
        };
        frame(0);
        assert_eq!(animations.idle(start), None);
        // A slow effect and a movement.
        animations.request(ms(500));
        assert_eq!(animations.idle(start + ms(100)), Some(ms(400)));
        movement.request(&animations);
        animations.request(ms(500));
        assert_eq!(animations.idle(start), Some(FRAME));
        assert_eq!(animations.idle(start + ms(50)), Some(ms(0)), "slow drawing");
        frame(195);
        movement.request(&animations);
        assert_eq!(animations.idle(start + ms(195)), Some(ms(5)), "the end");
        frame(200);
        assert_eq!(animations.idle(start + ms(200)), None);
    }

    #[test]
    fn nothing_moves_if_it_is_turned_off() {
        let animations = Animations::new(false);
        animations.set_time(Instant::now());
        animations.request(ms(1));
        assert_eq!(animations.now(), None);
        assert_eq!(animations.idle(Instant::now()), None);
    }
}
