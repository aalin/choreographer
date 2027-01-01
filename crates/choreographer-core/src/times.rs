//! When work started, since when it is in its state, when it ended, how long agents worked on it, and
//! the words for a duration. All clients use this, so they say the same. Times are in milliseconds
//! since the Unix epoch. Nothing means that a time is not known, such as for old work.

use crate::assignment::{Assignment, AssignmentState, Outcome};
use crate::graph::{Progress, TaskId};
use crate::known::Known;
use crate::usage::{Cost, RunKind, RunUsage};

const SECOND: i64 = 1_000;
const MINUTE: i64 = 60 * SECOND;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// When the first run of this work started. Nothing also if there was none yet.
pub fn started(work: &Assignment) -> Option<i64> {
    work.runs.first()?.started_at
}

/// Since when the work is in the state that `state::of_work` shows. Waiting work that has not
/// started counts from when it began to wait, also if the reason for that has changed since.
pub fn since(work: &Assignment) -> Option<i64> {
    if let Some(pause) = &work.pause {
        return pause.since;
    }
    match (work.state, &work.question) {
        (AssignmentState::NeedsInput, Some(question)) => {
            question.with_architect_since().or(question.since)
        }
        (AssignmentState::Reviewing, _) => since_run(work, RunKind::Review),
        (AssignmentState::Approved, _) => since_run(work, RunKind::Merge),
        // A check of work that waits for the user does not change what is shown.
        _ => work.state_since,
    }
}

/// Finished work keeps its state while a run reviews or merges it, and waits again if that run was
/// interrupted.
fn since_run(work: &Assignment, kind: RunKind) -> Option<i64> {
    match work.runs.last().filter(|run| run.kind == kind) {
        Some(run) if run.cost == Cost::Running => run.started_at,
        Some(run) => Some(work.state_since?.max(run.ended_at?)),
        None => work.state_since,
    }
}

/// When the work was merged, finished without changes, or cancelled. Nothing also if it goes on.
pub fn ended(work: &Assignment) -> Option<i64> {
    work.state_since.filter(|_| work.state.is_finished())
}

/// How many milliseconds agents worked on it until `now`, in all runs together.
pub fn of_agents(work: &Assignment, now: i64) -> Option<i64> {
    let runs = work.runs.iter().filter(|run| has_agent(run));
    runs.map(|run| {
        let end = match run.cost {
            Cost::Running => now,
            _ => run.ended_at?,
        };
        Some((end - run.started_at?).max(0))
    })
    .sum()
}

/// From when the time of [`of_agents`] counts up, as if they had worked without a break. Nothing if
/// no agent works now.
pub fn agents_since(work: &Assignment) -> Option<i64> {
    let is_working = |run: &&RunUsage| run.cost == Cost::Running && has_agent(run);
    let started = work.runs.last().filter(is_working)?.started_at?;
    Some(started - of_agents(work, started)?)
}

fn has_agent(run: &RunUsage) -> bool {
    match run.cost {
        Cost::NoAgent => false,
        // That is only recorded at the end.
        Cost::Running => matches!(run.kind, RunKind::Work | RunKind::Review),
        Cost::Unknown | Cost::Reported { .. } => true,
    }
}

/// The time that lists show after the words of a state, in a quiet color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Time {
    /// It counts up from here.
    Since(i64),
    /// How long finished work took from start to end. It stays the same.
    Took(i64),
}

impl Time {
    /// The time of work, or nothing if it is not known or the work has not started.
    pub fn of_work(work: &Assignment) -> Option<Self> {
        if work.state.is_finished() {
            return Some(Self::Took(ended(work)? - started(work)?));
        }
        let has_started = work.state != AssignmentState::Queued || !work.runs.is_empty();
        since(work).filter(|_| has_started).map(Self::Since)
    }

    /// Such as `12m`, or `took 3h 5m` for what is finished.
    pub fn words(self, now: i64) -> String {
        match self {
            Self::Since(since) => words(now - since),
            Self::Took(duration) => format!("took {}", words(duration)),
        }
    }
}

/// The work whose times belong to a task. An earlier attempt does not count if the task is open
/// again.
pub fn work_on(known: Known<'_>, task: TaskId) -> Option<&Assignment> {
    let mut states = known.plan.states.iter();
    let state = states.find(|state| state.task == task)?;
    let work = known.work_on(task)?;
    (state.progress != Progress::Open).then_some(work)
}

