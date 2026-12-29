//! What the search finds in everything that was written in a project.

use crate::assignment::AssignmentId;
use crate::graph::TaskId;
use crate::protocol::ChatMessage;
use serde::{Deserialize, Serialize};
use std::ops::Range;

/// Where a text was written. In the order in which the results are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A message from or to the planner.
    Conversation,
    /// What the worker on a task has to do.
    Instructions,
    /// What a worker asked, with the answer.
    Questions,
    /// A comment on finished work.
    Reviews,
    /// What a worker reported at the end.
    Summaries,
    Log,
}

impl Kind {
    pub const ALL: [Self; 6] = [
        Self::Conversation,
        Self::Instructions,
        Self::Questions,
        Self::Reviews,
        Self::Summaries,
        Self::Log,
    ];
}

/// A text that has all words. The kind and the ID together name it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hit {
    pub kind: Kind,
    /// Of the message, task, question, review, assignment or log entry.
    pub id: i64,
    /// What it belongs to. A log entry belongs to the first task that it names.
    pub task: Option<TaskId>,
    pub assignment: Option<AssignmentId>,
    /// Milliseconds since the Unix epoch.
    pub at: i64,
    /// The part of the text that matches best, in one line.
    pub passage: String,
    /// The words in the passage that match, in bytes.
    pub marks: Vec<Range<usize>>,
}

/// The whole text of a hit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Whole {
    pub kind: Kind,
    pub id: i64,
    pub at: i64,
    pub text: String,
}

/// A message with those around it, oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Around {
    pub id: i64,
    pub messages: Vec<ChatMessage>,
    /// The first message after them, if there are more.
    pub next: Option<i64>,
}

/// The first task that a text names, such as "Task 12: Merged".
pub fn named_task(text: &str) -> Option<TaskId> {
    let lower = text.to_ascii_lowercase();
    let mut parts = lower.split("task ").skip(1);
    parts.find_map(|part| {
        let end = part.find(|character: char| !character.is_ascii_digit());
        part[..end.unwrap_or(part.len())].parse().ok().map(TaskId)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_entry_belongs_to_the_task_that_it_names() {
        for (text, expected) in [
            ("Task 12: Merged", Some(12)),
            ("You moved task 3 (A task 4) before task 5 (B)", Some(3)),
            ("The task is over, task 7", Some(7)),
            ("Paused", None),
        ] {
            assert_eq!(named_task(text), expected.map(TaskId), "{text}");
        }
    }
}
