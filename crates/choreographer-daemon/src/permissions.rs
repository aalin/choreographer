//! What connected agents may do. `choreographer.toml` asks for a permission, and it counts only
//! after the user has confirmed it, see "Permissions of connected agents" in
//! `docs/architecture.md`.

use crate::config::{ProjectConfig, Review};
use crate::server::State;
use crate::store::StoredProject;
use crate::{Error, Result};
use choreographer_core::permission::{Permission, Permissions};
use choreographer_core::project::ProjectId;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use tracing::warn;

/// The section `[mcp]` of `choreographer.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mcp {
    pub answer_worker_questions: bool,
    pub answer_planner_questions: bool,
    pub answer_idea_questions: bool,
    pub approve_approaches: bool,
    pub message_workers: bool,
    pub message_ideas: bool,
    pub retry_and_cancel_work: bool,
    pub recommend_work_decisions: bool,
    pub request_work_changes: bool,
    pub approve_work: bool,
}

impl Mcp {
    fn requests(&self, permission: Permission) -> bool {
        match permission {
            Permission::AnswerWorkerQuestions => self.answer_worker_questions,
            Permission::AnswerPlannerQuestions => self.answer_planner_questions,
            Permission::AnswerIdeaQuestions => self.answer_idea_questions,
            Permission::ApproveApproaches => self.approve_approaches,
            Permission::MessageWorkers => self.message_workers,
            Permission::MessageIdeas => self.message_ideas,
            Permission::RetryAndCancelWork => self.retry_and_cancel_work,
            Permission::RecommendWorkDecisions => self.recommend_work_decisions,
            Permission::RequestWorkChanges => self.request_work_changes,
            Permission::ApproveWork => self.approve_work,
        }
    }

    pub fn requested(&self) -> Vec<Permission> {
        let all = Permission::ALL.into_iter();
        all.filter(|one| self.requests(*one)).collect()
    }
}

/// What limits the approvals of connected agents. It is kept with the confirmation of
/// [`Permission::ApproveWork`], so that nobody can loosen it afterwards without the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Rules {
    always_human: bool,
    human_paths: Vec<String>,
    checks: Vec<String>,
}

impl Rules {
    pub(crate) fn of(config: &ProjectConfig) -> Self {
        let Review {
            always_human,
            human_paths,
        } = config.review.clone();
        Self {
            always_human,
            human_paths,
            checks: config.checks.commands.clone(),
        }
    }

    /// Whether something was reserved for the user or checked before, and is not any more.
    fn are_looser_than(&self, before: &Self) -> bool {
        let is_kept = |path: &String| {
            let mut paths = self.human_paths.iter();
            paths.any(|wider| Path::new(path).starts_with(wider))
        };
        let reviews_less =
            !self.always_human && (before.always_human || !before.human_paths.iter().all(is_kept));
        reviews_less || !before.checks.iter().all(|one| self.checks.contains(one))
    }
}

/// What valid files said since the confirmations were last compared with them. Every read of a file
/// is noted here, so that no part of the daemon sees a change that has no effect.
#[derive(Default)]
pub(crate) struct Noted(RefCell<HashMap<PathBuf, Seen>>);

#[derive(Default)]
struct Seen {
    /// What a file did not ask for.
    withdrawn: BTreeSet<Permission>,
    /// Oldest first.
    rules: Vec<Rules>,
}

impl Noted {
    pub(crate) fn note(&self, project: &Path, mcp: &Mcp, rules: Rules) {
        let all = Permission::ALL.into_iter();
        let missing = all.filter(|one| !mcp.requests(*one));
        let mut known = self.0.borrow_mut();
        let seen = known.entry(project.to_owned()).or_default();
        seen.withdrawn.extend(missing);
        if seen.rules.last() != Some(&rules) {
            seen.rules.push(rules);
        }
    }

    fn take(&self, project: &Path) -> Seen {
        self.0.borrow_mut().remove(project).unwrap_or_default()
    }
}

/// What a file says at this moment.
struct Requests {
    permissions: Vec<Permission>,
    rules: Rules,
}

