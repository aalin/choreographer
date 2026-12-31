//! What connected agents may do in a project. `choreographer.toml` only asks for a permission. It
//! counts after the user has confirmed it.

use serde::{Deserialize, Serialize};

/// Each is independent of the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    AnswerWorkerQuestions,
    AnswerPlannerQuestions,
    AnswerIdeaQuestions,
    ApproveApproaches,
    MessageWorkers,
    MessageIdeas,
    RetryAndCancelWork,
    RecommendWorkDecisions,
    RequestWorkChanges,
    ApproveWork,
}

impl Permission {
    /// In the order in which the user sees them.
    pub const ALL: [Self; 10] = [
        Self::AnswerWorkerQuestions,
        Self::AnswerPlannerQuestions,
        Self::AnswerIdeaQuestions,
        Self::ApproveApproaches,
        Self::MessageWorkers,
        Self::MessageIdeas,
        Self::RetryAndCancelWork,
        Self::RecommendWorkDecisions,
        Self::RequestWorkChanges,
        Self::ApproveWork,
    ];

    /// Its name under `[mcp]` in `choreographer.toml`, and in the database.
    pub fn key(self) -> &'static str {
        match self {
            Self::AnswerWorkerQuestions => "answer_worker_questions",
            Self::AnswerPlannerQuestions => "answer_planner_questions",
            Self::AnswerIdeaQuestions => "answer_idea_questions",
            Self::ApproveApproaches => "approve_approaches",
            Self::MessageWorkers => "message_workers",
            Self::MessageIdeas => "message_ideas",
            Self::RetryAndCancelWork => "retry_and_cancel_work",
            Self::RecommendWorkDecisions => "recommend_work_decisions",
            Self::RequestWorkChanges => "request_work_changes",
            Self::ApproveWork => "approve_work",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|one| one.key() == key)
    }

    /// What it allows, for the user.
    pub fn name(self) -> &'static str {
        match self {
            Self::AnswerWorkerQuestions => "Answer questions of workers",
            Self::AnswerPlannerQuestions => "Answer questions of the planner",
            Self::AnswerIdeaQuestions => "Answer questions in ideas",
            Self::ApproveApproaches => "Decide about approaches",
            Self::MessageWorkers => "Write to workers",
            Self::MessageIdeas => "Give feedback on ideas",
            Self::RetryAndCancelWork => "Retry and cancel work",
            Self::RecommendWorkDecisions => "Recommend a decision about finished work",
            Self::RequestWorkChanges => "Send finished work back",
            Self::ApproveWork => "Approve finished work",
        }
    }
}

/// The permissions of a project as the user sees them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Permissions {
    /// What the file asks for. Empty if it has a mistake.
    pub requested: Vec<Permission>,
    /// What the user has confirmed. It only counts together with the request.
    pub confirmed: Vec<Permission>,
    /// What the user has seen without confirming it, or has revoked.
    pub seen: Vec<Permission>,
    /// The file cannot be read, so nothing counts now.
    pub has_mistake: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionState {
    NotRequested,
    Requested,
    Confirmed,
    /// It is confirmed, and counts again when the mistake in the file is gone.
    Suspended,
    /// Because of a mistake in the file, nobody knows if it is requested.
    Unknown,
}

impl Permissions {
    pub fn state(&self, permission: Permission) -> PermissionState {
        let is_confirmed = self.confirmed.contains(&permission);
        match (self.has_mistake, self.requested.contains(&permission)) {
            (true, _) if is_confirmed => PermissionState::Suspended,
            (true, _) => PermissionState::Unknown,
            (false, false) => PermissionState::NotRequested,
            (false, true) if is_confirmed => PermissionState::Confirmed,
            (false, true) => PermissionState::Requested,
        }
    }

    /// Requests that the user has not looked at yet.
    pub fn new_requests(&self) -> Vec<Permission> {
        let requested = self.requested.iter().copied();
        requested
            .filter(|one| !self.confirmed.contains(one) && !self.seen.contains(one))
            .collect()
    }
}
