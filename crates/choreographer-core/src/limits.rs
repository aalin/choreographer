//! How much of a subscription's limits is used, as the provider last reported it.
//!
//! The user's other programs use the same limits, so this is never more than the last report.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What the provider calls the limits that every subscription has.
pub const FIVE_HOUR: &str = "five_hour";
pub const SEVEN_DAY: &str = "seven_day";

/// These two, with the short names that all clients show, in their order.
const SHOWN: [(&str, &str); 2] = [("5h", FIVE_HOUR), ("7d", SEVEN_DAY)];

/// Reports come during turns. From this age on, in seconds, a report says how old it is.
const OLD: i64 = 30 * 60;

/// Two reports about the same window can differ by a few seconds in when it resets.
const SAME_WINDOW: i64 = 60;

/// What a report says about a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Left {
    /// The window has ended since. The next report brings the new number.
    WasReset,
    Reached,
    Percent(u8),
    /// The provider has not said how much is used.
    InUse,
}

/// How serious it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Good,
    Low,
    /// Nearly or completely used.
    Critical,
    Unknown,
}

impl Left {
    pub fn words(self) -> String {
        match self {
            Self::WasReset => "was reset".into(),
            Self::Reached => "limit reached".into(),
            Self::Percent(left) => format!("{left}% left"),
            Self::InUse => "in use".into(),
        }
    }

    pub fn level(self) -> Level {
        match self {
            Self::Reached | Self::Percent(0..15) => Level::Critical,
            Self::Percent(15..40) => Level::Low,
            Self::WasReset | Self::Percent(_) => Level::Good,
            Self::InUse => Level::Unknown,
        }
    }
}

/// The newest report about each limit, by the name that the provider gives it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Limits(pub BTreeMap<String, Window>);

/// The time in which a limit counts. A new one starts when it resets.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Window {
    pub used_percent: Option<u8>,
    /// Seconds since the Unix epoch.
    pub resets_at: Option<i64>,
    /// Whether more can be used, in the words of the provider, such as `allowed`.
    pub status: Option<String>,
    /// When an agent reported this, in milliseconds since the Unix epoch.
    #[serde(default)]
    pub reported_at: i64,
}

impl Window {
    /// Whether it has ended at this time, in seconds. Its numbers then mean nothing any more.
    pub fn has_reset(&self, now: i64) -> bool {
        self.resets_at.is_some_and(|resets_at| resets_at <= now)
    }

    /// What is left at this time, in seconds.
    pub fn left(&self, now: i64) -> Left {
        match self.has_reset(now) {
            true => Left::WasReset,
            false => self.left_until_reset(),
        }
    }

    /// The same for a client that looks at the time itself. It counts until the window resets.
    pub fn left_until_reset(&self) -> Left {
        match self.used_percent {
            _ if self.status.as_deref() == Some("rejected") => Left::Reached,
            Some(used) => Left::Percent(100_u8.saturating_sub(used)),
            None => Left::InUse,
        }
    }

    fn is_known(&self) -> bool {
        self.used_percent.is_some() || self.resets_at.is_some()
    }

    fn is_same_as(&self, other: &Self) -> bool {
        let times = self.resets_at.zip(other.resets_at);
        times.is_none_or(|(one, other)| (one - other).abs() <= SAME_WINDOW)
    }

    /// Whether a report that arrived later describes an earlier time. Runs overlap, so the last
    /// report to arrive is not always the newest one.
    fn is_newer_than(&self, later: &Self) -> bool {
        if self.is_same_as(later) {
            // Within a window the use only grows.
            later.used_percent.is_some() && self.used_percent > later.used_percent
        } else {
            self.resets_at > later.resets_at
        }
    }
}

impl Limits {
    /// Whether there is something to show. Without a subscription there are no limits.
    pub fn are_known(&self) -> bool {
        self.known().next().is_some()
    }

    /// The windows to show, with their short names.
    pub fn known(&self) -> impl Iterator<Item = (&'static str, &Window)> {
        let windows = SHOWN
            .iter()
            .filter_map(|(name, key)| Some((*name, self.0.get(*key)?)));
        windows.filter(|(_, window)| window.is_known())
    }

    /// How old the oldest report about them is at this time, in seconds, if that is worth a word.
    pub fn old_age(&self, now: i64) -> Option<String> {
        let oldest = self.known().map(|(_, window)| window.reported_at).min()?;
        let age = now - oldest / 1000;
        match age {
            ..OLD => None,
            OLD..7200 => Some(format!("{} min ago", age / 60)),
            7200..172_800 => Some(format!("{} h ago", age / 3600)),
            _ => Some(format!("{} days ago", age / 86_400)),
        }
    }

