//! Images that agents opened. They are apart from those that the user attached (`image.rs`): agents
//! are not told about them, and they are removed after some time.

use crate::activity::EntryId;
use crate::assignment::AssignmentId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenImage {
    /// The name of the copy in the project's directory for these images.
    pub file: String,
    /// The call that opened it. Its run is the turn of the planner, or a part of the work.
    pub entry: EntryId,
    /// Milliseconds since the Unix epoch.
    pub at: i64,
    /// The newest message of the conversation when the planner opened it, so it belongs after that
    /// one. Nothing if there was no message, or if it was not the planner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<i64>,
}

/// Which images a client wants to know of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "in", rename_all = "snake_case")]
pub enum SeenIn {
    /// Those of all workers and reviewers of this work, the newest first. An image that was opened
    /// several times is there once.
    Work { assignment: AssignmentId },
    /// Those that the planner opened after this message or a later one, the oldest first. With 0,
    /// these are all.
    Conversation { from: i64 },
}
