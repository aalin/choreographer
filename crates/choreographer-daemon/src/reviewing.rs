//! Connected agents recommend something about finished work, send it back or approve it, each only
//! if the user permits it. The rules for an approval are in "Permissions of connected agents" in
//! `docs/architecture.md`.

use crate::config::ProjectConfig;
use crate::deciding::{Signature, not_saved, refused, start, with_hint};
use crate::reading::cannot_start;
use crate::server::State;
use crate::store::{Owner, StoredAssignment};
use crate::supervise::Stop;
use crate::{Error, Result, text, worktree};
use choreographer_core::assignment::{AssignmentId, AssignmentState};
use choreographer_core::permission::Permission;
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::ApproachDecision;
use choreographer_core::recommended::Advice;
use choreographer_core::settled::SettledBy;
use std::path::Path;

impl State {
    /// `agent` is the clean name. Returns what the agent is told.
    pub(crate) fn recommend_for_work(
        &mut self,
        project: ProjectId,
        agent: &str,
        id: AssignmentId,
        commit: &str,
        mut advice: Advice,
    ) -> Result<String> {
        let refused = |why: String| Error(format!("nothing was recommended: {why}"));
        self.require_permission(project, Permission::RecommendWorkDecisions)?;
        let work = self.assignment_of(project, id)?;
        self.require_waiting(&work, commit).map_err(refused)?;
        advice.reason = text::clean(&advice.reason).trim().to_owned();
        advice.changes = text::clean(&advice.changes).trim().to_owned();
        advice.check(true, &[]).map_err(refused)?;
        self.store.recommend_for_work(id, commit, agent, &advice)?;
        self.assignment_updated(id)?;
        Ok(format!(
            "Your recommendation about the work of assignment {} is kept for the user, with your \
             name. It settles nothing: the work still waits for a review. If you recommend \
             something else for this version, that replaces this one.",
            id.0
        ))
    }

    /// Approves finished work or sends it back in the name of a connected agent.
    pub(crate) fn decide_work_as_connected(
        &mut self,
        project: ProjectId,
        by: Signature<'_>,
        id: AssignmentId,
        commit: &str,
        decision: ApproachDecision,
        changes: &str,
    ) -> Result<String> {
        // Read before the permission is checked, which then also compares these rules.
        let path = self.store.project(project)?.path;
        let config = self.project_config_now(&path);
        self.require_permission(
            project,
            match decision {
                ApproachDecision::Approve => Permission::ApproveWork,
                ApproachDecision::RequestChanges => Permission::RequestWorkChanges,
            },
        )?;
        let work = self.assignment_of(project, id)?;
        let changes = text::clean(changes);
        let changes = changes.trim();
        let is_approved = decision == ApproachDecision::Approve;
        if is_approved && !changes.is_empty() {
            return Err(refused(
                "an approval cannot have `changes`, because the work is merged at once. Use the \
                 decision request_changes, or leave them out",
            ));
        }
        if !is_approved && changes.is_empty() {
            return Err(refused(
                "say in `changes` what has to be different. The worker does not read the reason",
            ));
        }
        if let Err(why) = self.require_waiting(&work, commit) {
            let decided = self.store.reviewed(id, commit)?;
            let is_repeated = decided.is_some_and(|decided| {
                matches!(&decided.by, SettledBy::Connected { name } if name == by.name)
                    && decided.is_approved == is_approved
                    && decided.changes == changes
            });
            if is_repeated {
                return Ok(format!(
                    "Your decision about this version of assignment {} was already recorded, so \
                     nothing happened again.",
                    id.0
                ));
            }
            return Err(refused(&why));
        }
        if is_approved {
            may_approve(&path, &config?, &work).map_err(|why| refused(&why))?;
            self.store
                .review(id, commit, None, by.into())
                .map_err(not_saved)?;
            let message = format!("{} approved the work", start(by.name));
            self.assignment_changed(id, &message)?;
            self.settled_changed(project)?;
            let told = "The work is approved and is merged now. If it does not fit other merged \
                        work, its worker adapts it, and it is reviewed again.";
            let hint = match work.shown.pause {
                Some(_) => Some("The work is paused, and goes on after it is resumed."),
                None => cannot_start(self.view(&self.store.project(project)?)?.state),
            };
            return Ok(with_hint(told.into(), hint));
        }

        let most = self.global.config.max_change_requests;
        let before = self.store.connected_requests(id)?.len();
        if before >= most {
            return Err(refused(&format!(
                "connected agents may send the same work back at most {most} times in a row. This \
                 counts those of all agents. More are possible after the user has decided about \
                 this work. Leave it to the user, and tell them what you would change"
            )));
        }
        self.store
            .review(id, commit, Some(changes), by.into())
            .map_err(not_saved)?;
        self.stop_check(id);
        let mut message = format!("{} requested changes", start(by.name));
        if before + 1 == most {
            message += ". Connected agents cannot send this work back again before you decide";
        }
        self.assignment_changed(id, &message)?;
        self.settled_changed(project)?;
        let told = "The work goes back to its worker, who is told that this is from you, and not \
                    from the user. It hands in a new version, which has to be reviewed again. \
                    wait_for_events tells you with finished when that happens.";
        Ok(with_hint(told.into(), self.why_work_waits(project, id)?))
    }

