//! A new session for the planner when the user asks for one: the planner writes notes, and goes on
//! with them. The daemon also does this by itself when the session is large.

use serde::{Deserialize, Serialize};

/// Below this many tokens, the notes cost more than a smaller session saves.
pub const WORTH_IT: u64 = 40_000;

/// Why a planner without a session cannot start fresh.
pub const NOTHING_TO_DO: &str =
    "There is nothing to do: the planner starts fresh with your next message anyway";

/// What the conversation says while the planner finishes its turn.
pub const WAITS: &str = "Starts fresh after this turn";
/// What the conversation says afterwards.
pub const STARTED: &str = "The planner started fresh";
pub const FAILED: &str = "The planner could not start fresh, so it goes on as before";

/// The session with which the planner goes on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct PlannerSession {
    /// How many tokens it had after the last completed turn, if the agent reports it.
    pub size: Option<u64>,
    pub fresh_start: Option<FreshStart>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum FreshStart {
    /// It follows after the current turn.
    Waits,
    /// The planner writes its notes.
    Runs,
}

impl PlannerSession {
    /// Asks the user before the planner starts fresh.
    pub fn question(&self) -> String {
        let size = match self.size {
            Some(size) => format!("Its session has {} tokens.", thousands(size)),
            None => "The size of its session is not known.".into(),
        };
        let advice = match self.size {
            Some(size) if size < WORTH_IT => format!(
                " Below {} tokens, this is not worth it yet.",
                thousands(WORTH_IT)
            ),
            _ => String::new(),
        };
        format!(
            "Let the planner start fresh? It writes short notes and goes on with them. The \
             conversation stays visible. {size}{advice}"
        )
    }
}

/// Such as "85k". It is rounded down, so that 39,999 is not the limit.
fn thousands(tokens: u64) -> String {
    match tokens {
        0..1000 => tokens.to_string(),
        _ => format!("{}k", tokens / 1000),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_question_says_if_the_session_is_still_small() {
        let question = |size| {
            let session = PlannerSession {
                size,
                fresh_start: None,
            };
            session.question()
        };
        let small = question(Some(WORTH_IT - 1));
        assert!(small.contains("has 39k tokens. Below 40k tokens, this is not worth it yet."));
        assert!(question(Some(WORTH_IT)).ends_with("has 40k tokens."));
        assert!(question(None).ends_with("is not known."));
    }
}
