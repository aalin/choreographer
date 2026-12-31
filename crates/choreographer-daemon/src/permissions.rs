//! What connected agents may do. `choreographer.toml` asks for a permission, and it counts only
//! after the user has confirmed it, see "Permissions of connected agents" in
//! `docs/architecture.md`.

use crate::server::State;
use crate::store::StoredProject;
use crate::{Error, Result};
use choreographer_core::permission::{Permission, Permissions};
use choreographer_core::project::ProjectId;
use serde::Deserialize;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use tracing::warn;

/// The section `[mcp]` of `choreographer.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mcp {
    pub answer_worker_questions: bool,
    pub answer_planner_questions: bool,
    pub answer_idea_questions: bool,
    pub approve_approaches: bool,
    pub message_workers: bool,
    pub message_ideas: bool,
    pub retry_and_cancel_work: bool,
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
        }
    }

    pub fn requested(&self) -> Vec<Permission> {
        let all = Permission::ALL.into_iter();
        all.filter(|one| self.requests(*one)).collect()
    }
}

/// What valid files did not ask for since the confirmations were last compared with them. Every
/// read of a file is noted here, so that no part of the daemon sees a removal that has no effect.
#[derive(Default)]
pub(crate) struct Withdrawn(RefCell<HashMap<PathBuf, BTreeSet<Permission>>>);

impl Withdrawn {
    pub(crate) fn note(&self, project: &Path, mcp: &Mcp) {
        let all = Permission::ALL.into_iter();
        let missing = all.filter(|one| !mcp.requests(*one));
        let mut known = self.0.borrow_mut();
        known.entry(project.to_owned()).or_default().extend(missing);
    }

    fn take(&self, project: &Path) -> BTreeSet<Permission> {
        self.0.borrow_mut().remove(project).unwrap_or_default()
    }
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
        let is_requested = requested.is_ok_and(|requested| requested.contains(&permission));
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
            _ => ". Until then, use recommend to tell the user what you would decide",
        };
        Err(Error(format!(
            "nothing was done, because this needs the permission {name}, which connected agents do \
             not have in this project. Only the user can give it: with `{name} = true` under [mcp] \
             in choreographer.toml, and then by confirming it with E in the TUI. While that file \
             has a mistake, no permission counts{instead}"
        )))
    }

    /// Deletes what the user has decided about permissions that the file no longer asks for.
    /// Returns what it asks for at this moment, or what is wrong with it.
    fn compare_permissions(&mut self, project: &StoredProject) -> Result<Result<Vec<Permission>>> {
        let requested = self.projects.requested(&project.path);
        let withdrawn = self.projects.withdrawn.take(&project.path);
        for (permission, is_confirmed) in self.store.permissions(project.id)? {
            if !withdrawn.contains(&permission) {
                continue;
            }
            self.store.forget_permission(project.id, permission)?;
            if is_confirmed {
                let name = permission.name();
                let message = format!(
                    "Connected agents may no longer do this, because choreographer.toml does not \
                     ask for it any more: {name}"
                );
                self.log(project.id, &message)?;
            }
        }
        Ok(requested)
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
        let requested = self.projects.requested(&project.path);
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
        let requested = self.compare_permissions(&project)?;
        let refused = match requested {
            Ok(requested) if requested.contains(&permission) => None,
            Ok(_) => Some("choreographer.toml does not ask for this permission any more"),
            Err(_) => Some("Correct choreographer.toml first, because it cannot be read"),
        };
        if let Some(message) = refused {
            self.announce(project.id)?;
            return Err(Error(message.into()));
        }
        self.store.set_permission(project.id, permission, true)?;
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
        let requested = self.compare_permissions(&project)?.unwrap_or_default();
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
    use choreographer_core::permission::Permission::{AnswerWorkerQuestions, MessageWorkers};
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
        sample.state.projects.load(sample.directory.path()).unwrap();
        restore(&mut sample);
    }

    #[test]
    fn a_mistake_switches_all_off_and_keeps_the_confirmations() {
        let mut sample = Sample::new();
        sample.write(BOTH);
        sample.confirm(MessageWorkers).unwrap();
        sample.state.projects.load(sample.directory.path()).unwrap();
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
