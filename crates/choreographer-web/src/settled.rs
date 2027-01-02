//! What connected agents recommended and decided, as the page shows it. The words are those of the
//! TUI: a name that nobody has verified never stands alone, and where nobody is recorded, nothing
//! is said.

use crate::daemon;
use crate::markdown;
use crate::messages::{
    Advice, AnsweredBy, Block, DecidedApproach, Decision, ReviewedBy, SentBack, SettledApproach,
    ToPage, WorkAdvice,
};
use choreographer_client::{Client, Paths};
use choreographer_core::approach::{Approach, ApproachState};
use choreographer_core::assignment::Assignment;
use choreographer_core::protocol::{ChatMessage, Command, Reply};
use choreographer_core::recommended::{self, Recommendation};
use choreographer_core::settled::{Settled, SettledBy, SettledId, SettledPage, Subject};
use choreographer_core::topic;
use choreographer_texts::web as texts;
use std::path::PathBuf;

/// How many of the earlier decisions a review shows.
const EARLIER: usize = 3;
/// What is longer is closed at first. This is about five lines on a phone.
const SHORT: usize = 200;
const SHORT_LINES: usize = 5;

/// What a live connection says about the decisions of a project. The list itself is only read on
/// request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decisions {
    pub unread: usize,
    /// There are some, also if the user has read all of them.
    pub has_any: bool,
    /// Changes with every event, because the number can stay the same.
    pub mark: u32,
}

impl Decisions {
    pub fn new(unread: usize) -> Self {
        Self {
            unread,
            has_any: unread > 0,
            mark: 0,
        }
    }

    pub fn change(&mut self, unread: usize) {
        self.unread = unread;
        self.has_any = true;
        self.mark = self.mark.wrapping_add(1);
    }
}

/// Such as "Codex, a connected agent". Also the architect, if the user left it to the architect.
/// Nothing if somebody else decided, or if that is not known.
pub fn connected(by: Option<&SettledBy>) -> Option<String> {
    match by {
        Some(SettledBy::Connected { name }) if name.is_empty() => Some("a connected agent".into()),
        Some(SettledBy::Connected { name }) => Some(format!("{name}, a connected agent")),
        Some(SettledBy::Architect { .. }) => Some("the architect".into()),
        Some(SettledBy::User | SettledBy::Planner) | None => None,
    }
}

/// The same for the start of a sentence that goes on, such as "Codex, a connected agent,".
fn subject(name: &str) -> String {
    match name {
        "" => "A connected agent".into(),
        name => format!("{name}, a connected agent,"),
    }
}

/// The same without anything after it, for a title.
fn named(by: &SettledBy) -> Option<String> {
    match by {
        SettledBy::Connected { name } if name.is_empty() => Some("A connected agent".into()),
        by => connected(Some(by)),
    }
}

/// Which connected agent wrote this in an idea by itself, and about which draft, such as "Codex, a
/// connected agent, on draft revision 2".
pub fn adviser(message: &ChatMessage) -> Option<String> {
    let who = named(&message.adviser()?)?;
    Some(match message.revision {
        Some(revision) => format!("{who}, on draft revision {revision}"),
        None => who,
    })
}

/// Such as "Answered by Codex, a connected agent".
pub fn answered(by: Option<&SettledBy>) -> Option<String> {
    connected(by).map(|who| format!("Answered by {who}"))
}

/// What an agent recommends for an option, or for a question as a whole.
pub fn advice(advice: &topic::Advice) -> Advice {
    let what = match (&advice.own, &advice.reason) {
        (None, _) if advice.is_about_marked => " what is marked",
        (None, None) => " this",
        _ => "",
    };
    Advice {
        who: format!("{} recommends{what}", subject(&advice.agent)),
        what: parse(advice.own.as_deref()),
        reason: parse(advice.reason.as_deref()),
    }
}

/// What an agent recommends for a whole approach or finished work.
pub fn about_whole(one: &Recommendation) -> Advice {
    let who = subject(&one.agent);
    let (what, changes) = match one.advice.decision {
        Some(recommended::Decision::RequestChanges) => {
            ("to request changes", Some(&*one.advice.changes))
        }
        Some(recommended::Decision::Approve) | None => ("to approve this", None),
    };
    Advice {
        who: format!("{who} recommends {what}"),
        what: parse(changes),
        reason: markdown::parse(&one.advice.reason),
    }
}

/// What agents recommend about the newest version of finished work. Nothing about older ones.
pub fn about_work(work: &Assignment) -> Vec<WorkAdvice> {
    let current = work.work_advice.iter().filter(|one| one.is_current);
    let advice = current.map(|one| WorkAdvice {
        commit: one.commit.clone(),
        advice: about_whole(&one.recommendation),
    });
    advice.collect()
}

/// What agents asked for when they last sent this work back.
pub fn sent_back(work: &Assignment) -> Vec<SentBack> {
    let decisions = work.work_decisions.iter().rev();
    let all = decisions.filter_map(|one| match &one.by {
        SettledBy::Connected { name } if !one.is_approved => Some(SentBack {
            words: format!("{} sent this work back before", subject(name)),
            changes: markdown::parse(&one.changes),
            is_long: one.changes.chars().count() > SHORT
                || one.changes.lines().count() > SHORT_LINES,
        }),
        _ => None,
    });
    all.take(EARLIER).collect()
}

