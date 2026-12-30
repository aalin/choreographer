//! What agents report that their runs cost, and the tokens that they used. With a subscription the
//! cost is not what the user pays.

use crate::graph::TaskId;
use serde::{Deserialize, Serialize};
use std::fmt;

/// The sum of some runs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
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
pub struct ProjectUsage {
    /// All runs, including those of the planner and of cancelled work.
    pub total: Usage,
    pub planner: Usage,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cost {
    /// Agents report the cost at the end.
    Running,
    /// There was nothing to pay for, such as in a merge.
    NoAgent,
    /// The agent was cut off, or reports no cost.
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

/// A run of a project with its own tokens, without those of earlier runs in the same session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenRun {
    pub purpose: Purpose,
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
