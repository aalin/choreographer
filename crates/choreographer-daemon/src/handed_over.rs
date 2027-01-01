//! Decisions about proposals: those of the user, and those that the user left to the architect.
//!
//! The architect decides only what was handed over, and only in the run for it. `architect.rs` has
//! the runs, `store/handed_over.rs` the storage.

use crate::server::State;
use crate::store::{DecidedBy, HandOver, Owner, Store, Talk};
use crate::supervise::Stop;
use crate::{Error, Result, text};
use choreographer_core::graph::{Proposal, ProposalId};
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::{Event, ProposalCall, ProposalDecision};
use choreographer_core::to_architect;
use serde_json::json;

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
                let owner = Owner::Architect(Talk::Planner(project));
                if let Some(active) = self.runs.get_mut(&owner)
                    && active.hand_over.is_some_and(|one| one.proposal == proposal)
                {
                    active.stop = Some(Stop::Cancel);
                }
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
                    None => self.note(project, &text)?,
                }
            }
        }
        self.plan_changed(project)
    }

    /// Adds a message for the user, which does not wake the planner.
    fn note(&mut self, project: ProjectId, text: &str) -> Result<()> {
        let message = self.store.note(project, text)?;
        self.publish(project, Event::Chat { message });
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
        self.note(project, &text)?;
        self.plan_changed(project)
    }

    /// Does what the architect decided. It may do that only in a run for a proposal that the user
    /// left to it, only about this one, and only until the user decides.
    pub(crate) fn decide_proposal(&mut self, owner: Owner, call: &ProposalCall) -> Result<String> {
        let active = self.runs.get(&owner);
        let active = active.ok_or_else(|| Error("this run has ended".into()))?;
        let Some(handed) = active.hand_over else {
            return Err(Error(
                "the user has not left a decision to you, so you only give advice. Write it as your \
                 message"
                    .into(),
            ));
        };
        let (project, number) = (handed.project, handed.proposal.0);
        if call.proposal != handed.proposal {
            return Err(Error(format!(
                "the user has left only proposal {number} to you now. Nothing was decided"
            )));
        }
        if active.stop.is_some() || !self.store.is_open_hand_over(handed.id)? {
            return Err(Error(format!(
                "the decision about proposal {number} is not yours any more, so nothing was \
                 changed. End your turn now"
            )));
        }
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
                self.note(
                    project,
                    &format!(
                        "The architect left the decision about proposal {number} to the user. Its \
                         advice: {reason}"
                    ),
                )?;
                self.plan_changed(project)?;
            }
        }
        Ok("Your decision is recorded, and the user sees your reason. End your turn now.".into())
    }

    /// Gives a proposal back to the user, because the architect did not decide. Nothing happens if
    /// somebody has decided.
    pub(crate) fn hand_over_failed(&mut self, handed: &HandOver, why: &str) -> Result<()> {
        let sentence = failed(why);
        if !self.store.hand_over_failed(handed.id, &sentence)? {
            return Ok(());
        }
        let text = told(handed, &sentence);
        self.log(handed.project, &text)?;
        self.note(handed.project, &text)?;
        self.plan_changed(handed.project)
    }
}

/// The same after a crash of the daemon, when no client is connected.
pub(crate) fn recover(store: &mut Store, handed: &HandOver, why: &str) -> Result<()> {
    let sentence = failed(why);
    if store.hand_over_failed(handed.id, &sentence)? {
        let text = told(handed, &sentence);
        store.log(handed.project, &text)?;
        store.note(handed.project, &text)?;
    }
    Ok(())
}

fn failed(why: &str) -> String {
    let why = why.trim().trim_end_matches('.');
    format!("The architect did not decide: {why}.")
}

fn told(handed: &HandOver, sentence: &str) -> String {
    let number = handed.proposal.0;
    format!("Proposal {number} waits for the user again. {sentence}")
}

/// What the architect is asked. `revision` in the proposal is that of the newest graph.
pub(crate) fn prompt(proposal: &Proposal) -> String {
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
