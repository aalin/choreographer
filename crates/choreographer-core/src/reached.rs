//! What waits because a provider reported that a usage limit is reached, or because its program
//! cannot be used, and until when.
//!
//! `limits.rs` has the numbers that clients show. This decides what may not start.

use crate::assignment::AssignmentId;
use crate::graph::TaskId;
use crate::idea::IdeaId;
use crate::model::Provider;
use crate::project::Project;
use jiff::{Timestamp, tz::TimeZone};
use serde::{Deserialize, Serialize};

/// When to try again if the provider did not say when the limit resets, in seconds.
pub const RETRY: i64 = 15 * 60;
/// Also a limit that resets at once is not tried again before this, so that nothing starts in a
/// quick loop.
pub const LEAST: i64 = 60;
/// The longest window has seven days. A time after that is a mistake.
const MOST: i64 = 8 * 86_400;
const DAY: i64 = 86_400;

/// Whom a limit stops.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stops {
    Everything,
    /// Only agents with this model in their settings. Nothing means that they have none there, and
    /// use the default of the provider.
    Model(Option<String>),
}

impl Stops {
    fn applies_to(&self, model: Option<&str>) -> bool {
        match self {
            Self::Everything => true,
            Self::Model(stopped) => stopped.as_deref() == model,
        }
    }
}

/// Until when nothing starts. Times are in seconds since the Unix epoch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wait {
    pub stops: Stops,
    pub until: i64,
    /// The limit resets then. Otherwise nobody knows when it does, and it is only tried again.
    pub is_reset: bool,
    /// The program cannot be used, and the user reads this instead of a limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

/// The reached limits of one provider.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Waits(pub Vec<Wait>);

impl Waits {
    /// Takes over a report of a reached limit. Returns whether it changes anything.
    pub fn add(&mut self, stops: Stops, resets_at: Option<i64>, now: i64) -> bool {
        let known = resets_at.filter(|at| *at > now && *at <= now + MOST);
        let new = Wait {
            stops,
            until: known.map_or(now + RETRY, |at| at.max(now + LEAST)),
            is_reset: known.is_some(),
            problem: None,
        };
        self.0.retain(|wait| wait.until > now);
        let mut limits = self.0.iter_mut().filter(|wait| wait.problem.is_none());
        let Some(old) = limits.find(|wait| wait.stops == new.stops) else {
            self.0.push(new);
            return true;
        };
        // Several runs report the same limit. A report that knows less changes nothing.
        let is_better = new.is_reset && (!old.is_reset || new.until > old.until);
        if is_better {
            *old = new;
        }
        is_better
    }

    /// Takes over that the program cannot be used. Nobody knows when the user solves it, so it is
    /// only tried again. Returns whether it changes anything.
    pub fn add_problem(&mut self, problem: String, now: i64) -> bool {
        self.0.retain(|wait| wait.until > now);
        if (self.0.iter()).any(|wait| wait.problem.as_ref() == Some(&problem)) {
            return false;
        }
        self.0.retain(|wait| wait.problem.is_none());
        self.0.push(Wait {
            stops: Stops::Everything,
            until: now + RETRY,
            is_reset: false,
            problem: Some(problem),
        });
        true
    }

    /// What an agent with this model has to wait for.
    pub fn of(&self, model: Option<&str>, now: i64) -> Option<&Wait> {
        let waits = self.0.iter();
        let waits = waits.filter(|wait| wait.until > now && wait.stops.applies_to(model));
        waits.max_by_key(|wait| wait.until)
    }
}

impl Wait {
    /// The sentence that all clients show, without the full stop.
    pub fn text(&self, provider: Provider, now: i64, zone: &TimeZone) -> String {
        if let Some(problem) = &self.problem {
            return problem.clone();
        }
        let what = match &self.stops {
            Stops::Everything => format!("{} limit reached", provider.name()),
            Stops::Model(Some(model)) => format!("{} limit for {model} reached", provider.name()),
            Stops::Model(None) => {
                format!("{} limit for the default model reached", provider.name())
            }
        };
        let does = if self.is_reset {
            "continues"
        } else {
            "tries again"
        };
        let Ok(until) = Timestamp::from_second(self.until) else {
            return what;
        };
        let format = match self.until - now {
            ..DAY => "%H:%M",
            _ => "%a %-d %b, %H:%M",
        };
        let until = until.to_zoned(zone.clone()).strftime(format).to_string();
        format!("{what}, {does} at {until}")
    }
}

/// What does not start in a project because of one limit, as clients see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Held {
    /// Such as "Claude limit reached, continues at 00:20", in local time, or "Claude is not logged
    /// in, run `claude auth login`".
    pub text: String,
    /// Work that is queued or waits for an agent's review.
    pub work: Vec<AssignmentId>,
    /// Tasks that could start. A group is there with its first task.
    pub tasks: Vec<TaskId>,
    /// The planner has something to do.
    pub planner: bool,
    /// Ideas whose agent has something to answer.
    pub ideas: Vec<IdeaId>,
}