/// What agents decided about this finished work.
pub fn reviewed(work: &Assignment) -> Vec<ReviewedBy> {
    let all = work.work_decisions.iter().filter_map(|one| {
        let what = if one.is_approved {
            "Approved"
        } else {
            "Sent back"
        };
        Some(ReviewedBy {
            words: format!("{what} by {}", connected(Some(&one.by))?),
            at: one.at,
            changes: markdown::parse(&one.changes),
            reason: markdown::parse(&one.reason),
        })
    });
    all.collect()
}

/// What a connected agent decided about an approach, such as "Codex, a connected agent, approved
/// this approach."
fn words(approach: &Approach) -> Option<String> {
    let Some(SettledBy::Connected { name }) = &approach.settled_by else {
        return None;
    };
    let who = subject(name);
    match approach.state {
        ApproachState::Waiting => None,
        ApproachState::Approved => Some(format!("{who} approved this approach.")),
        ApproachState::Commented => Some(format!(
            "{who} commented on this version. The worker writes a new one."
        )),
    }
}

/// For a page that shows this approach at that moment.
pub fn decided(work: &Assignment) -> Option<DecidedApproach> {
    let approach = work.approach.as_ref()?;
    Some(DecidedApproach {
        work: work.id,
        version: approach.version,
        words: words(approach)?,
    })
}

/// The approach of this work, if a connected agent decided about its newest version.
pub fn approach(work: &Assignment) -> Option<SettledApproach> {
    let approach = work.approach.as_ref()?;
    Some(SettledApproach {
        version: approach.version,
        words: words(approach)?,
        text: markdown::parse(&approach.text),
        comment: markdown::parse(&approach.comment),
        answers: markdown::parse(&approach.answers),
    })
}

/// The questions of the worker that connected agents or the architect answered, oldest first.
pub fn answers(work: &Assignment) -> Vec<AnsweredBy> {
    let all = work.answered.iter().filter_map(|one| {
        Some(AnsweredBy {
            words: answered(Some(&one.by))?,
            at: one.at,
            question: markdown::parse(&one.question),
            answer: markdown::parse(&one.answer),
            reason: markdown::parse(&one.reason),
        })
    });
    all.collect()
}

/// Whether there are decisions, which nobody says if the user has read all of them. This has a
/// connection of its own, because the events on the other one must wait meanwhile.
pub fn has_any(paths: &Paths, path: PathBuf) -> Result<bool, ToPage> {
    let page = read(&mut daemon::connect(paths)?, path, None)?;
    Ok(!page.entries.is_empty())
}

/// The newest decisions, or those before this one.
pub fn read(
    client: &mut Client,
    path: PathBuf,
    before: Option<SettledId>,
) -> Result<SettledPage, ToPage> {
    match daemon::request(client, Command::ListSettled { path, before })? {
        Reply::Settled(page) => Ok(*page),
        _ => Err(daemon::unexpected()),
    }
}

pub fn list(page: &SettledPage) -> ToPage {
    ToPage::Settled {
        entries: page.entries.iter().map(entry).collect(),
        has_more: page.has_more,
    }
}

fn entry(one: &Settled) -> Decision {
    let (tasks, about) = match &one.subject {
        Subject::WorkerQuestion { work, .. }
        | Subject::Approach { work, .. }
        | Subject::FinishedWork { work, .. } => (work.tasks.clone(), work.title.clone()),
        Subject::PlannerQuestion { .. } => (Vec::new(), texts::decisions::OF_PLANNER.into()),
        Subject::IdeaQuestion { title, .. } => (Vec::new(), format!("Idea: {title}")),
    };
    let idea = match &one.subject {
        Subject::IdeaQuestion { idea, .. } => Some(*idea),
        _ => None,
    };
    let (decided, comment, changes) = match &one.subject {
        Subject::Approach {
            version,
            is_approved,
            comment,
            ..
        } => {
            let what = match is_approved {
                true => "Approved the approach",
                false => "Asked for changes of the approach",
            };
            (Some(format!("{what}, version {version}")), &**comment, "")
        }
        Subject::FinishedWork {
            is_approved,
            changes,
            ..
        } => {
            let what = match is_approved {
                true => texts::decisions::APPROVED_WORK,
                false => texts::decisions::ASKED_FOR_CHANGES,
            };
            (Some(what.into()), "", &**changes)
        }
        _ => (None, "", ""),
    };
    Decision {
        id: one.id.0,
        who: named(&one.by).unwrap_or_default(),
        at: one.at,
        tasks,
        idea,
        about,
        decided,
        comment: markdown::parse(comment),
        changes: markdown::parse(changes),
        question: markdown::parse(&one.question()),
        answer: markdown::parse(&one.answer()),
        has_several: one.parts.len() > 1,
        reason: markdown::parse(&one.reason),
        is_read: one.is_read,
    }
}

fn parse(text: Option<&str>) -> Vec<Block> {
    markdown::parse(text.unwrap_or_default())
}

#[cfg(test)]
mod tests;
