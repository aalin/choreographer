//! The parts of a question as every client shows them: who recommends which option, and why.

use crate::assignment::Question;
use crate::recommended::Recommendation;

/// One of the questions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Topic {
    /// Markdown, like all other texts here.
    pub question: String,
    /// A recommendation that is about no single option.
    pub note: Option<Mark>,
    /// What connected agents recommend, as far as it is about no single option.
    pub advice: Vec<Advice>,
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
    /// Which connected agents recommend this. The list does not start here because of them.
    pub advice: Vec<Advice>,
}

/// What a connected agent recommends. It is no [`Mark`], so that no client shows it as something
/// from the worker or the planner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advice {
    /// What its program calls itself. It can be empty.
    pub agent: String,
    /// An answer in the agent's own words.
    pub own: Option<String>,
    /// The reason is about several options, which are marked.
    pub is_about_marked: bool,
    /// Missing if it is somewhere else: at the first question that the agent has an answer to, or
    /// at the approach.
    pub reason: Option<String>,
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
                advice: about_option(&question.from_connected, index + 1, row + 1),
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
            advice: about_part(&question.from_connected, index + 1),
            options: options.collect(),
            multiple: part.multiple,
        }
    });
    topics.collect()
}

/// Whether the reason belongs to a single option, because the agent recommends nothing else.
fn is_about_one(one: &Recommendation) -> bool {
    match &*one.advice.answers {
        [answer] => answer.options.len() == 1 && answer.own.is_empty(),
        _ => false,
    }
}

/// Who recommends this option. Both numbers count from 1.
fn about_option(all: &[Recommendation], part: usize, option: usize) -> Vec<Advice> {
    let named = all.iter().filter(|one| {
        let mut answers = one.advice.answers.iter();
        answers.any(|answer| answer.question == part && answer.options.contains(&option))
    });
    let named = named.map(|one| {
        // The reason for a decision is about the whole approach.
        let has_reason = one.advice.decision.is_none() && is_about_one(one);
        Advice {
            agent: one.agent.clone(),
            own: None,
            is_about_marked: false,
            reason: has_reason.then(|| one.advice.reason.clone()),
        }
    });
    named.collect()
}

/// What is recommended for a part besides its single options.
fn about_part(all: &[Recommendation], part: usize) -> Vec<Advice> {
    let advice = all.iter().filter_map(|one| {
        let answers = &one.advice.answers;
        let answer = answers.iter().find(|answer| answer.question == part)?;
        let own = (!answer.own.is_empty()).then(|| answer.own.clone());
        // The user reads the parts one after the other.
        let is_first = answers.iter().all(|other| other.question >= part);
        let has_reason = is_first && one.advice.decision.is_none() && !is_about_one(one);
        (own.is_some() || has_reason).then(|| Advice {
            agent: one.agent.clone(),
            is_about_marked: own.is_none(),
            own,
            reason: has_reason.then(|| one.advice.reason.clone()),
        })
    });
    advice.collect()
}
