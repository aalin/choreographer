//! Project identity and run states.

use crate::assignment::AssignmentId;
use crate::fresh::PlannerSession;
use crate::graph::TaskId;
use crate::permission::Permissions;
use crate::reached::Held;
use crate::theme::ThemeSetting;
use crate::usage::ProjectUsage;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct ProjectId(pub i64);

/// What the user asked for. This is stored; the visible state is computed from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Intent {
    Run,
    Pause,
    Stop,
}

impl Intent {
    pub fn as_str(self) -> &'static str {
        match self {
            Intent::Run => "run",
            Intent::Pause => "pause",
            Intent::Stop => "stop",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Intent::Run, Intent::Pause, Intent::Stop]
            .into_iter()
            .find(|intent| intent.as_str() == text)
    }

    /// Opening a client restarts a stopped project, but a pause stays until it is lifted.
    pub fn after_client_opened(self) -> Self {
        match self {
            Intent::Stop => Intent::Run,
            other => other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ProjectState {
    /// A client is connected and new runs may start.
    Active,
    /// No client is connected, and the current runs are finishing.
    Draining,
    /// No client is connected and nothing is running.
    Idle,
    /// Paused by the user. Current runs finish.
    Paused,
    /// Stopped by the user. All processes are terminated.
    Stopped,
}

impl ProjectState {
    pub fn new(intent: Intent, clients: usize, runs: usize) -> Self {
        match intent {
            Intent::Stop => ProjectState::Stopped,
            Intent::Pause => ProjectState::Paused,
            Intent::Run if clients > 0 => ProjectState::Active,
            Intent::Run if runs > 0 => ProjectState::Draining,
            Intent::Run => ProjectState::Idle,
        }
    }

    pub fn may_start_runs(self) -> bool {
        self == ProjectState::Active
    }
}

impl fmt::Display for ProjectState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ProjectState::Active => "active",
            ProjectState::Draining => "finishing current work",
            ProjectState::Idle => "idle",
            ProjectState::Paused => "paused",
            ProjectState::Stopped => "stopped",
        })
    }
}

/// A project as clients see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Project {
    pub id: ProjectId,
    pub path: PathBuf,
    pub state: ProjectState,
    pub clients: usize,
    pub runs: usize,
    pub max_workers: usize,
    /// All projects together use as many workers as the global settings allow, so nothing can
    /// start here, even if this project uses fewer than it may.
    #[serde(default)]
    pub all_busy: bool,
    /// The planner is working. It does not count as a worker.
    pub planning: bool,
    /// The model of the planner's newest run, once its agent has named it.
    #[serde(default)]
    pub planner_model: Option<String>,
    /// Nothing if the planner has no session, so that its next turn starts a new one.
    #[serde(default)]
    pub planner_session: Option<PlannerSession>,
    /// When the planner asked the question that the architect has not answered yet, in milliseconds
    /// since the Unix epoch. Ideas have their own in [`IdeaSummary`].
    ///
    /// [`IdeaSummary`]: crate::idea::IdeaSummary
    #[serde(default)]
    pub architect_since: Option<i64>,
    pub usage: ProjectUsage,
    /// Why new work cannot start, such as too little disk space.
    pub problem: Option<String>,
    /// What does not start until the limit of a provider resets. It goes on by itself, so it is no
    /// problem.
    #[serde(default)]
    pub held_by_limits: Vec<Held>,
    /// What is wrong in the settings files. Work goes on with the last valid settings.
    pub mistakes: Vec<String>,
    /// Commands from `choreographer.toml` that the user has not agreed to run.
    pub untrusted: Vec<String>,
    /// Merged work that the main branch does not have yet, if there is any.
    #[serde(default)]
    pub ready_for_main: Option<Box<ReadyForMain>>,
    /// The merged files have no instructions for agents, and the user has not answered the hint.
    #[serde(default)]
    pub lacks_instructions: bool,
    /// What connected agents may do.
    #[serde(default)]
    pub permissions: Permissions,
    /// The color theme from `choreographer.toml`. It counts before the one of [`ClientSettings`].
    ///
    /// [`ClientSettings`]: crate::protocol::ClientSettings
    #[serde(default)]
    pub theme: Option<ThemeSetting>,
    /// The project has an architect, from either settings file. An older daemon does not say it, and
    /// then the one of [`ClientSettings`] counts.
    ///
    /// [`ClientSettings`]: crate::protocol::ClientSettings
    #[serde(default)]
    pub has_architect: Option<bool>,
}

/// What a promote would bring into the main branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct ReadyForMain {
    /// Unknown if the branch has an unusual name that is not in `choreographer.toml`.
    pub main: Option<String>,
    /// The newest merged commit.
    pub commit: String,
    pub commits: usize,
    /// The work that these commits belong to, the newest first.
    pub work: Vec<MergedWork>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct MergedWork {
    pub assignment: AssignmentId,
    /// Work outside of the plan has none.
    pub task: Option<TaskId>,
    pub title: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_runs_start_only_with_a_client_and_without_a_pause() {
        let starts = |intent, clients| ProjectState::new(intent, clients, 1).may_start_runs();
        assert!(starts(Intent::Run, 1));
        assert!(!starts(Intent::Run, 0));
        assert!(!starts(Intent::Pause, 1));
        assert!(!starts(Intent::Stop, 1));
    }

    #[test]
    fn losing_the_last_client_lets_current_runs_finish() {
        assert_eq!(ProjectState::new(Intent::Run, 0, 2), ProjectState::Draining);
        assert_eq!(ProjectState::new(Intent::Run, 0, 0), ProjectState::Idle);
    }

    #[test]
    fn opening_a_client_restarts_a_stopped_project_but_keeps_a_pause() {
        assert_eq!(Intent::Stop.after_client_opened(), Intent::Run);
        assert_eq!(Intent::Pause.after_client_opened(), Intent::Pause);
    }

    #[test]
    fn intents_survive_storage() {
        for intent in [Intent::Run, Intent::Pause, Intent::Stop] {
            assert_eq!(Intent::parse(intent.as_str()), Some(intent));
        }
        assert_eq!(Intent::parse("other"), None);
    }
}
