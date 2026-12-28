//! How much of a subscription's limits is used, as the provider last reported it.
//!
//! The user's other programs use the same limits, so this is never more than the last report.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What the provider calls the limits that every subscription has.
pub const FIVE_HOUR: &str = "five_hour";
pub const SEVEN_DAY: &str = "seven_day";

/// Two reports about the same window can differ by a few seconds in when it resets.
const SAME_WINDOW: i64 = 60;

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
        [FIVE_HOUR, SEVEN_DAY].iter().any(|name| {
            let window = self.0.get(*name);
            window.is_some_and(|w| w.used_percent.is_some() || w.resets_at.is_some())
        })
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