/// How the work ended, for the time at which it did. Nothing if it goes on.
pub fn ending(work: &Assignment) -> Option<&'static str> {
    match work.state {
        AssignmentState::Cancelled => Some("cancelled"),
        AssignmentState::Done if work.outcome == Some(Outcome::Changed) => Some("merged"),
        AssignmentState::Done => Some("finished"),
        _ => None,
    }
}

/// The time from the start to the end, or to `now`, as words.
pub fn in_total(work: &Assignment, now: i64) -> Option<String> {
    let end = match work.state.is_finished() {
        true => ended(work)?,
        false => now,
    };
    Some(format!("{} in total", words(end - started(work)?)))
}

/// The same with the time of agents, such as `3h 5m in total, agents worked 24m`.
pub fn sums(work: &Assignment, now: i64) -> Option<String> {
    let total = in_total(work, now)?;
    let agents = of_agents(work, now).filter(|time| *time > 0);
    Some(match agents {
        Some(time) => format!("{total}, agents worked {}", words(time)),
        None => total,
    })
}

/// After how many milliseconds the [`words`] for a duration that grows are different.
pub fn until_next(duration: i64) -> i64 {
    let unit = match duration {
        ..MINUTE => SECOND,
        MINUTE..DAY => MINUTE,
        DAY.. => HOUR,
    };
    unit - duration.max(0) % unit
}

/// A duration in milliseconds as words, such as `40s`, `12m`, `3h 5m` or `2d 4h`. The clocks of two
/// machines differ, so it can be negative, which is `0s`.
pub fn words(duration: i64) -> String {
    let two = |large: i64, large_name, small: i64, small_name| match duration % large / small {
        0 => format!("{}{large_name}", duration / large),
        rest => format!("{}{large_name} {rest}{small_name}", duration / large),
    };
    match duration {
        ..MINUTE => format!("{}s", duration.max(0) / SECOND),
        MINUTE..HOUR => format!("{}m", duration / MINUTE),
        HOUR..DAY => two(HOUR, "h", MINUTE, "m"),
        DAY.. => two(DAY, "d", HOUR, "h"),
    }
}

