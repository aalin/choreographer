//! What waits for a decision, or did: the questions of workers, of the planner and of ideas, and
//! approaches. Connected agents name it with an [`AskedId`].

use crate::assignment::AssignmentId;
use crate::question::QuestionId;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// Names a question or a version of an approach. As a text, it is `worker-12`, `planner-34`,
/// `idea-7`, or `approach-5-2` for version 2 of assignment 5. The origin is a part of it, because
/// the numbers of different origins can be the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum AskedId {
    Worker(QuestionId),
    Planner(QuestionId),
    /// The number is that of the question, and not of the idea.
    Idea(QuestionId),
    Approach {
        assignment: AssignmentId,
        version: u32,
    },
}

/// Where a question comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Worker,
    Planner,
    Idea,
    Approach,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AskedState {
    /// It waits for a decision.
    Open,
    Answered,
    /// Only for an approach, like the next one.
    Approved,
    /// Another version was requested.
    Commented,
    /// The user closed it without an answer.
    Dismissed,
    /// The planner took it back.
    Withdrawn,
    /// Nobody decided it, and it does not wait any more, because its work or idea ended.
    Closed,
}

/// Which states are wanted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StateFilter {
    All,
    #[serde(untagged)]
    Only(AskedState),
}

impl Default for StateFilter {
    fn default() -> Self {
        Self::Only(AskedState::Open)
    }
}

impl StateFilter {
    pub fn has(self, state: AskedState) -> bool {
        match self {
            Self::All => true,
            Self::Only(only) => only == state,
        }
    }
}

impl AskedId {
    pub fn origin(self) -> Origin {
        match self {
            Self::Worker(_) => Origin::Worker,
            Self::Planner(_) => Origin::Planner,
            Self::Idea(_) => Origin::Idea,
            Self::Approach { .. } => Origin::Approach,
        }
    }
}

impl fmt::Display for AskedId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Worker(id) => write!(f, "worker-{}", id.0),
            Self::Planner(id) => write!(f, "planner-{}", id.0),
            Self::Idea(id) => write!(f, "idea-{}", id.0),
            Self::Approach {
                assignment,
                version,
            } => write!(f, "approach-{}-{version}", assignment.0),
        }
    }
}

impl FromStr for AskedId {
    type Err = String;

    /// The agent reads the error, so it says what to write instead.
    fn from_str(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let question = |number: &str| number.parse().ok().map(QuestionId);
        let id = text
            .split_once('-')
            .and_then(|(origin, rest)| match origin {
                "worker" => question(rest).map(Self::Worker),
                "planner" => question(rest).map(Self::Planner),
                "idea" => question(rest).map(Self::Idea),
                "approach" => {
                    let (assignment, version) = rest.split_once('-')?;
                    Some(Self::Approach {
                        assignment: AssignmentId(assignment.parse().ok()?),
                        version: version.parse().ok()?,
                    })
                }
                _ => None,
            });
        // Each has only one way to be written, so `worker-+1` is none.
        id.filter(|id| id.to_string() == text).ok_or_else(|| {
            format!(
                "\"{text}\" is no identifier of a question or an approach. It looks like \
                 worker-12, planner-34, idea-7 or approach-5-2, and read_questions shows it"
            )
        })
    }
}

impl TryFrom<String> for AskedId {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        text.parse()
    }
}

impl From<AskedId> for String {
    fn from(id: AskedId) -> Self {
        id.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_identifier_is_written_and_read_again() {
        let approach = AskedId::Approach {
            assignment: AssignmentId(5),
            version: 2,
        };
        for (id, text) in [
            (AskedId::Worker(QuestionId(12)), "worker-12"),
            (AskedId::Planner(QuestionId(12)), "planner-12"),
            (AskedId::Idea(QuestionId(7)), "idea-7"),
            (approach, "approach-5-2"),
        ] {
            assert_eq!(id.to_string(), text);
            assert_eq!(text.parse(), Ok(id));
            let json = serde_json::to_string(&id).unwrap();
            assert_eq!(json, format!("\"{text}\""));
            assert_eq!(serde_json::from_str::<AskedId>(&json).unwrap(), id);
        }
        for wrong in ["12", "worker-", "worker-+1", "approach-5", "task-3", ""] {
            let error = wrong.parse::<AskedId>().unwrap_err();
            assert!(error.contains("read_questions"), "{error}");
        }
    }

    #[test]
    fn a_state_or_all_of_them_can_be_wanted() {
        let read = |text: &str| serde_json::from_str::<StateFilter>(text).unwrap();
        assert_eq!(read("\"all\""), StateFilter::All);
        let dismissed = StateFilter::Only(AskedState::Dismissed);
        assert_eq!(read("\"dismissed\""), dismissed);
    }
}
