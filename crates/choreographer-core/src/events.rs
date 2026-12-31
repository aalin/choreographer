//! What connected agents can follow: the kinds of events, and the place in their order from which
//! an agent goes on.

use crate::project::ProjectId;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// How long a call waits if the agent names no time, in seconds.
pub const WAIT: u64 = 50;
/// The longest time that an agent can name.
pub const MAX_WAIT: u64 = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    /// A question waits. If the planner has it first, `PassedOn` can follow.
    Question,
    /// A version of an approach waits.
    Approach,
    /// The planner left a question of a worker to the user.
    PassedOn,
    /// A question or an approach does not wait any more, for whatever reason.
    Settled,
    /// Work is complete, or waits for the user again after it could not be merged.
    Finished,
    Merged,
    Failed,
    /// An idea has a new draft, or its draft was removed.
    Draft,
}

impl EventKind {
    pub const ALL: [Self; 8] = [
        Self::Question,
        Self::Approach,
        Self::PassedOn,
        Self::Settled,
        Self::Finished,
        Self::Merged,
        Self::Failed,
        Self::Draft,
    ];
    /// What ends a wait if the agent names no kinds.
    pub const RELEVANT: [Self; 5] = [
        Self::Question,
        Self::Approach,
        Self::PassedOn,
        Self::Finished,
        Self::Failed,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Question => "question",
            Self::Approach => "approach",
            Self::PassedOn => "passed_on",
            Self::Settled => "settled",
            Self::Finished => "finished",
            Self::Merged => "merged",
            Self::Failed => "failed",
            Self::Draft => "draft",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == text)
    }
}

/// Everything up to this event was read. As a text, it is `3-120` for event 120 in project 3, so
/// that a cursor of another project is noticed. 0 is before the first event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Cursor {
    pub project: ProjectId,
    pub event: i64,
}

impl fmt::Display for Cursor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.project.0, self.event)
    }
}

impl FromStr for Cursor {
    type Err = String;

    /// The agent reads the error.
    fn from_str(text: &str) -> Result<Self, String> {
        let cursor = text.split_once('-').and_then(|(project, event)| {
            Some(Self {
                project: ProjectId(project.parse().ok()?),
                event: event.parse().ok()?,
            })
        });
        // Each has only one way to be written.
        let cursor = cursor.filter(|cursor| cursor.event >= 0 && cursor.to_string() == text);
        cursor.ok_or_else(|| {
            format!(
                "\"{text}\" is no cursor. Use one from an answer of read_events or \
                 wait_for_events, or leave it out"
            )
        })
    }
}

impl TryFrom<String> for Cursor {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        text.parse()
    }
}

impl From<Cursor> for String {
    fn from(cursor: Cursor) -> Self {
        cursor.to_string()
    }
}
