//! Decisions about proposals, and those about proposals and questions that the user left to the
//! architect.
//!
//! The architect decides only what was handed over, and only in the run for it. `architect.rs` has
//! the runs, `store/handed_over.rs` the storage.

use crate::deciding::not_saved;
use crate::idea::settled;
use crate::reading;
use crate::server::State;
use crate::store::{About, Asked, By, DecidedBy, HandOver, Handed, Owner, Store, Talk, numbered};
use crate::supervise::Stop;
use crate::{Error, Result, text};
use choreographer_core::asked::{AskedId, AskedState, Origin};
use choreographer_core::assignment::Respondent;
use choreographer_core::graph::{Proposal, ProposalId};
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::{
    Event, ProposalCall, ProposalDecision, QuestionCall, QuestionDecision,
};
use choreographer_core::question;
use choreographer_core::to_architect;
use serde_json::json;

const RECORDED: &str =
    "Your decision is recorded, and the user sees your reason. End your turn now.";

impl State {
    /// Applies a proposal, for the user or for the architect in their place.
    pub(crate) fn accept_proposal(
        &mut self,
        proposal: ProposalId,
        revision: i64,
        by: DecidedBy<'_>,
    ) -> Result<()> {
        let (project, revision) = self.store.accept(proposal, revision, by)?;
        let now = format!("The graph is now at revision {revision}.");
        self.proposal_decided(project, proposal, "accepted", &now, by)
    }

    /// Rejects a proposal. The comment for the planner may be empty.
    pub(crate) fn reject_proposal(
        &mut self,
        proposal: ProposalId,
        comment: &str,
        by: DecidedBy<'_>,
    ) -> Result<()> {
        let project = self.store.reject(proposal, comment, by)?;
        let whose = match by {
            DecidedBy::User => "Their",
            DecidedBy::Architect { .. } => "Its",
        };
        let comment = match comment {
            "" => "They gave no reason.".into(),
            comment => format!("{whose} comment: {comment}"),
        };
        self.proposal_decided(project, proposal, "rejected", &comment, by)
    }

    /// Tells everybody about a decision. `did` is what happened, and `more` a sentence about it.
    fn proposal_decided(
        &mut self,
        project: ProjectId,
        proposal: ProposalId,
        did: &str,
        more: &str,
        by: DecidedBy<'_>,
    ) -> Result<()> {
        let what = format!("{did} proposal {}", proposal.0);
        match by {
            DecidedBy::User => {
                // What the architect says about it now is late.
                self.stop_taken_back()?;
                self.log(project, &format!("You {what}"))?;
                self.tell_planner(project, &format!("The user {what}. {more}"))?;
            }
            DecidedBy::Architect { reason } => {
                let log = format!("The architect {what}, because you left the decision to it");
                self.log(project, &log)?;
                let text = format!(
                    "The architect {what}, because the user left the decision to it. {more}\n\n\
                     Its reason: {reason}"
                );
                match self.store.planner(project)? {
                    Some(_) => self.tell_planner(project, &text)?,
                    // The user reads it also without a planner.
                    None => self.note_in(project, Talk::Planner(project), &text)?,
                }
            }
        }
        self.plan_changed(project)
    }

    /// Adds a message for the user, which does not wake the agent of the conversation.
    fn note_in(&mut self, project: ProjectId, talk: Talk, text: &str) -> Result<()> {
        let message = self.store.note_in(project, talk, text)?;
        match talk {
            Talk::Planner(_) => self.publish(project, Event::Chat { message }),
            Talk::Idea(idea) => {
                self.publish(project, Event::IdeaMessage { idea, message });
                self.idea_changed(project, idea)?;
            }
        }
        Ok(())
    }

    /// Ends the hand-overs for which nothing is left to decide, and stops their runs. Call it after
    /// a proposal or a question was decided by somebody else, or has disappeared.
    pub(crate) fn stop_taken_back(&mut self) -> Result<()> {
        self.store.end_gone_hand_overs()?;
        for active in self.runs.values_mut() {
            if let Some(handed) = active.hand_over
                && self.store.is_taken_back(handed.id)?
            {
                // The next reconciliation ends the process.
                active.stop = Some(Stop::Cancel);
            }
        }
        Ok(())
    }

