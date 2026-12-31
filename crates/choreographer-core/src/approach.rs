//! A worker can show its approach before it changes anything: what it will do and what it has to
//! know first. The user approves it or comments on it, and then the same session goes on.

use crate::assignment::Question;
use crate::graph::Author;
use crate::question::{self, Part, QuestionId};
use crate::recommended::Recommendation;
use crate::settled::SettledBy;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Characters of an approach. Nobody decides quickly about a longer one.
pub const MAX_TEXT: usize = 12_000;

/// Which tasks need an approach, if the user has not decided it for a single one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ApproachSetting {
    /// Those that the planner marked.
    #[default]
    Marked,
    Always,
    Never,
}

/// The mark of a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApproachMark {
    /// Whether the worker shows its approach first.
    pub is_wanted: bool,
    pub by: Author,
}

impl ApproachMark {
    /// Whether it stays when the specification changes or is removed.
    pub fn is_of_user(&self) -> bool {
        self.by == Author::User
    }
}

impl fmt::Display for ApproachMark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = if self.is_wanted { "yes" } else { "no" };
        let who = match self.by {
            Author::User => "you",
            Author::Planner => "the planner",
            Author::Mcp => "a connected agent",
        };
        write!(f, "{what}, chosen by {who}")
    }
}

impl ApproachSetting {
    /// Whether a task with this mark needs an approach. The user's choice for it is stronger.
    pub fn applies_to(self, mark: Option<&ApproachMark>) -> bool {
        match (mark, self) {
            (Some(mark), _) if mark.is_of_user() => mark.is_wanted,
            (_, Self::Always) => true,
            (_, Self::Never) => false,
            (mark, Self::Marked) => mark.is_some_and(|mark| mark.is_wanted),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApproachState {
    /// The user has to decide.
    Waiting,
    Approved,
    /// The user wants another version.
    Commented,
}

impl ApproachState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Approved => "approved",
            Self::Commented => "commented",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Self::Waiting, Self::Approved, Self::Commented]
            .into_iter()
            .find(|state| state.as_str() == text)
    }
}

/// One version of an approach.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approach {
    /// Counts from 1 within an assignment.
    pub version: u32,
    /// Markdown.
    pub text: String,
    /// What the worker has to know before it begins. Often empty.
    pub parts: Vec<Part>,
    pub state: ApproachState,
    /// The answers in the words that the worker reads. Empty if there are none.
    pub answers: String,
    /// What has to be different. Empty if there is no comment.
    pub comment: String,
    /// When it was handed in, in milliseconds since the Unix epoch.
    pub at: i64,
    /// Who decided about it. Nothing while it waits, or if that is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settled_by: Option<SettledBy>,
    /// What connected agents recommend for this version.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from_connected: Vec<Recommendation>,
}

impl Approach {
    /// Its questions, which are answered like all others.
    pub fn question(&self) -> Question {
        Question {
            from_connected: self.from_connected.clone(),
            ..Question::new(QuestionId(self.version.into()), self.parts.clone())
        }
    }

    /// The text with the questions, and the answers, for an agent that has not seen them.
    pub fn with_answers(&self) -> String {
        let mut parts = vec![self.text.clone()];
        if !self.answers.is_empty() {
            let questions = question::short(&self.parts);
            parts.push(format!("Its questions:\n\n{questions}"));
            let whose = match &self.settled_by {
                None => "The answers".into(),
                Some(SettledBy::User) => "The user's answers".into(),
                Some(by) => format!("The answers from {by}"),
            };
            parts.push(format!("{whose}:\n\n{}", self.answers));
        }
        parts.join("\n\n")
    }
}

/// Refuses an approach that the user could not decide about.
pub fn check(text: &str, parts: &[Part]) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("the text of the approach is empty".into());
    }
    let length = text.chars().count();
    if length > MAX_TEXT {
        return Err(format!(
            "the approach has {length} characters. Shorten it to at most {MAX_TEXT}: leave out \
             what the user does not need for the decision"
        ));
    }
    match parts {
        [] => Ok(()),
        parts => question::check(parts),
    }
}

/// What the worker is told when its approach was approved. `answers` comes from
/// [`question::write`].
pub fn approved(parts: &[Part], answers: &str, by: &SettledBy) -> String {
    let mut texts = vec![format!("{} approved your approach.", by.capitalized())];
    if !answers.is_empty() {
        texts.push(question::reply(parts, answers, None));
    }
    texts.push("Do the work now, and call submit_work when it is complete.".into());
    texts.join("\n\n")
}

/// The same for a comment. `answers` comes from [`question::write_some`].
pub fn commented(parts: &[Part], answers: &str, comment: &str, by: &SettledBy) -> String {
    let mut texts = vec![format!(
        "{} read your approach and wants something to be different:\n\n{comment}",
        by.capitalized()
    )];
    if !answers.is_empty() {
        texts.push(question::reply(parts, answers, None));
    }
    texts.push(
        "Hand in a new version with submit_approach. It replaces the last one, so it has to be \
         complete."
            .into(),
    );
    texts.join("\n\n")
}