    /// Takes over what is new in a report that arrived at `now`, in milliseconds. Returns whether
    /// anything was.
    pub fn update(&mut self, report: &Self, now: i64) -> bool {
        let mut has_changed = false;
        for (name, window) in &report.0 {
            let mut window = Window {
                reported_at: now,
                ..window.clone()
            };
            // Without a time, a report after the reset can only be about the next window.
            let is_over =
                |known: &Window| known.has_reset(now / 1000) && window.resets_at.is_none();
            if let Some(known) = self.0.get(name).filter(|known| !is_over(known)) {
                if known.is_newer_than(&window) {
                    continue;
                }
                if known.is_same_as(&window) {
                    window.used_percent = window.used_percent.or(known.used_percent);
                    window.resets_at = window.resets_at.or(known.resets_at);
                }
            }
            self.0.insert(name.clone(), window);
            has_changed = true;
        }
        has_changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_000_000;

    fn report(used: Option<u8>, resets_at: Option<i64>) -> Limits {
        let window = Window {
            used_percent: used,
            resets_at,
            status: Some("allowed".into()),
            reported_at: 0,
        };
        Limits([(FIVE_HOUR.to_owned(), window)].into())
    }

    /// What is known after these reports, which arrive one second after the other.
    fn after(reports: &[(Option<u8>, Option<i64>)]) -> (Option<u8>, Option<i64>, i64) {
        let mut limits = Limits::default();
        for (second, (used, resets_at)) in (0..).zip(reports) {
            limits.update(&report(*used, *resets_at), (NOW + second) * 1000);
        }
        let window = &limits.0[FIVE_HOUR];
        let second = window.reported_at / 1000 - NOW;
        (window.used_percent, window.resets_at, second)
    }

    #[test]
    fn an_older_report_never_replaces_a_newer_one() {
        let (now, next) = (Some(NOW + 100), Some(NOW + 18_100));
        // The same window, reported again, and by a run that is behind.
        assert_eq!(
            after(&[(Some(39), now), (Some(41), now)]),
            (Some(41), now, 1)
        );
        assert_eq!(
            after(&[(Some(41), now), (Some(39), now)]),
            (Some(41), now, 0)
        );
        assert_eq!(
            after(&[(Some(41), now), (Some(41), now)]),
            (Some(41), now, 1)
        );
        // A new window starts with little use, and the old one does not come back.
        assert_eq!(
            after(&[(Some(90), now), (Some(2), next)]),
            (Some(2), next, 1)
        );
        assert_eq!(
            after(&[(Some(2), next), (Some(90), now)]),
            (Some(2), next, 0)
        );
        let ended = Some(NOW - 10);
        assert_eq!(
            after(&[(Some(2), now), (Some(9), ended)]),
            (Some(2), now, 0)
        );
        assert_eq!(
            after(&[(Some(2), ended), (Some(9), Some(NOW - 900))]).0,
            Some(2)
        );
        assert_eq!(
            after(&[(Some(90), ended), (Some(3), None)]),
            (Some(3), None, 1)
        );
    }

    #[test]
    fn a_window_says_what_is_left_and_how_serious_that_is() {
        let level = |used| {
            let limits = report(Some(used), Some(NOW + 100));
            limits.0[FIVE_HOUR].left(NOW).level()
        };
        assert_eq!([60, 61].map(level), [Level::Good, Level::Low]);
        assert_eq!([85, 86].map(level), [Level::Low, Level::Critical]);

        let mut window = report(Some(90), Some(NOW + 100)).0[FIVE_HOUR].clone();
        assert_eq!(window.left(NOW + 99), Left::Percent(10));
        assert_eq!(window.left(NOW + 100), Left::WasReset);
        assert_eq!(window.left(NOW + 100).level(), Level::Good);
        window.status = Some("rejected".into());
        assert_eq!(window.left(NOW), Left::Reached);
        assert_eq!(window.left(NOW).level(), Level::Critical);
        // Also a limit that was reached is over then.
        assert_eq!(window.left(NOW + 100), Left::WasReset);
    }

    #[test]
    fn a_report_can_leave_things_out() {
        let now = Some(NOW + 100);
        assert_eq!(after(&[(Some(39), now), (None, now)]), (Some(39), now, 1));
        assert_eq!(
            after(&[(Some(39), now), (Some(40), None)]),
            (Some(40), now, 1)
        );
        assert_eq!(after(&[(None, None), (Some(40), now)]), (Some(40), now, 1));
        assert!(!report(None, None).are_known());
        assert!(report(Some(0), None).are_known());
        assert!(!Limits::default().are_known());
    }
}