    /// Leaves the decision about a proposal to the architect. The caller has to reconcile, which
    /// starts it.
    pub(crate) fn hand_to_architect(&mut self, proposal: ProposalId, revision: i64) -> Result<()> {
        let project = self.store.project_of_proposal(proposal)?;
        if self.architect_agent(project)?.is_none() {
            return Err(Error(to_architect::NOT_SET_UP.into()));
        }
        self.store.hand_over(proposal, revision)?;
        let number = proposal.0;
        self.log(
            project,
            &format!("You left the decision about proposal {number} to the architect"),
        )?;
        let text = format!("The user left the decision about proposal {number} to the architect.");
        self.note_in(project, Talk::Planner(project), &text)?;
        self.plan_changed(project)
    }

    /// The same for a question that waits for the user.
    pub(crate) fn hand_question_to_architect(
        &mut self,
        project: ProjectId,
        id: AskedId,
    ) -> Result<()> {
        if self.architect_agent(project)?.is_none() {
            return Err(Error(to_architect::NOT_SET_UP.into()));
        }
        if id.origin() == Origin::Approach {
            return Err(Error(
                "only questions and proposals can be left to the architect, and this is an approach"
                    .into(),
            ));
        }
        let asked = self.store.asked_as(project, id)?;
        let asked = asked.filter(|asked| asked.state == AskedState::Open);
        let asked = asked.ok_or_else(|| Error("this question is not open any more".into()))?;
        if asked.waits_for == Respondent::Planner {
            return Err(Error(
                "the planner has this question now. You can leave it to the architect after the \
                 planner has passed it on to you"
                    .into(),
            ));
        }
        let (talk, idea) = match asked.about {
            About::Idea { id, .. } => (Talk::Idea(id), Some(id)),
            About::Work(_) | About::Nothing => (Talk::Planner(project), None),
        };
        self.store.hand_over_question(project, id, idea)?;
        let name = name_of(&asked);
        self.log(project, &format!("You left {name} to the architect"))?;
        let text = format!("The user left {name} to the architect.");
        self.note_in(project, talk, &text)?;
        self.question_updated(project, &asked.about)
    }

    /// Tells the clients about the open questions of this origin again.
    pub(crate) fn question_updated(&mut self, project: ProjectId, about: &About) -> Result<()> {
        match about {
            About::Work(work) => self.assignment_updated(work.assignment)?,
            About::Idea { id: idea, .. } => {
                let idea = *idea;
                let questions = self.store.open_idea_questions(project, idea)?;
                self.publish(project, Event::IdeaQuestionsChanged { idea, questions });
            }
            About::Nothing => {
                let questions = self.store.open_questions(project)?;
                self.publish(project, Event::QuestionsChanged { questions });
            }
        }
        Ok(())
    }

    /// The hand-over that this run of the architect is for. Fails if it is about something else, or
    /// if somebody has decided meanwhile.
    fn handed_to(&self, owner: Owner, what: Handed) -> Result<HandOver> {
        let active = self.runs.get(&owner);
        let active = active.ok_or_else(|| Error("this run has ended".into()))?;
        let Some(handed) = active.hand_over else {
            return Err(Error(
                "the user has not left a decision to you, so you only give advice. Write it as your \
                 message"
                    .into(),
            ));
        };
        if what != handed.what {
            return Err(Error(format!(
                "the user has left only {} to you now. Nothing was decided",
                handed.what
            )));
        }
        if active.stop.is_some() || !self.store.is_open_hand_over(handed.id)? {
            return Err(Error(format!(
                "the decision about {what} is not yours any more, so nothing was changed. End your \
                 turn now"
            )));
        }
        Ok(handed)
    }

    /// Does what the architect decided. It may do that only in a run for a proposal that the user
    /// left to it, only about this one, and only until the user decides.
    pub(crate) fn decide_proposal(&mut self, owner: Owner, call: &ProposalCall) -> Result<String> {
        let handed = self.handed_to(owner, Handed::Proposal(call.proposal))?;
        let (project, number) = (handed.project, call.proposal.0);
        let reason = text::clean(&call.reason);
        let comment = text::clean(&call.comment);
        let (reason, comment) = (reason.trim(), comment.trim());
        if reason.is_empty() {
            return Err(Error("give the reason".into()));
        }
        if self.store.graph(project)?.0 != call.revision {
            return Err(Error(format!(
                "the graph is not at revision {}, so nothing was decided. Read the plan again with \
                 read_plan, check whether your decision still fits, and decide with its revision",
                call.revision
            )));
        }
        let by = DecidedBy::Architect { reason };
        match call.decision {
            ProposalDecision::Accept => self.accept_proposal(call.proposal, call.revision, by)?,
            ProposalDecision::Reject if comment.is_empty() => {
                return Err(Error(
                    "say in comment what the planner should do differently".into(),
                ));
            }
            ProposalDecision::Reject => self.reject_proposal(call.proposal, comment, by)?,
            ProposalDecision::LeaveToUser => {
                self.store.leave_to_user(handed.id, reason)?;
                self.log(
                    project,
                    &format!("The architect left the decision about proposal {number} to you"),
                )?;
                self.note_in(
                    project,
                    handed.talk,
                    &format!(
                        "The architect left the decision about proposal {number} to the user. Its \
                         advice: {reason}"
                    ),
                )?;
                self.plan_changed(project)?;
            }
        }
        Ok(RECORDED.into())
    }

