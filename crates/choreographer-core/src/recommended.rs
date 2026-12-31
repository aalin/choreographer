//! What connected agents recommend about a question, an approach or finished work. It settles nothing, and is
//! never mixed with what the worker or the planner recommends.

use crate::question::{self, Answer, Part};
use serde::{Deserialize, Serialize};

/// Characters of each text of a recommendation. The user reads it next to the question.
pub const MAX_TEXT: usize = 2000;

/// What the user should do with an approach or finished work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Approve,
    RequestChanges,
}

/// The call of a connected agent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Advice {
    /// Only for an approach or finished work.
    #[serde(default)]
    pub decision: Option<Decision>,
    /// What has to be different in it.
    #[serde(default)]
    pub changes: String,
    /// Some of the questions can be left out.
    #[serde(default)]
    pub answers: Vec<Answer>,
    #[serde(default)]
    pub reason: String,
}

/// An [`Advice`] as the user sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recommendation {
    /// What the program of the agent calls itself, in one line. Nobody has verified it, and it can
    /// be empty.
    pub agent: String,
    /// Milliseconds since the Unix epoch.
    pub at: i64,
    #[serde(flatten)]
    pub advice: Advice,
}

/// What a connected agent recommends about a version of finished work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkAdvice {
    /// The version that was reviewed.
    pub commit: String,
    /// The work still waits for a review of this version. Otherwise the advice is outdated.
    pub is_current: bool,
    #[serde(flatten)]
    pub recommendation: Recommendation,
}

impl Advice {
    /// Refuses what the user could not understand. The agent reads the error, so it says what to
    /// do instead. `has_decision` is true for an approach and for finished work.
    pub fn check(&self, has_decision: bool, parts: &[Part]) -> Result<(), String> {
        let has_changes = !self.changes.trim().is_empty();
        match (has_decision, self.decision) {
            (false, None) if has_changes => {
                return Err(
                    "`changes` is only for approaches and finished work. Use `answers`".into(),
                );
            }
            (false, None) if self.answers.is_empty() => {
                return Err(
                    "say in `answers` what you recommend, for at least one of the questions, \
                            such as [{\"question\": 1, \"options\": [2]}]"
                        .into(),
                );
            }
            (false, None) => {}
            (false, Some(_)) => {
                return Err(
                    "`decision` is only for approaches and finished work. Use `answers`".into(),
                );
            }
            (true, None) => {
                return Err(
                    "say in `decision` what you recommend: \"approve\" or \"request_changes\""
                        .into(),
                );
            }
            (true, Some(Decision::RequestChanges)) if !has_changes => {
                return Err("say in `changes` what should be different".into());
            }
            (true, Some(Decision::Approve)) if has_changes => {
                return Err(
                    "`changes` does not fit to \"approve\". Use \"request_changes\", or leave \
                     it out"
                        .into(),
                );
            }
            (true, Some(_)) => {}
        }
        if self.reason.trim().is_empty() {
            return Err("say in `reason` why you recommend this".into());
        }
        if self.answers.iter().any(|one| !one.comment.is_empty()) {
            return Err("`answers` has no `comment` here. Put it into `reason`".into());
        }
        question::write_some(parts, &self.answers)?;
        let own = self.answers.iter().map(|answer| ("own", &answer.own));
        let mut texts = own.chain([("reason", &self.reason), ("changes", &self.changes)]);
        match texts.find(|(_, text)| text.chars().count() > MAX_TEXT) {
            None => Ok(()),
            Some((field, text)) => Err(format!(
                "`{field}` has {} characters. Shorten it to at most {MAX_TEXT}",
                text.chars().count()
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_incomplete_or_wrong_is_refused_with_what_to_do() {
        let parts = [Part::new("Which?", &["left", "right"])];
        let advice = |answers: &[Answer]| Advice {
            answers: answers.to_vec(),
            reason: "Shorter".into(),
            ..Advice::default()
        };
        let decided = |decision, changes: &str| Advice {
            decision: Some(decision),
            changes: changes.into(),
            ..advice(&[])
        };
        let right = [Answer::option(2)];
        assert_eq!(advice(&right).check(false, &parts), Ok(()));
        assert_eq!(decided(Decision::Approve, "").check(true, &parts), Ok(()));
        let no_reason = Advice {
            reason: " ".into(),
            ..advice(&right)
        };
        for (advice, is_approach, expected) in [
            (advice(&[]), false, "`answers`"),
            (advice(&[Answer::option(3)]), false, "only 1 to 2"),
            (no_reason, false, "`reason`"),
            (decided(Decision::Approve, ""), false, "only for approaches"),
            (advice(&right), true, "`decision`"),
            (decided(Decision::RequestChanges, ""), true, "`changes`"),
            (decided(Decision::Approve, "x"), true, "\"request_changes\""),
            (advice(&[Answer::own("x".repeat(2001))]), false, "Shorten"),
        ] {
            let error = advice.check(is_approach, &parts).unwrap_err();
            assert!(error.contains(expected), "{error}");
        }
    }
}
