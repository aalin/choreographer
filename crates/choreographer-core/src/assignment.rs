//! What happens to an assignment when one of its runs ends.

use crate::progress::WorkProgress;
use crate::usage::{RunUsage, Usage};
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
    /// Waiting for an agent's review, or being reviewed by one.
    Reviewing,
    /// The work is complete and waits for the user's decision about it.
    InReview,
    /// Waiting to be merged, or being merged.
    Approved,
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
    const ALL: [(Self, &str); 9] = [
        (Self::Queued, "queued"),
        (Self::Running, "running"),
        (Self::NeedsInput, "needs_input"),
        (Self::Reviewing, "reviewing"),
        (Self::InReview, "in_review"),
        (Self::Approved, "approved"),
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
    /// Why finished work came back to the user.
    pub problem: Option<String>,
    pub question: Option<Question>,
    /// The sum of the runs.
    pub usage: Usage,
    /// Oldest first.
    pub runs: Vec<RunUsage>,
    pub progress: Box<WorkProgress>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    pub question: String,
    pub options: Vec<String>,
    #[serde(default)]
    pub waits_for: Respondent,
    /// What the planner would answer, if it left the decision to the user.
    #[serde(default)]
    pub recommendation: Option<String>,
}

/// Who should answer a question. The user can always do it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Respondent {
    Planner,
    #[default]
    User,
}

impl Respondent {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Planner => "planner",
            Self::User => "user",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Self::Planner, Self::User]
            .into_iter()
            .find(|respondent| respondent.as_str() == text)
    }
}

/// Work that is ready for a decision. Any later change gives it another commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Review {
    pub assignment: AssignmentId,
    pub commit: String,
    pub checks: Vec<Check>,
    pub diff: String,
}

/// The result of a command from `[checks]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    pub command: String,
    pub passed: bool,
    /// The last lines.
    pub output: String,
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
    /// The worker called `submit_work`, and there is nothing to merge.
    Submitted,
    /// The worker called `submit_work`, and its changes need a review.
    ForReview {
        by_agent: bool,
    },
    /// The reviewing agent accepts the work.
    Accepted,
    /// The reviewing agent wants changes.
    ChangesRequested(String),
    /// The approved work is part of the integration branch.
    Merged,
    /// The approved work does not fit the integration branch. The worker is told why.
    Outdated(String),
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
    pub prompt: Option<String>,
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
    let queued = |prompt: &str| Next {
        prompt: Some(prompt.into()),
        ..state(AssignmentState::Queued)
    };
    let failed = |problem: String| Next {
        problem: Some(problem),
        ..state(AssignmentState::Failed)
    };
    match end {
        RunEnd::Submitted | RunEnd::Merged => state(AssignmentState::Done),
        RunEnd::ForReview { by_agent: true } => state(AssignmentState::Reviewing),
        RunEnd::ForReview { by_agent: false } => state(AssignmentState::InReview),
        RunEnd::Accepted => state(AssignmentState::Approved),
        RunEnd::Outdated(prompt) => queued(&prompt),
        RunEnd::ChangesRequested(comment) => queued(&changes(&comment)),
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

/// The same for a run that merges approved work. No agent takes part in it, so if it fails, the
/// user decides again.
pub fn after_merge(end: RunEnd, crashes: u32) -> Next {
    let state = |state, problem| Next {
        state,
        prompt: None,
        problem,
    };
    match end {
        RunEnd::Interrupted => state(AssignmentState::Approved, None),
        RunEnd::Crashed if crashes + 1 < MAX_CRASHES => state(AssignmentState::Approved, None),
        RunEnd::Crashed => {
            let problem = format!("Merging was cut off {MAX_CRASHES} times");
            state(AssignmentState::InReview, Some(problem))
        }
        RunEnd::Failed(problem) => {
            let problem = format!("It could not be merged: {problem}");
            state(AssignmentState::InReview, Some(problem))
        }
        end => after_run(end, false, crashes),
    }
}

/// The same for a run in which an agent reviews the work. If it does not reach a decision, the
/// user has to.
pub fn after_review(end: RunEnd, crashes: u32) -> Next {
    let undecided = |problem: &str| Next {
        state: AssignmentState::InReview,
        prompt: None,
        problem: Some(format!("No agent has approved it: {problem}")),
    };
    match end {
        RunEnd::Crashed if crashes + 1 >= MAX_CRASHES => undecided("the review crashed too often"),
        RunEnd::Interrupted | RunEnd::Crashed => Next {
            state: AssignmentState::Reviewing,
            prompt: None,
            problem: None,
        },
        RunEnd::Incomplete => undecided("the reviewer ended without a decision"),
        RunEnd::Failed(problem) => undecided(&problem),
        end => after_run(end, false, crashes),
    }
}

/// What a worker is told after a review.
pub fn changes(comment: &str) -> String {
    format!(
        "Your work was reviewed and needs changes:\n\n{comment}\n\nMake these changes. Then call \
         submit_work again, with a summary of the whole task."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_worker_without_a_result_is_reminded_once() {
        let first = after_run(RunEnd::Incomplete, false, 0);
        assert_eq!(
            (first.state, first.prompt),
            (AssignmentState::Queued, Some(REMINDER.into()))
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
            (AssignmentState::Queued, Some(CONTINUE.into()))
        );
    }

    #[test]
    fn a_failed_merge_needs_a_new_decision_but_an_interrupted_one_goes_on() {
        let state = |end| after_merge(end, 0).state;
        assert_eq!(state(RunEnd::Interrupted), AssignmentState::Approved);
        assert_eq!(state(RunEnd::Crashed), AssignmentState::Approved);
        assert_eq!(state(RunEnd::Failed("x".into())), AssignmentState::InReview);
        assert_eq!(state(RunEnd::Merged), AssignmentState::Done);
        let outdated = after_merge(RunEnd::Outdated("Conflict".into()), 0);
        assert_eq!(outdated.state, AssignmentState::Queued);
        assert_eq!(outdated.prompt.as_deref(), Some("Conflict"));
    }

    #[test]
    fn the_user_decides_when_a_reviewing_agent_does_not() {
        let state = |end| after_review(end, 0).state;
        assert_eq!(state(RunEnd::Accepted), AssignmentState::Approved);
        assert_eq!(state(RunEnd::Interrupted), AssignmentState::Reviewing);
        for end in [RunEnd::Incomplete, RunEnd::Failed("x".into())] {
            assert_eq!(state(end), AssignmentState::InReview);
        }
        let changes = after_review(RunEnd::ChangesRequested("Shorter".into()), 0);
        assert_eq!(changes.state, AssignmentState::Queued);
        assert!(changes.prompt.unwrap().contains("Shorter"));
    }

    #[test]
    fn state_names_survive_storage() {
        for (state, name) in AssignmentState::ALL {
            assert_eq!(state.as_str(), name);
            assert_eq!(AssignmentState::parse(name), Some(state));
        }
    }
}