impl Held {
    pub fn new(text: String) -> Self {
        Self {
            text,
            work: Vec::new(),
            tasks: Vec::new(),
            planner: false,
            ideas: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.work.is_empty() && self.tasks.is_empty() && !self.planner && self.ideas.is_empty()
    }
}

impl Project {
    fn held(&self, holds: impl Fn(&Held) -> bool) -> Option<&str> {
        let held = self.held_by_limits.iter().find(|held| holds(held))?;
        Some(&held.text)
    }

    /// Which limit this work waits for, in the words for the user. The same for the others.
    pub fn limit_of_work(&self, id: AssignmentId) -> Option<&str> {
        self.held(|held| held.work.contains(&id))
    }

    pub fn limit_of_task(&self, id: TaskId) -> Option<&str> {
        self.held(|held| held.tasks.contains(&id))
    }

    pub fn limit_of_planner(&self) -> Option<&str> {
        self.held(|held| held.planner)
    }

    pub fn limit_of_idea(&self, id: IdeaId) -> Option<&str> {
        self.held(|held| held.ideas.contains(&id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-31 22:00 in UTC.
    const NOW: i64 = 1_798_754_400;

    fn after(reports: &[Option<i64>]) -> (i64, bool) {
        let mut waits = Waits::default();
        for resets_at in reports {
            waits.add(Stops::Everything, *resets_at, NOW);
        }
        let [wait] = &waits.0[..] else {
            panic!("one wait for one limit: {waits:?}");
        };
        (wait.until - NOW, wait.is_reset)
    }

    #[test]
    fn a_missing_or_wrong_time_gives_a_sensible_one() {
        assert_eq!(after(&[Some(NOW + 8_400)]), (8_400, true));
        assert_eq!(after(&[Some(NOW + 1)]), (LEAST, true));
        // Also milliseconds instead of seconds.
        for wrong in [None, Some(NOW), Some(0), Some(NOW * 1000), Some(i64::MAX)] {
            assert_eq!(after(&[wrong]), (RETRY, false), "{wrong:?}");
        }
        // What is known does not get lost, and the longer of two windows counts.
        assert_eq!(after(&[None, Some(NOW + 8_400)]), (8_400, true));
        assert_eq!(after(&[Some(NOW + 8_400), None]), (8_400, true));
        let both = [Some(NOW + 90_000), Some(NOW + 8_400)];
        assert_eq!(after(&both), (90_000, true));
    }

    #[test]
    fn a_limit_of_one_model_stops_no_other() {
        let mut waits = Waits::default();
        waits.add(Stops::Model(Some("opus".into())), None, NOW);
        assert!(waits.of(Some("opus"), NOW).is_some());
        assert_eq!(waits.of(Some("opus"), NOW + RETRY), None);
        assert_eq!(waits.of(Some("sonnet"), NOW), None);
        assert_eq!(waits.of(None, NOW), None);
        waits.add(Stops::Everything, None, NOW);
        assert!(waits.of(None, NOW).is_some());
    }

    #[test]
    fn a_problem_and_a_limit_do_not_replace_each_other() {
        // Kept before there were problems.
        let stored = r#"[{"stops":"everything","until":1798760000,"is_reset":true}]"#;
        let mut waits: Waits = serde_json::from_str(stored).unwrap();
        assert!(waits.add_problem("Logged out".into(), NOW));
        assert!(!waits.add_problem("Logged out".into(), NOW + 1));
        assert!(!waits.add(Stops::Everything, None, NOW));
        assert_eq!(waits.0.len(), 2);
        // The user reads about the newest problem only.
        assert!(waits.add_problem("Too old".into(), NOW));
        let problems: Vec<_> = waits
            .0
            .iter()
            .filter_map(|w| w.problem.as_deref())
            .collect();
        assert_eq!(problems, ["Too old"]);
        assert_eq!(waits.of(None, NOW + RETRY).unwrap().problem, None);
    }

    #[test]
    fn the_sentence_has_the_local_time_and_later_the_day() {
        let text = |stops, seconds, is_reset| {
            let wait = Wait {
                stops,
                until: NOW + seconds,
                is_reset,
                problem: None,
            };
            wait.text(Provider::Claude, NOW, &TimeZone::fixed(jiff::tz::offset(1)))
        };
        let expected = "Claude limit reached, continues at 01:20";
        assert_eq!(text(Stops::Everything, 8_400, true), expected);
        let expected = "Claude limit reached, tries again at 23:15";
        assert_eq!(text(Stops::Everything, RETRY, false), expected);
        let opus = Stops::Model(Some("opus".into()));
        let expected = "Claude limit for opus reached, continues at Sun 3 Jan, 23:00";
        assert_eq!(text(opus, 3 * DAY, true), expected);
    }
}