impl State {
    /// Whether connected agents may do this now: a valid file asks for it, and the user has
    /// confirmed it. Everything that needs a permission asks here.
    pub(crate) fn is_permitted(
        &mut self,
        project: &StoredProject,
        permission: Permission,
    ) -> Result<bool> {
        let requested = self.compare_permissions(project)?;
        let is_requested = requested.is_ok_and(|now| now.permissions.contains(&permission));
        let decided = self.store.permissions(project.id)?;
        Ok(is_requested && decided.contains(&(permission, true)))
    }

    /// Fails if connected agents may not do this now, and tells the agent how the user can allow it.
    pub(crate) fn require_permission(
        &mut self,
        project: ProjectId,
        permission: Permission,
    ) -> Result<()> {
        let project = self.store.project(project)?;
        if self.is_permitted(&project, permission)? {
            return Ok(());
        }
        let name = permission.key();
        let instead = match permission {
            Permission::MessageWorkers | Permission::MessageIdeas => "",
            Permission::RetryAndCancelWork => {
                ". Leave it to the user whether this work is retried or cancelled"
            }
            Permission::RecommendWorkDecisions => {
                ". Leave the review of this work to the user, and say in your own conversation what \
                 you would decide"
            }
            Permission::RequestWorkChanges | Permission::ApproveWork => {
                ". The user reviews this work. Use recommend to say what you would decide, which \
                 needs the permission recommend_work_decisions"
            }
            _ => ". Until then, use recommend to tell the user what you would decide",
        };
        Err(Error(format!(
            "nothing was done, because this needs the permission {name}, which connected agents do \
             not have in this project. Only the user can give it: with `{name} = true` under [mcp] \
             in choreographer.toml, and then by confirming it with E in the TUI. While that file \
             has a mistake, no permission counts{instead}"
        )))
    }

    /// Deletes what the user has decided about permissions that the file no longer asks for, and
    /// about approvals if their rules were loosened. Returns what the file says at this moment, or
    /// what is wrong with it.
    fn compare_permissions(&mut self, project: &StoredProject) -> Result<Result<Requests>> {
        let now = self
            .project_config_now(&project.path)
            .map(|config| Requests {
                permissions: config.mcp.requested(),
                rules: Rules::of(&config),
            });
        let Seen { withdrawn, rules } = self.projects.noted.take(&project.path);
        for (permission, is_confirmed) in self.store.permissions(project.id)? {
            let why = if withdrawn.contains(&permission) {
                "does not ask for it any more"
            } else if permission == Permission::ApproveWork
                && is_confirmed
                && self.are_loosened(project, &rules)?
            {
                "has looser rules in [review] or other commands in [checks] now, so you have to \
                 confirm it again"
            } else {
                continue;
            };
            self.store.forget_permission(project.id, permission)?;
            if is_confirmed {
                let name = permission.name();
                let message = format!(
                    "Connected agents may no longer do this, because choreographer.toml {why}: \
                     {name}"
                );
                self.log(project.id, &message)?;
            }
        }
        Ok(now)
    }

    /// Compares the rules that the user confirmed with all that were read since. Stricter ones
    /// become those to compare with, so that taking them back also counts.
    fn are_loosened(&mut self, project: &StoredProject, seen: &[Rules]) -> Result<bool> {
        let permission = Permission::ApproveWork;
        let kept = self.store.permission_rules(project.id, permission)?;
        let Some(kept) = kept.and_then(|kept| serde_json::from_str::<Rules>(&kept).ok()) else {
            // Nobody knows what the user confirmed.
            return Ok(true);
        };
        let mut last = &kept;
        for rules in seen {
            if rules.are_looser_than(last) {
                return Ok(true);
            }
            last = rules;
        }
        if *last != kept {
            self.keep_rules(project, last)?;
        }
        Ok(false)
    }

    fn keep_rules(&mut self, project: &StoredProject, rules: &Rules) -> Result<()> {
        let rules = serde_json::to_string(rules).expect("rules are valid JSON");
        let store = &mut self.store;
        store.set_permission_rules(project.id, Permission::ApproveWork, &rules)
    }

    /// Notices removed requests, also in projects that no client has open.
    pub(crate) fn compare_all_permissions(&mut self) {
        let compare = |state: &mut Self, id: ProjectId| {
            let project = state.store.project(id)?;
            state.compare_permissions(&project).map(drop)
        };
        let projects = self.store.projects_with_permissions();
        let compared = projects.and_then(|projects| {
            let mut projects = projects.into_iter();
            projects.try_for_each(|id| compare(self, id))
        });
        if let Err(error) = compared {
            warn!(%error, "could not compare the permissions with the settings");
        }
    }

