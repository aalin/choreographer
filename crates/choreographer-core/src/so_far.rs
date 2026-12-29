//! What work has changed before it is finished.

use serde::{Deserialize, Serialize};

/// All changes of unfinished work, as a review would show them now.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoFar {
    /// Like the diff of a review. A file that is too long has a line that says so instead of its
    /// changes.
    pub diff: String,
    /// All added and removed lines, also those that the diff leaves out.
    pub added: usize,
    pub removed: usize,
    /// How many changed files the diff does not even name.
    pub more_files: usize,
}
