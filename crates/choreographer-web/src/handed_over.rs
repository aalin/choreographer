//! What the architect does with a proposal or a question that the user left to it, and what came of
//! it. The rules are those of the TUI.

use crate::markdown;
use crate::messages::WithArchitect;
use choreographer_core::graph::HandedOverState;

/// Nothing if the architect never had it. `stops_more` says whether the architect has something else
/// in the same conversation.
pub fn shown(state: Option<&HandedOverState>, stops_more: bool) -> Option<WithArchitect> {
    Some(match state? {
        HandedOverState::Deciding { since } => WithArchitect::Deciding {
            since: *since,
            stops_more,
        },
        HandedOverState::LeftToUser { advice } => WithArchitect::LeftToUser {
            advice: markdown::parse(advice),
        },
        HandedOverState::Failed { why } => WithArchitect::Failed { why: why.clone() },
    })
}

/// Whether to stop the architect stops more than one decision: it can only be stopped as a whole.
/// `asked_since` is when it was asked something that it has not answered yet, and `deciding` how
/// much it has to decide in this conversation.
pub fn stops_more(asked_since: Option<i64>, deciding: usize) -> bool {
    asked_since.is_some() || deciding > 1
}
