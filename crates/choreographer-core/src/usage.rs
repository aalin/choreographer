//! What agents report that their runs cost, and the tokens that they used. With a subscription the
//! cost is not what the user pays.

use crate::graph::TaskId;
use serde::{Deserialize, Serialize};
use std::fmt;

/// The sum of some runs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Usage {
    /// Millionths of a US dollar.
    pub micro_usd: u64,
    /// An agent ran without reporting its cost, so the real sum is higher.
    pub is_minimum: bool,
}

impl Usage {
    /// Whether no agent has completed a run.
    pub fn is_empty(self) -> bool {
        self == Self::default()
    }

    pub fn add(&mut self, cost: Cost) {
        match cost {
            Cost::Reported { micro_usd } => self.micro_usd += micro_usd,
            Cost::Unknown => self.is_minimum = true,
            Cost::Running | Cost::NoAgent => {}
        }
    }
}

impl fmt::Display for Usage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const CENT: u64 = 10_000;
        match (self.micro_usd, self.is_minimum) {
            // "$0.00+" would look like nothing.
            (0..CENT, true) => f.write_str("unknown"),
            (1..CENT, false) => f.write_str("<$0.01"),
            (amount, is_minimum) => {
                let cents = (amount + CENT / 2) / CENT;
                let mark = if is_minimum { "+" } else { "" };
                write!(f, "${}.{:02}{mark}", cents / 100, cents % 100)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct ProjectUsage {
    /// All runs, including those of the planner and of cancelled work.
    pub total: Usage,
    /// With the agents of ideas.
    pub planner: Usage,
    /// In the conversation with the planner and in ideas.
    #[serde(default)]
    pub architect: Usage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunKind {
    Work,
    Review,
    /// The checks run again on finished work, together with what was merged since.
    Check,
    Merge,
}

impl RunKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Work => "work",
            Self::Review => "review",
            Self::Check => "check",
            Self::Merge => "merge",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Self::Work, Self::Review, Self::Check, Self::Merge]
            .into_iter()
            .find(|kind| kind.as_str() == text)
    }
}

/// What is known about the cost of a single run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cost {
    /// Agents report the cost at the end.
    Running,
    /// There was nothing to pay for, such as in a merge.
    NoAgent,
    /// The agent was cut off, or reports no cost.
    #[default]
    Unknown,
    Reported {
        micro_usd: u64,
    },
}

/// A run of an assignment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunUsage {
    pub kind: RunKind,
    pub cost: Cost,
    /// The model as the agent named it, once it did. If it changed, this is the last one.
    #[serde(default)]
    pub model: Option<String>,
    /// In milliseconds since the Unix epoch, like the next one. Nothing if the daemon is older.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<i64>,
    /// Nothing while it goes on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<i64>,
}

impl fmt::Display for RunUsage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.kind.as_str())?;
        match self.cost {
            Cost::NoAgent => Ok(()),
            Cost::Running => f.write_str(" running"),
            Cost::Unknown | Cost::Reported { .. } => {
                let mut usage = Usage::default();
                usage.add(self.cost);
                write!(f, " {usage}")
            }
        }
    }
}

/// Tokens, each counted in exactly one of the fields.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tokens {
    /// Input that has nothing to do with the cache of the provider.
    pub input: u64,
    /// Input that was written to the cache.
    pub cache_write: u64,
    /// Input that came from the cache.
    pub cache_read: u64,
    /// Everything that the model wrote, including its thoughts.
    pub output: u64,
}

impl Tokens {
    pub fn is_empty(self) -> bool {
        self == Self::default()
    }

    /// Everything that the model read.
    pub fn all_input(self) -> u64 {
        let cached = self.cache_write.saturating_add(self.cache_read);
        self.input.saturating_add(cached)
    }

    pub fn total(self) -> u64 {
        self.all_input().saturating_add(self.output)
    }

    /// Combines each field with the same one of `other`.
    pub fn with(self, other: Self, combine: impl Fn(u64, u64) -> u64) -> Self {
        Self {
            input: combine(self.input, other.input),
            cache_write: combine(self.cache_write, other.cache_write),
            cache_read: combine(self.cache_read, other.cache_read),
            output: combine(self.output, other.output),
        }
    }
}

/// What a run was for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    Work,
    Review,
    Check,
    Merge,
    /// A turn of the planner.
    Planning,
    /// The planner wrote down what its next session needs to know.
    Handover,
    /// The architect answered a question about the plan.
    Architect,
}

impl From<RunKind> for Purpose {
    fn from(kind: RunKind) -> Self {
        match kind {
            RunKind::Work => Self::Work,
            RunKind::Review => Self::Review,
            RunKind::Check => Self::Check,
            RunKind::Merge => Self::Merge,
        }
    }
}

/// Why a run of a worker started. One that only goes on, such as after a question, has the reason of
/// the run before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkReason {
    /// Nobody had done the work before.
    First,
    /// The finished work and the merged work changed the same places.
    Conflicts,
    /// Checks failed, right after the work or together with the merged work.
    FailedChecks,
    /// The user or an agent reviewed the work and wants changes.
    RequestedChanges,
}

impl WorkReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::First => "first",
            Self::Conflicts => "conflicts",
            Self::FailedChecks => "failed_checks",
            Self::RequestedChanges => "requested_changes",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [
            Self::First,
            Self::Conflicts,
            Self::FailedChecks,
            Self::RequestedChanges,
        ]
        .into_iter()
        .find(|reason| reason.as_str() == text)
    }
}