/// The work without these times, for the tools of agents. They would only make the answers longer.
pub fn without(mut work: Assignment) -> Assignment {
    work.state_since = None;
    if let Some(pause) = &mut work.pause {
        pause.since = None;
    }
    if let Some(question) = &mut work.question {
        question.since = None;
    }
    for run in &mut work.runs {
        run.started_at = None;
        run.ended_at = None;
    }
    work
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assignment::{Pause, Question, Respondent};
    use crate::graph::{Author, HandedOverState};
    use crate::known::tests::assignment;
    use crate::question::{Part, QuestionId};

    fn run(kind: RunKind, cost: Cost, started_at: i64, ended_at: Option<i64>) -> RunUsage {
        RunUsage {
            kind,
            cost,
            model: None,
            started_at: Some(started_at),
            ended_at,
        }
    }

    /// Work that changed its state at 100, after a run from 10 to 90.
    fn work(state: AssignmentState, more: &[RunUsage]) -> Assignment {
        let mut work = assignment(1, state);
        work.state_since = Some(100);
        work.runs = vec![run(RunKind::Work, Cost::Unknown, 10, Some(90))];
        work.runs.extend_from_slice(more);
        work
    }

    #[test]
    fn work_is_in_its_state_since_what_the_user_sees_began() {
        use AssignmentState::{
            Approved, Cancelled, Done, Failed, InReview, NeedsInput, Queued, Reviewing, Running,
        };
        let now = |kind| [run(kind, Cost::Running, 150, None)];
        let over = |kind| [run(kind, Cost::NoAgent, 150, Some(170))];
        let asking = |waits_for, since| {
            let mut work = work(NeedsInput, &[]);
            work.question = Some(Question {
                waits_for,
                since,
                ..Question::new(QuestionId(1), vec![Part::new("Which?", &[])])
            });
            work
        };
        let paused = |state, since| {
            let mut work = work(state, &[]);
            work.pause = Some(Box::new(Pause {
                by: Author::User,
                reason: None,
                since,
            }));
            work
        };
        let mut old = work(Approved, &over(RunKind::Merge));
        old.state_since = None;
        for (name, work, expected) in [
            ("queued", work(Queued, &[]), Some(100)),
            ("working", work(Running, &now(RunKind::Work)), Some(100)),
            ("approach", work(NeedsInput, &[]), Some(100)),
            ("planner", asking(Respondent::Planner, Some(100)), Some(100)),
            ("passed on", asking(Respondent::User, Some(130)), Some(130)),
            ("when is not known", asking(Respondent::User, None), None),
            ("waits for reviewer", work(Reviewing, &[]), Some(100)),
            ("review", work(Reviewing, &now(RunKind::Review)), Some(150)),
            (
                "waits again",
                work(Reviewing, &over(RunKind::Review)),
                Some(170),
            ),
            ("for the user", work(InReview, &[]), Some(100)),
            ("checked", work(InReview, &now(RunKind::Check)), Some(100)),
            ("waits for merge", work(Approved, &[]), Some(100)),
            ("merge", work(Approved, &now(RunKind::Merge)), Some(150)),
            ("old", old, None),
            ("paused", paused(Queued, Some(140)), Some(140)),
            ("pausing", paused(Running, Some(140)), Some(140)),
            ("paused before the update", paused(Queued, None), None),
            ("done", work(Done, &over(RunKind::Merge)), Some(100)),
            ("failed", work(Failed, &[]), Some(100)),
            ("cancelled", work(Cancelled, &[]), Some(100)),
        ] {
            assert_eq!(since(&work), expected, "{name}");
            assert_eq!(started(&work), Some(10), "{name}");
            let end = Some(100).filter(|_| matches!(work.state, Done | Cancelled));
            assert_eq!(ended(&work), end, "{name}");

            let bare = serde_json::to_string(&without(work)).unwrap();
            assert!(!bare.contains("since") && !bare.contains("_at"), "{bare}");
        }
    }

    #[test]
    fn a_question_is_with_the_architect_since_the_user_left_it_there() {
        let mut work = work(AssignmentState::NeedsInput, &[]);
        let mut question = Question::new(QuestionId(1), vec![Part::new("Which?", &[])]);
        question.since = Some(130);
        question.handed_over = Some(HandedOverState::Deciding { since: 160 });
        work.question = Some(question);
        assert_eq!(since(&work), Some(160));
        let why = "It is over".into();
        work.question.as_mut().unwrap().handed_over = Some(HandedOverState::Failed { why });
        assert_eq!(since(&work), Some(130));
    }

    #[test]
    fn only_runs_with_an_agent_count_and_one_that_goes_on_counts_until_now() {
        let runs = [
            run(RunKind::Check, Cost::NoAgent, 100, Some(900)),
            run(RunKind::Review, Cost::Running, 1_000, None),
        ];
        let mut work = work(AssignmentState::Reviewing, &runs);
        assert_eq!(of_agents(&work, 1_020), Some(100));
        assert_eq!(of_agents(&work, 0), Some(80), "clocks differ");
        assert_eq!(agents_since(&work), Some(1_020 - 100));
        work.runs[1] = run(RunKind::Merge, Cost::Running, 1_000, None);
        work.runs.pop();
        assert_eq!(of_agents(&work, 1_020), Some(80));
        assert_eq!(agents_since(&work), None);
        work.runs[0].started_at = None;
        assert_eq!(of_agents(&work, 1_020), None);
    }

    #[test]
    fn a_duration_has_at_most_two_units() {
        for (duration, expected) in [
            (-5 * MINUTE, "0s"),
            (999, "0s"),
            (40 * SECOND, "40s"),
            (MINUTE - 1, "59s"),
            (12 * MINUTE + 59 * SECOND, "12m"),
            (HOUR, "1h"),
            (3 * HOUR + 5 * MINUTE, "3h 5m"),
            (DAY - 1, "23h 59m"),
            (DAY + 59 * MINUTE, "1d"),
            (2 * DAY + 4 * HOUR, "2d 4h"),
        ] {
            assert_eq!(words(duration), expected);
            let next = duration.max(0) + until_next(duration);
            assert_eq!(words(next - 1), expected);
            assert_ne!(words(next), expected);
        }
    }
}
