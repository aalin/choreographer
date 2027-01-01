//! What is behind a change of the plan: a finding of a worker, or the decision that follows from
//! its work. It only explains the change, and never approves it.

use crate::finding::FindingId;
use crate::graph::TaskId;
use crate::progress::clean;
use serde::{Deserialize, Serialize};

/// How many causes one change can have.
pub const MAX_CAUSES: usize = 10;

/// Characters of a finding or a decision that are shown with a change.
const SHOWN: usize = 150;

/// A cause as the author of a change names it, such as `{"finding": 3}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BecauseOf {
    Finding(FindingId),
    /// The decision that the finished work on this task handed in.
    DecisionOf(TaskId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CauseKind {
    Finding,
    Decision,
}

/// A cause as it is kept with the change. It repeats the text, because the work can hand in another
/// decision later.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cause {
    pub kind: CauseKind,
    /// That of the finding, or of the task that the author named.
    pub number: i64,
    /// The tasks of the work that it came from. New commits of the main branch have none.
    pub tasks: Vec<TaskId>,
    /// The title of the finding, or the whole decision.
    pub text: String,
}

impl Cause {
    /// One line for the user, such as `Because of a finding from #85: The cache is never cleared`.
    pub fn words(&self) -> String {
        let tasks: Vec<_> = self.tasks.iter().map(|id| format!("#{}", id.0)).collect();
        let tasks = match tasks.split_last() {
            None => String::new(),
            Some((last, [])) => last.clone(),
            Some((last, others)) => format!("{} and {last}", others.join(", ")),
        };
        let what = match (self.kind, tasks.is_empty()) {
            (CauseKind::Finding, true) => "a finding from a worker".into(),
            (CauseKind::Finding, false) => format!("a finding from {tasks}"),
            (CauseKind::Decision, true) => "the decision of a worker".into(),
            (CauseKind::Decision, false) => format!("the decision of the worker on {tasks}"),
        };
        let text = clean(&self.text);
        let text = match text.char_indices().nth(SHOWN) {
            Some((end, _)) => format!("{}\u{2026}", text[..end].trim_end()),
            None => text,
        };
        format!("Because of {what}: {text}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_decision_of_a_group_is_one_short_line() {
        let cause = Cause {
            kind: CauseKind::Decision,
            number: 12,
            tasks: vec![TaskId(12), TaskId(13)],
            text: format!("Use\n\n{}", "é".repeat(1_000)),
        };
        let expected = format!(
            "Because of the decision of the worker on #12 and #13: Use {}\u{2026}",
            "é".repeat(SHOWN - 4)
        );
        assert_eq!(cause.words(), expected);
    }
}
