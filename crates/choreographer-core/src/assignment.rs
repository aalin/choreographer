//! What happens to an assignment when one of its runs ends.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AssignmentId(pub i64);

/// How often a run may be cut off by a crash before the user has to look at it.
const MAX_CRASHES: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssignmentState {
    /// Waiting for a free slot.
    Queued,
    Running,
    /// The worker asked a question.
    NeedsInput,
    Done,
    /// Waiting for the user to retry or cancel.
    Failed,
    Cancelled,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Changed => "changed",
            Self::NoChange => "no_change",
            Self::Research => "research",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Self::Changed, Self::NoChange, Self::Research]
            .into_iter()
            .find(|outcome| outcome.as_str() == text)
    }
}

impl AssignmentState {
    const ALL: [(Self, &str); 6] = [
        (Self::Queued, "queued"),
        (Self::Running, "running"),
        (Self::NeedsInput, "needs_input"),
        (Self::Done, "done"),
        (Self::Failed, "failed"),
        (Self::Cancelled, "cancelled"),
    ];

    pub fn as_str(self) -> &'static str {
        let entry = Self::ALL.iter().find(|(state, _)| *state == self);
        entry.expect("every state has a name").1
    }

    pub fn parse(text: &str) -> Option<Self> {
        let entry = Self::ALL.iter().find(|(_, name)| *name == text)?;
        Some(entry.0)
    }

    pub fn is_finished(self) -> bool {
        matches!(self, Self::Done | Self::Cancelled)
    }
}

/// An assignment as clients see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Assignment {
    pub id: AssignmentId,
    pub title: String,
    pub state: AssignmentState,
    pub outcome: Option<Outcome>,
    /// The worker's summary, or the reason for a failure.
    pub summary: Option<String>,
    pub question: Option<Question>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    pub question: String,
    pub options: Vec<String>,
}

/// What a worker says it achieved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// Files were changed.
    Changed,
    /// The work was already done, so nothing had to change.
    NoChange,
    /// The result is the report itself.
    Research,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunEnd {
    /// The worker called `submit_work`.
    Submitted,
    /// The worker called `ask_question`.
    Asked,
    /// The turn ended normally, but without either of the calls above.
    Incomplete,
    /// We stopped the run, for example because the project was stopped.
    Interrupted,
    /// The agent or the daemon died.
    Crashed,
    Failed(String),
    Cancelled,
}

/// How an assignment continues.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Next {
    pub state: AssignmentState,
    /// What to tell the agent when its session continues.
    pub prompt: Option<&'static str>,
    /// Why the user has to act.
    pub problem: Option<String>,
}

pub const CONTINUE: &str = "Your last turn was interrupted. Check the state of the files, \
    because your last action may be unfinished. Then continue with the task.";

const REMINDER: &str = "Your turn ended, but you have not reported a result. If the work is \
    complete, call submit_work. If you cannot continue without an answer, call ask_question. \
    Otherwise finish the work first.";

/// `reminded` says whether the worker was already asked to finish, and `crashes` counts the
/// earlier runs that crashed since the last one that ended normally.
pub fn after_run(end: RunEnd, reminded: bool, crashes: u32) -> Next {
    let state = |state| Next {
        state,
        prompt: None,
        problem: None,
    };
    let queued = |prompt| Next {
        prompt: Some(prompt),
        ..state(AssignmentState::Queued)
    };
    let failed = |problem: String| Next {
        problem: Some(problem),
        ..state(AssignmentState::Failed)
    };
    match end {
        RunEnd::Submitted => state(AssignmentState::Done),
        RunEnd::Asked => state(AssignmentState::NeedsInput),
        RunEnd::Cancelled => state(AssignmentState::Cancelled),
        RunEnd::Interrupted => queued(CONTINUE),
        RunEnd::Incomplete if !reminded => queued(REMINDER),
        RunEnd::Incomplete => failed("The worker stopped twice without a result".into()),
        RunEnd::Crashed if crashes + 1 < MAX_CRASHES => queued(CONTINUE),
        RunEnd::Crashed => failed(format!("The worker crashed {MAX_CRASHES} times")),
        RunEnd::Failed(problem) => failed(problem),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_worker_without_a_result_is_reminded_once() {
        let first = after_run(RunEnd::Incomplete, false, 0);
        assert_eq!(
            (first.state, first.prompt),
            (AssignmentState::Queued, Some(REMINDER))
        );
        let second = after_run(RunEnd::Incomplete, true, 0);
        assert_eq!(second.state, AssignmentState::Failed);
        assert!(second.problem.is_some());
    }

    #[test]
    fn crashes_are_retried_until_the_limit() {
        let states = [0, 1, 2].map(|crashes| after_run(RunEnd::Crashed, false, crashes).state);
        use AssignmentState::{Failed, Queued};
        assert_eq!(states, [Queued, Queued, Failed]);
    }

    #[test]
    fn an_interruption_is_never_counted_as_a_problem() {
        let next = after_run(RunEnd::Interrupted, true, 99);
        assert_eq!(
            (next.state, next.prompt),
            (AssignmentState::Queued, Some(CONTINUE))
        );
    }

    #[test]
    fn state_names_survive_storage() {
        for (state, name) in AssignmentState::ALL {
            assert_eq!(state.as_str(), name);
            assert_eq!(AssignmentState::parse(name), Some(state));
        }
    }
}
