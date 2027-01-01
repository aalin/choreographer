//! What workers notice outside of their tasks. The planner decides whether anything follows.

use crate::progress::{check, clean};
use serde::{Deserialize, Serialize};

/// Characters of the title.
pub const MAX_FINDING_TITLE: usize = 100;
/// Characters of the details.
pub const MAX_DETAILS: usize = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FindingId(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingKind {
    /// Something is wrong.
    Problem,
    /// Something that is good to know.
    Discovery,
    /// Something that the documentation of the project should say.
    Documentation,
}

impl FindingKind {
    pub const ALL: [Self; 3] = [Self::Problem, Self::Discovery, Self::Documentation];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Problem => "problem",
            Self::Discovery => "discovery",
            Self::Documentation => "documentation",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == text)
    }
}

/// A finding as a worker reports it. It does not end the worker's turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindingReport {
    pub kind: FindingKind,
    pub title: String,
    /// What it is, where in the code, and why it matters.
    pub details: String,
    /// Other work needs to know it now, so it starts a turn of the planner.
    #[serde(default)]
    pub is_urgent: bool,
}

/// A finding of the kind [`FindingKind::Documentation`], as the result of the work shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suggestion {
    /// The document and the topic.
    pub title: String,
    /// What it should say and why. Markdown.
    pub details: String,
}

impl FindingReport {
    /// Puts the title into one line, and refuses empty and far too long texts. The worker reads
    /// the error. A suggestion for the documentation is never urgent.
    pub fn checked(self) -> Result<Self, String> {
        let (title, details) = (clean(&self.title), self.details.trim().to_owned());
        check("the title", &title, MAX_FINDING_TITLE)?;
        check("details", &details, MAX_DETAILS)?;
        Ok(Self {
            title,
            details,
            is_urgent: self.is_urgent && self.kind != FindingKind::Documentation,
            ..self
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_far_too_long_texts_are_refused() {
        let report = |title: &str, details: &str| FindingReport {
            kind: FindingKind::Problem,
            title: title.into(),
            details: details.into(),
            is_urgent: false,
        };
        let checked = report(" A\nb ", "One\n\nTwo\n").checked().unwrap();
        assert_eq!(checked, report("A b", "One\n\nTwo"));
        let (long_title, long) = ("é".repeat(101), "é".repeat(2_001));
        for (title, details, expected) in [
            (" ", "x", "the title is empty"),
            ("x", "\n", "details is empty"),
            (&long_title, "x", "the title has 101 characters"),
            ("x", &long, "details has 2001 characters"),
        ] {
            let error = report(title, details).checked().unwrap_err();
            assert!(error.starts_with(expected), "{error}");
        }
    }
}