    /// What clients show.
    pub(crate) fn permissions(&self, project: &StoredProject) -> Result<Permissions> {
        let requested = self.project_config_now(&project.path);
        let requested = requested.map(|config| config.mcp.requested());
        let decided = self.store.permissions(project.id)?;
        let with = |wanted: bool| {
            let decided = decided.iter().filter(|(_, confirmed)| *confirmed == wanted);
            decided.map(|(permission, _)| *permission).collect()
        };
        Ok(Permissions {
            has_mistake: requested.is_err(),
            requested: requested.unwrap_or_default(),
            confirmed: with(true),
            seen: with(false),
        })
    }

    pub(crate) fn confirm_permission(&mut self, path: &Path, permission: Permission) -> Result<()> {
        let project = self.locate(path)?;
        let now = self.compare_permissions(&project)?;
        let refused = match &now {
            Ok(now) if now.permissions.contains(&permission) => None,
            Ok(_) => Some("choreographer.toml does not ask for this permission any more"),
            Err(_) => Some("Correct choreographer.toml first, because it cannot be read"),
        };
        if let Some(message) = refused {
            self.announce(project.id)?;
            return Err(Error(message.into()));
        }
        self.store.set_permission(project.id, permission, true)?;
        if let (Permission::ApproveWork, Ok(now)) = (permission, &now) {
            self.keep_rules(&project, &now.rules)?;
        }
        let message = format!("Connected agents may now: {}", permission.name());
        self.log(project.id, &message)?;
        self.announce(project.id)
    }

    /// It stays revoked until the user confirms it again, also if the file still asks for it.
    pub(crate) fn revoke_permission(&mut self, path: &Path, permission: Permission) -> Result<()> {
        let project = self.locate(path)?;
        let decided = self.store.permissions(project.id)?;
        if decided.contains(&(permission, true)) {
            self.store.set_permission(project.id, permission, false)?;
            let message = format!("Connected agents may no longer: {}", permission.name());
            self.log(project.id, &message)?;
        }
        self.announce(project.id)
    }

