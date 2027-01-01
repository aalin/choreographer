//! Who settled a question, an approach or finished work. This is about single answers. The decisions of an idea,
//! which can follow from them, are in `idea.rs`.

use crate::asked::AskedId;
use crate::assignment::AssignmentId;
use crate::graph::TaskId;
use crate::idea::IdeaId;
use crate::question::{self, Answer, Part, QuestionId};
use serde::{Deserialize, Serialize};
use std::fmt;

/// Who decided. Agents read it as text, see [`fmt::Display`]. Where this is missing, the decision is
/// from before it was recorded, and nothing may be claimed about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "who", rename_all = "snake_case")]
pub enum SettledBy {
    User,
    Planner,
    /// The architect, because the user left the decision to it.
    Architect {
        reason: String,
    },
    /// An agent that the user connected.
    Connected {
        /// What its program calls itself, in one line. It is only a label that nobody has verified,
        /// and can be empty.
        name: String,
    },
}

impl fmt::Display for SettledBy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::User => f.write_str("the user"),
            Self::Planner => f.write_str("the planner"),
            Self::Architect { .. } => {
                f.write_str("the architect (the user left the decision to it)")
            }
            Self::Connected { name } if name.is_empty() => {
                f.write_str("a connected agent (not the user)")
            }
            Self::Connected { name } => {
                write!(f, "the connected agent \"{name}\" (not the user)")
            }
        }
    }
}

impl SettledBy {
    /// The same for the start of a sentence.
    pub fn capitalized(&self) -> String {
        let text = self.to_string();
        let (first, rest) = text.split_at(1);
        first.to_uppercase() + rest
    }

    /// What the agent that asked has to know besides the answer. Nothing if the name says it all.
    pub fn explanation(&self) -> Option<String> {
        let Self::Architect { reason } = self else {
            return None;
        };
        Some(format!(
            "The user left this decision to the architect, so it counts like one of the user, but \
             it grants no permission. The architect's reason: {reason}"
        ))
    }
}

/// Higher numbers are newer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SettledId(pub i64);

/// A decision with everything that a list shows of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settled {
    pub id: SettledId,
    pub by: SettledBy,
    /// Milliseconds since the Unix epoch.
    pub at: i64,
    pub subject: Subject,
    /// What was asked. Empty for an approach without questions.
    pub parts: Vec<Part>,
    /// Some can be missing if changes of an approach were requested. Finished work has none.
    pub answers: Vec<Answer>,
    /// Why it was decided like this. Only connected agents and the architect have to say it.
    pub reason: String,
    pub is_read: bool,
}

impl Settled {
    /// The questions as text. Empty if there are none.
    pub fn question(&self) -> String {
        question::short(&self.parts)
    }

    /// The answers as text, with the titles of the chosen options. Empty if there are none.
    pub fn answer(&self) -> String {
        question::write_some(&self.parts, &self.answers).unwrap_or_default()
    }
}

/// What a decision was about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Subject {
    WorkerQuestion {
        work: Work,
        question: QuestionId,
    },
    Approach {
        work: Work,
        version: u32,
        /// Otherwise changes were requested.
        is_approved: bool,
        /// What has to be different. Empty if it was approved.
        comment: String,
    },
    PlannerQuestion {
        question: QuestionId,
    },
    IdeaQuestion {
        idea: IdeaId,
        /// Of the idea.
        title: String,
        question: QuestionId,
    },
    FinishedWork {
        work: Work,
        /// The version that was reviewed.
        commit: String,
        /// Otherwise changes were requested.
        is_approved: bool,
        /// What the worker has to change. Empty if it was approved.
        changes: String,
    },
}

impl Subject {
    /// How connected agents name it. Nothing for finished work, which they name with its
    /// assignment and commit.
    pub fn asked(&self) -> Option<AskedId> {
        Some(match self {
            Self::WorkerQuestion { question, .. } => AskedId::Worker(*question),
            Self::PlannerQuestion { question } => AskedId::Planner(*question),
            Self::IdeaQuestion { question, .. } => AskedId::Idea(*question),
            Self::Approach { work, version, .. } => AskedId::Approach {
                assignment: work.assignment,
                version: *version,
            },
            Self::FinishedWork { .. } => return None,
        })
    }
}

/// The work that a decision was about, also if another attempt has replaced it since.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Work {
    pub assignment: AssignmentId,
    /// More than one only for a group.
    pub tasks: Vec<TaskId>,
    /// Of the task or the group.
    pub title: String,
}

/// A question of a worker that a connected agent or the architect answered, as the work shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answered {
    pub by: SettledBy,
    /// Milliseconds since the Unix epoch.
    pub at: i64,
    /// Without the options. Markdown, like the next one.
    pub question: String,
    pub answer: String,
    pub reason: String,
}

/// What a connected agent decided about finished work, as the work shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkDecision {
    pub by: SettledBy,
    /// Milliseconds since the Unix epoch.
    pub at: i64,
    /// The version that was reviewed. The work can have a newer one now.
    pub commit: String,
    /// Otherwise changes were requested.
    pub is_approved: bool,
    /// What the worker has to change. Markdown, like the next one. Empty if it was approved.
    pub changes: String,
    pub reason: String,
}

/// A portion of the decisions of connected agents, newest first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettledPage {
    pub entries: Vec<Settled>,
    /// How many of the whole project the user has not read.
    pub unread: usize,
    /// There are older ones than the last entry.
    pub has_more: bool,
}

/// Which decisions the user has read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettledRead {
    One(SettledId),
    /// This one and all older ones. To mark all, name the newest one that the user saw, so that one
    /// that has just arrived stays unread.
    UpTo(SettledId),
}