    /// The same for a question.
    pub(crate) fn decide_question(&mut self, owner: Owner, call: &QuestionCall) -> Result<String> {
        let handed = self.handed_to(owner, Handed::Question(call.question))?;
        let (project, talk) = (handed.project, handed.talk);
        let reason = text::clean(&call.reason);
        let reason = reason.trim();
        if reason.is_empty() {
            return Err(Error("give the reason".into()));
        }
        let asked = self.store.asked_as(project, call.question)?;
        let asked = asked.ok_or_else(|| Error("there is no such question".into()))?;
        let name = name_of(&asked);
        match call.decision {
            QuestionDecision::Answer => {
                let by = By::Architect { reason };
                self.settle_question(project, &asked, &call.answers, by, "The architect answered")
                    .map_err(not_saved)?;
                let mut text =
                    format!("The architect answered {name}, because the user left it to it.");
                if let About::Work(_) = asked.about {
                    // The others have the answer in the same conversation.
                    let answer = question::write(&asked.parts, &call.answers).map_err(Error)?;
                    text += &format!("\n\nIts answer: {}", text::clean(&answer));
                }
                self.log(
                    project,
                    &format!("The architect answered {name}, because you left it to it"),
                )?;
                self.note_in(project, talk, &format!("{text}\n\nIts reason: {reason}"))?;
            }
            QuestionDecision::LeaveToUser if !call.answers.is_empty() => {
                return Err(Error(
                    "nothing was saved: you leave the question to the user, so leave out the \
                     answers. Say in the reason what you would answer"
                        .into(),
                ));
            }
            QuestionDecision::LeaveToUser => {
                self.store.leave_to_user(handed.id, reason)?;
                self.log(project, &format!("The architect left {name} to you"))?;
                let text = format!("The architect left {name} to the user. Its advice: {reason}");
                self.note_in(project, talk, &text)?;
                self.question_updated(project, &asked.about)?;
            }
        }
        Ok(RECORDED.into())
    }

    /// Gives a decision back to the user, because the architect did not decide. Nothing happens if
    /// somebody has decided.
    pub(crate) fn hand_over_failed(&mut self, handed: &HandOver, why: &str) -> Result<()> {
        let project = handed.project;
        let sentence = failed(why);
        if !self.store.hand_over_failed(handed.id, &sentence)? {
            return Ok(());
        }
        let text = told(&self.store, handed, &sentence)?;
        self.log(project, &text)?;
        self.note_in(project, handed.talk, &text)?;
        match handed.what {
            Handed::Proposal(_) => self.plan_changed(project),
            Handed::Question(id) => match self.store.asked_as(project, id)? {
                Some(asked) => self.question_updated(project, &asked.about),
                None => Ok(()),
            },
        }
    }

    /// What the architect is asked in a run that decides.
    pub(crate) fn decision_prompt(&mut self, handed: &HandOver) -> Result<String> {
        let project = handed.project;
        match handed.what {
            Handed::Proposal(id) => {
                let mut open = self.store.proposals(project)?.into_iter();
                let proposal = open.find(|one| one.id == id);
                let proposal = proposal
                    .ok_or_else(|| Error("the proposal of a hand-over is not open".into()))?;
                Ok(prompt(&proposal))
            }
            Handed::Question(id) => {
                let asked = self.store.asked_as(project, id)?;
                let asked = asked
                    .ok_or_else(|| Error("the question of a hand-over does not exist".into()))?;
                let about = match &asked.about {
                    About::Work(work) if work.tasks.is_empty() => {
                        "It is about work that belongs to no task of the plan.".into()
                    }
                    About::Work(work) => format!(
                        "It is about the work on {}. Read its specification and the state of the \
                         work with read_task.",
                        numbered(&work.tasks)
                    ),
                    About::Nothing => "The planner asked it in its conversation with the user, of \
                                       which you see nothing. Read the plan with read_plan."
                        .into(),
                    About::Idea { id: idea, title } => {
                        let known = settled(&self.store.idea(project, *idea)?, false);
                        let known = known.map_or_else(String::new, |known| format!("\n\n{known}"));
                        format!(
                            "It is about the idea {title:?}, which an agent discusses with the \
                             user.{known}"
                        )
                    }
                };
                Ok(question_prompt(&asked, &about))
            }
        }
    }
}