/// The tokens that a run used of one model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelTokens {
    /// Missing if the agent does not say which model it uses, such as Codex.
    pub model: Option<String>,
    pub tokens: Tokens,
}

/// What is known about the tokens of a single run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunTokens {
    /// They are saved at the end.
    Running,
    /// Nothing used tokens, such as in a merge.
    NoAgent,
    Unknown,
    Known {
        /// Subagents can use other models than the agent that started them.
        models: Vec<ModelTokens>,
        /// The run was cut off, so it used at least this much.
        is_incomplete: bool,
    },
}

/// A run of a project with its own tokens and cost, without those of earlier runs in the same session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenRun {
    pub purpose: Purpose,
    /// Only for work. Missing for runs from before this was recorded, and older daemons do not send
    /// it.
    #[serde(default)]
    pub reason: Option<WorkReason>,
    /// Several if one worker did them together. Nobody knows how much each of them used. Empty for
    /// the planner, for commits that were brought in from the main branch, and for work that
    /// another attempt had replaced before this was recorded.
    pub tasks: Vec<TaskId>,
    /// In milliseconds since the Unix epoch.
    pub started_at: i64,
    pub ended_at: Option<i64>,
    /// The last model of the main agent, if it named one.
    pub model: Option<String>,
    pub tokens: RunTokens,
    /// Older daemons do not send it.
    #[serde(default)]
    pub cost: Cost,
    /// How large the context of the main agent became, in tokens. Codex does not report it.
    pub largest_context: Option<u64>,
    /// How often the main agent called the model. Codex does not report it.
    pub steps: Option<u64>,
}

/// What the agents of a project used, for clients that show it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spending {
    /// Oldest first.
    pub runs: Vec<TokenRun>,
    /// The titles of their tasks, also of those that are not in the plan any more.
    pub titles: Vec<(TaskId, String)>,
    /// How many older runs are missing, because a message has a limit.
    pub left_out: usize,
}

/// Whose sessions are asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContextOf {
    Planner,
    /// Exactly these tasks, which one worker did together if there are several.
    Tasks(Vec<TaskId>),
}

/// What something in the context of an agent is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContextKind {
    /// Everything that was there before the agent did something.
    Instructions,
    /// What the agent kept when its context was compacted.
    Summary,
    Files,
    Commands,
    /// The results of all other tools.
    Tools,
    /// Messages, and the input of calls.
    Own,
    /// What is left of the measured size, such as thoughts.
    NotVisible,
}

impl ContextKind {
    pub const ALL: [Self; 7] = [
        Self::Instructions,
        Self::Summary,
        Self::Files,
        Self::Commands,
        Self::Tools,
        Self::Own,
        Self::NotVisible,
    ];
}

/// Something single in the context, or the same file or command several times.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextItem {
    pub kind: ContextKind,
    /// Such as a path or a command.
    pub name: String,
    /// An estimate.
    pub tokens: u64,
    pub times: usize,
}

/// What fills the context of an agent at the end of a session, or so far.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionContext {
    /// Which session it is, counted from zero and the oldest first, and how many there are.
    pub index: usize,
    pub count: usize,
    pub purpose: Purpose,
    /// In milliseconds since the Unix epoch.
    pub started_at: i64,
    pub model: Option<String>,
    pub is_running: bool,
    /// The size that the agent reported for its last step. Codex does not report it.
    pub measured: Option<u64>,
    /// The size of each kind that is known. They add up to the measured size. Only the
    /// instructions are measured, and everything else is an estimate.
    pub parts: Vec<(ContextKind, u64)>,
    /// The largest first.
    pub items: Vec<ContextItem>,
    /// How often the context was compacted. The parts are what is there since the last time.
    pub compactions: usize,
    /// A part of the output cannot be read.
    pub is_incomplete: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_cost_never_looks_like_zero() {
        let shown = |micro_usd, is_minimum| {
            let usage = Usage {
                micro_usd,
                is_minimum,
            };
            usage.to_string()
        };
        assert_eq!(shown(1_204_999, false), "$1.20");
        assert_eq!(shown(1_205_000, true), "$1.21+");
        assert_eq!(shown(0, false), "$0.00");
        assert_eq!(shown(0, true), "unknown");
        assert_eq!(shown(300, false), "<$0.01");
        assert_eq!(shown(300, true), "unknown");
    }

    #[test]
    fn a_run_from_an_older_daemon_has_an_unknown_cost() {
        let run = r#"{"purpose":"work","tasks":[1],"started_at":0,"ended_at":1,"model":null,
            "tokens":"unknown","largest_context":null,"steps":null}"#;
        let run: TokenRun = serde_json::from_str(run).unwrap();
        assert_eq!(run.cost, Cost::Unknown);
    }

    #[test]
    fn only_agents_without_a_report_make_a_sum_a_minimum() {
        let mut usage = Usage::default();
        for cost in [Cost::NoAgent, Cost::Running] {
            usage.add(cost);
        }
        assert!(usage.is_empty());
        usage.add(Cost::Reported { micro_usd: 250_000 });
        assert_eq!(usage.to_string(), "$0.25");
        usage.add(Cost::Unknown);
        assert_eq!(usage.to_string(), "$0.25+");
    }
}
