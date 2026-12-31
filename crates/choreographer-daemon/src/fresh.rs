//! A new session for the planner because the user asked for it. `planner.rs` runs the handover, and
//! starts it by itself when a session is too large.

use crate::planner::PlannerJob;
use crate::server::State;
use crate::store::{Owner, StoredProject};
use crate::{Error, Result};
use choreographer_core::fresh::{FAILED, FreshStart, NOTHING_TO_DO, PlannerSession, STARTED};
use choreographer_core::project::{Intent, ProjectId};
use choreographer_core::protocol::Event;
use std::path::Path;
use tracing::warn;

impl State {
    /// Lets the planner start fresh, after its current turn if it has one. The caller has to
    /// reconcile, which starts the handover of an idle planner.
    pub(crate) fn ask_fresh_start(&mut self, path: &Path) -> Result<()> {
        let project = self.locate(path)?;
        let id = project.id;
        if self.fresh_starts.contains(&id) {
            return Ok(());
        }
        let planner = self.store.planner(id)?;
        let planner = planner.ok_or_else(|| Error(NOTHING_TO_DO.into()))?;
        let refused = |why: &str| Err(Error(format!("The planner cannot start fresh now: {why}")));
        if self.closing {
            return refused("the daemon is about to end");
        }
        let view = self.view(&project)?;
        if self.runs.contains_key(&Owner::Planner(id)) {
            if project.intent == Intent::Stop {
                return refused("the project is stopped");
            }
            self.fresh_starts.insert(id);
            return self.announce(id);
        }
        if planner.session.is_none() {
            return Err(Error(NOTHING_TO_DO.into()));
        }
        if !view.state.may_start_runs() {
            return refused(&format!("the project is {}", view.state));
        }
        if let Some(problem) = view.problem {
            return refused(&problem);
        }
        if planner.stuck {
            return refused("it stopped after an error. Write to it to try again");
        }
        self.fresh_starts.insert(id);
        Ok(())
    }

    /// Prepares the handover of an idle planner if the user has asked for it.
    pub(crate) fn start_fresh(
        &mut self,
        project: &StoredProject,
        session: Option<&str>,
    ) -> Result<Option<PlannerJob>> {
        let id = project.id;
        if !self.fresh_starts.contains(&id) {
            return Ok(None);
        }
        let job = self.hand_over_idle(project, session);
        let job = job.unwrap_or_else(|error| {
            warn!(%error, project = id.0, "could not start the handover of the planner");
            None
        });
        if job.is_none() {
            self.fresh_start_ended(id, false)?;
        }
        self.announce(id)?;
        Ok(job)
    }

    /// Tells the user how it ended, if they have asked for it.
    pub(crate) fn fresh_start_ended(&mut self, project: ProjectId, has_worked: bool) -> Result<()> {
        if self.fresh_starts.remove(&project) {
            let text = if has_worked { STARTED } else { FAILED };
            let message = self.store.note(project, text)?;
            self.publish(project, Event::Chat { message });
        }
        Ok(())
    }

    /// What clients know about the planner's session, if it has one or is about to get it.
    pub(crate) fn planner_session(&self, project: ProjectId) -> Result<Option<PlannerSession>> {
        let active = self.runs.get(&Owner::Planner(project));
        let planner = self.store.planner(project)?;
        let planner = planner.filter(|planner| planner.session.is_some() || active.is_some());
        Ok(planner.map(|planner| PlannerSession {
            size: planner.context,
            fresh_start: match active {
                Some(active) if active.handover.is_some() => Some(FreshStart::Runs),
                _ if self.fresh_starts.contains(&project) => Some(FreshStart::Waits),
                _ => None,
            },
        }))
    }
}