    /// Work that goes back to its worker need not be compared with the merged work any more.
    pub(crate) fn stop_check(&mut self, id: AssignmentId) {
        if let Some(active) = self.runs.get_mut(&Owner::Assignment(id)) {
            active.stop.get_or_insert(Stop::Interrupt);
        }
    }

    /// Fails with the reason if this is not the version that waits for a review now.
    fn require_waiting(
        &self,
        work: &StoredAssignment,
        commit: &str,
    ) -> std::result::Result<(), String> {
        let id = work.shown.id;
        let newest = work.commit.as_deref().unwrap_or_default();
        let waits = work.shown.state == AssignmentState::InReview;
        if waits && commit == newest {
            return Ok(());
        }
        if waits {
            let is_short = !commit.is_empty() && newest.starts_with(commit);
            return Err(match is_short {
                true => "`commit` has to be the whole commit, as read_changes shows it".into(),
                false => format!(
                    "this is not the version that waits for a review. That is commit {newest} \
                     now. Read it with read_changes before you decide about it"
                ),
            });
        }
        let decided = self.store.reviewed(id, commit);
        if let Some(decided) = decided.map_err(|error| error.0)? {
            let what = match decided.is_approved {
                true => "was already approved by",
                false => "was already sent back by",
            };
            return Err(format!(
                "this version {what} {}. The first decision counts",
                decided.by
            ));
        }
        let why = match work.shown.state {
            AssignmentState::Reviewing => "a reviewer of Choreographer looks at it now",
            AssignmentState::Approved => "it is approved and is being merged",
            AssignmentState::Done => "it is done",
            AssignmentState::Cancelled => "it was cancelled",
            AssignmentState::Failed => "it has failed",
            AssignmentState::NeedsInput => "its worker waits for an answer",
            AssignmentState::Queued | AssignmentState::Running | AssignmentState::InReview => {
                "its worker has not finished it yet"
            }
        };
        Err(format!(
            "the work of assignment {} does not wait for a review, because {why}",
            id.0
        ))
    }
}

/// Fails with the reason if only the user may approve this version.
fn may_approve(
    project: &Path,
    config: &ProjectConfig,
    work: &StoredAssignment,
) -> std::result::Result<(), String> {
    const USER: &str = "Leave the approval to the user";
    let commands = &config.checks.commands;
    if commands.is_empty() {
        return Err(format!(
            "this project has no commands in [checks], and connected agents can only approve work \
             that was checked. {USER}"
        ));
    }
    for command in commands {
        let mut results = work.checks.iter().filter(|check| check.command == *command);
        let name = text::clean(command);
        match results.next() {
            None => {
                return Err(format!(
                    "the check `{name}` did not run for this version, for example because it was \
                     added later. {USER}"
                ));
            }
            Some(first) if !first.passed || results.any(|check| !check.passed) => {
                return Err(format!(
                    "the check `{name}` failed for this version. Read its output with \
                     read_checks. {USER}, or request changes"
                ));
            }
            Some(_) => {}
        }
    }
    if let Some(compared) = &work.compared {
        if let Some(misfit) = compared.misfit() {
            return Err(format!(
                "it does not fit the work that was merged since: {misfit}. {USER}, or request \
                 changes"
            ));
        }
        let checks = compared.checks.iter().flatten();
        if let Some(failed) = checks.into_iter().find(|check| !check.passed) {
            let name = text::clean(&failed.command);
            return Err(format!(
                "the check `{name}` failed together with the work that was merged since. {USER}, \
                 or request changes"
            ));
        }
    }
    let (Some(base), Some(commit)) = (&work.base, &work.commit) else {
        return Err("this work has no changes".into());
    };
    let files = worktree::changed_files(project, base, commit).map_err(|error| error.0)?;
    if config.review.needs_human(&files) {
        return Err(format!(
            "[review] in choreographer.toml says that the user reviews this work, because of \
             always_human or human_paths. {USER}"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