/// The same after a crash of the daemon, when no client is connected.
pub(crate) fn recover(store: &mut Store, handed: &HandOver, why: &str) -> Result<()> {
    // The crash can have been in the moment in which the question disappeared.
    store.end_gone_hand_overs()?;
    let sentence = failed(why);
    if store.hand_over_failed(handed.id, &sentence)? {
        let text = told(store, handed, &sentence)?;
        store.log(handed.project, &text)?;
        store.note_in(handed.project, handed.talk, &text)?;
    }
    Ok(())
}

/// A question as a part of a sentence for the user. Numbers would say nothing, because the clients
/// do not show them.
fn name_of(asked: &Asked) -> String {
    let title = question::title(&asked.parts);
    match &asked.about {
        About::Work(work) if work.tasks.is_empty() => {
            format!("the question \"{title}\" of a worker")
        }
        About::Work(work) => format!(
            "the question \"{title}\" of the worker on {}",
            numbered(&work.tasks)
        ),
        About::Nothing => format!("the planner's question \"{title}\""),
        About::Idea { title: idea, .. } => {
            format!("the question \"{title}\" about the idea \"{idea}\"")
        }
    }
}

fn failed(why: &str) -> String {
    let why = why.trim().trim_end_matches('.');
    format!("The architect did not decide: {why}.")
}

fn told(store: &Store, handed: &HandOver, sentence: &str) -> Result<String> {
    let name = match handed.what {
        Handed::Proposal(id) => format!("Proposal {}", id.0),
        Handed::Question(id) => {
            let asked = store.asked_as(handed.project, id)?;
            let name = asked.map_or("the question".into(), |asked| name_of(&asked));
            name.replacen("the", "The", 1)
        }
    };
    Ok(format!("{name} waits for the user again. {sentence}"))
}

/// What the architect is asked. `revision` in the proposal is that of the newest graph.
fn prompt(proposal: &Proposal) -> String {
    let (number, revision) = (proposal.id.0, proposal.revision);
    let edits = json!(proposal.edits);
    let mut parts = vec![format!(
        "The user leaves the decision about proposal {number} to you. You decide in their place, \
         and only about this proposal.\n\n{} this change of the plan, which is at revision \
         {revision} now. The reason:\n\n{}",
        proposal.author.proposes(),
        proposal.reason
    )];
    if !proposal.causes.is_empty() {
        parts.push(format!("Because of:\n\n{}", json!(proposal.causes)));
    }
    parts.push(format!("The edits:\n\n{edits}"));
    if let Err(why) = &proposal.result {
        parts.push(format!(
            "The change does not fit the plan any more, so it cannot be accepted: {why}"
        ));
    }
    parts.push(format!(
        "Check it against the code and the plan. Then call decide_proposal with proposal \
         {number}, the revision of the plan that you looked at, and one of these decisions:\n\
         - accept: the change is applied as it is.\n\
         - reject: nothing is applied. In comment, tell the planner what to do differently.\n\
         - leave_to_user: the user decides, for example because it is a question of taste or of \
         scope, or because you are not sure. Your reason is then your advice.\n\n\
         Always give the reason, which the user reads. End your turn after the call. Without it, \
         nothing is decided, and the proposal goes back to the user."
    ));
    parts.join("\n\n")
}

/// The same for a question. `about` says what it belongs to.
fn question_prompt(asked: &Asked, about: &str) -> String {
    let id = asked.id;
    let entry = reading::entry(asked);
    format!(
        "The user leaves the decision about question {id} to you. You decide in their place, and \
         only about this question.\n\n{entry}\n\n{about}\n\n\
         Check the question against the code, the documentation and the plan. Then call \
         decide_question with question {id} and one of these decisions:\n\
         - answer: one entry in answers for each part, with the numbers of options or your own \
         words. Whoever asked goes on with it, as with an answer of the user.\n\
         - leave_to_user: the user decides, for example because it is a question of taste or of \
         scope, or because you are not sure. Your reason is then your advice. Leave out answers.\n\n\
         {PERMISSIONS}\n\n\
         Always give the reason, which the user and the one who asked read. End your turn after the \
         call. Without it, nothing is decided, and the question goes back to the user."
    )
}

const PERMISSIONS: &str = "You can grant no permission. If the question asks for one, such as for \
    an action that was denied, or for anything that only the user can allow, always leave it to the \
    user, and do not suggest a way around the denial.";