    /// The user has seen these requests, so nothing points to them any more.
    pub(crate) fn see_permissions(&mut self, path: &Path, seen: &[Permission]) -> Result<()> {
        let project = self.locate(path)?;
        let requested = self.compare_permissions(&project)?;
        let requested = requested.map_or_else(|_| Vec::new(), |now| now.permissions);
        let decided = self.store.permissions(project.id)?;
        for permission in seen {
            let is_known = decided.iter().any(|(known, _)| known == permission);
            if requested.contains(permission) && !is_known {
                self.store.set_permission(project.id, *permission, false)?;
            }
        }
        self.announce(project.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::PROJECT_FILE;
    use crate::server::tests::{state, write_earlier};
    use choreographer_core::permission::Permission::{
        AnswerWorkerQuestions, ApproveWork, MessageWorkers,
    };
    use choreographer_core::protocol::Command;

    const BOTH: &str = "[mcp]\nanswer_worker_questions = true\nmessage_workers = true";

    struct Sample {
        directory: tempfile::TempDir,
        state: State,
        project: StoredProject,
    }

    impl Sample {
        fn new() -> Self {
            let directory = tempfile::tempdir().unwrap();
            let (_, mut state) = state(directory.path());
            let project = state.store.project_at(directory.path()).unwrap();
            Self {
                directory,
                state,
                project,
            }
        }

        fn write(&self, text: &str) {
            write_earlier(&self.directory.path().join(PROJECT_FILE), text);
        }

        fn confirm(&mut self, permission: Permission) -> Result<()> {
            let path = self.directory.path().to_owned();
            let command = Command::ConfirmPermission { path, permission };
            self.state.execute(1, command).map(drop)
        }

        fn counts(&mut self, permission: Permission) -> bool {
            self.state.is_permitted(&self.project, permission).unwrap()
        }
    }

    #[test]
    fn a_permission_counts_only_when_requested_and_confirmed() {
        let mut sample = Sample::new();
        assert!(sample.confirm(MessageWorkers).is_err(), "nobody asks");
        sample.write(BOTH);
        assert!(!sample.counts(MessageWorkers));
        sample.confirm(MessageWorkers).unwrap();
        assert!(sample.counts(MessageWorkers));
        assert!(!sample.counts(AnswerWorkerQuestions));

        let path = sample.directory.path().to_owned();
        let permission = MessageWorkers;
        let revoke = Command::RevokePermission { path, permission };
        sample.state.execute(1, revoke).unwrap();
        assert!(!sample.counts(MessageWorkers), "the file still asks");
        let shown = sample.state.permissions(&sample.project).unwrap();
        assert_eq!(shown.new_requests(), [AnswerWorkerQuestions]);
    }

    #[test]
    fn a_removed_line_needs_a_new_confirmation() {
        let mut sample = Sample::new();
        let restore = |sample: &mut Sample| {
            sample.write(BOTH);
            assert!(!sample.counts(MessageWorkers));
            assert!(sample.counts(AnswerWorkerQuestions));
            sample.confirm(MessageWorkers).unwrap();
        };
        sample.write(BOTH);
        sample.confirm(AnswerWorkerQuestions).unwrap();
        sample.confirm(MessageWorkers).unwrap();
        sample.write(&format!("max_workers = 1\n{BOTH}"));
        assert!(sample.counts(MessageWorkers), "something else has changed");

        // Nobody has the project open.
        sample.write("[mcp]\nanswer_worker_questions = true");
        sample.state.compare_all_permissions();
        restore(&mut sample);
        // Another part of the daemon was the only one to read the file.
        sample.write("[mcp]\nanswer_worker_questions = true");
        sample
            .state
            .project_config(sample.directory.path())
            .unwrap();
        restore(&mut sample);
    }

    #[test]
    fn loosened_rules_need_a_new_confirmation_for_approvals_only() {
        let mut sample = Sample::new();
        let write = |sample: &Sample, rules: &str, checks: &str| {
            sample.write(&format!(
                "[review]\n{rules}\n[checks]\ncommands = [{checks}]\n[mcp]\nmessage_workers = true\n\
                 approve_work = true"
            ));
        };
        let (paths, all) = ("human_paths = ['db', 'bin/x']", "'a', 'b'");
        write(&sample, paths, all);
        sample.confirm(MessageWorkers).unwrap();
        sample.confirm(ApproveWork).unwrap();
        for (rules, checks) in [
            ("human_paths = ['db']", all),
            ("", all),
            (paths, "'a'"),
            (paths, "'a', 'b --quick'"),
        ] {
            write(&sample, rules, checks);
            // Taken back at once, but another part of the daemon has read it.
            sample
                .state
                .project_config(sample.directory.path())
                .unwrap();
            write(&sample, paths, all);
            assert!(!sample.counts(ApproveWork), "{rules} {checks}");
            assert!(sample.counts(MessageWorkers));
            let shown = sample.state.permissions(&sample.project).unwrap();
            assert_eq!(shown.new_requests(), [ApproveWork]);
            sample.confirm(ApproveWork).unwrap();
        }
        // Stricter rules keep it, and taking them back does not.
        write(&sample, "human_paths = ['bin', 'db']", "'c', 'b', 'a'");
        assert!(sample.counts(ApproveWork));
        write(&sample, "always_human = true", "'c', 'b', 'a'");
        assert!(sample.counts(ApproveWork));
        write(&sample, paths, "'c', 'b', 'a'");
        assert!(!sample.counts(ApproveWork));
    }

    #[test]
    fn a_mistake_switches_all_off_and_keeps_the_confirmations() {
        let mut sample = Sample::new();
        sample.write(BOTH);
        sample.confirm(MessageWorkers).unwrap();
        sample
            .state
            .project_config(sample.directory.path())
            .unwrap();
        // Also a moment after it was written, when the last valid settings are in use.
        let file = sample.directory.path().join(PROJECT_FILE);
        std::fs::write(file, "[mcp]\nmessage_worker = true").unwrap();
        assert!(!sample.counts(MessageWorkers));
        assert!(sample.confirm(AnswerWorkerQuestions).is_err());
        sample.write(BOTH);
        assert!(sample.counts(MessageWorkers));

        // An editor empties the file while it saves.
        std::fs::write(sample.directory.path().join(PROJECT_FILE), "").unwrap();
        assert!(!sample.counts(MessageWorkers));
        sample.write(BOTH);
        assert!(sample.counts(MessageWorkers));
    }
}
