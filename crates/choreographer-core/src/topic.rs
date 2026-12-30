//! The parts of a question as every client shows them: who recommends which option, and why.

use crate::assignment::Question;

/// One of the questions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Topic {
    /// Markdown, like all other texts here.
    pub question: String,
    /// A recommendation that is about no single option.
    pub note: Option<Mark>,
    pub options: Vec<Item>,
    /// Several options can be chosen together.
    pub multiple: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Item {
    pub title: String,
    pub explanation: Option<String>,
    /// Who recommends this, and why. The list of the TUI starts at the first option with the most
    /// weight.
    pub marks: Vec<Mark>,
}

/// A recommendation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub by: Adviser,
    pub reason: Option<String>,
    /// The mark with the highest weight is where the list starts.
    pub weight: u8,
}

/// Who recommends something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Adviser {
    Planner,
    Worker,
    /// The agent of an idea.
    Agent,
}

impl Adviser {
    /// The start of a sentence, before the reason.
    pub fn recommends(self) -> &'static str {
        match self {
            Self::Planner => "The planner recommends",
            Self::Worker => "The worker recommends",
            Self::Agent => "The agent recommends",
        }
    }
}

/// The parts of a question that `asks` has asked. The recommendation of the planner has more weight,
/// because it has seen the one of the worker.
pub fn topics(asks: Adviser, question: &Question) -> Vec<Topic> {
    let recommendation = question.recommendation.as_deref();
    // With a single option, the words of the planner belong to it.
    let is_about_one = question.recommended.len() == 1 && question.parts.len() == 1;
    let parts = question.parts.iter().enumerate();
    let topics = parts.map(|(index, part)| {
        let options = part.options.iter().enumerate().map(|(row, option)| {
            let mut named = question.recommended.iter();
            let is_named = named.any(|one| (one.question, one.option) == (index + 1, row + 1));
            let reason = recommendation.filter(|_| is_about_one);
            let own = option.recommendation.as_deref();
            let mark = |by, reason: Option<&str>, weight| Mark {
                by,
                reason: reason.map(Into::into),
                weight,
            };
            let mut marks = Vec::new();
            if is_named {
                marks.push(mark(Adviser::Planner, reason, 2));
            }
            if own.is_some() {
                marks.push(mark(asks, own, 1));
            }
            Item {
                title: option.title.clone(),
                explanation: option.explanation.clone(),
                marks,
            }
        });
        // It is about all parts, and the user reads them one after the other.
        let note = recommendation.filter(|_| !is_about_one && index == 0);
        Topic {
            question: part.question.clone(),
            note: note.map(|note| Mark {
                by: Adviser::Planner,
                reason: Some(note.into()),
                weight: 0,
            }),
            options: options.collect(),
            multiple: part.multiple,
        }
    });
    topics.collect()
}
