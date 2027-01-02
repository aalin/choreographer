//! What happens to an assignment when one of its runs ends.

use crate::approach::{Approach, ApproachState};
use crate::finding::Suggestion;
use crate::graph::{Author, HandedOverState, TaskId, listed};
use crate::progress::{WorkProgress, check};
use crate::question::{Part, Pointer, QuestionId};
use crate::recommended::{Recommendation, WorkAdvice};
use crate::settled::{Answered, SettledBy, WorkDecision};
use crate::usage::{Cost, RunKind, RunUsage, Usage};
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct AssignmentId(pub i64);

/// How often a run may be cut off by a crash before the user has to look at it.
pub const MAX_CRASHES: u32 = 3;

/// How often finished work may turn out not to fit the merged work before the user has to look at
/// it. It counts from the user's last decision about the work.
pub const MAX_MISFITS: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssignmentState {
    /// Waiting for a free slot.
    Queued,
    Running,
    /// The worker asked a question, or handed in its approach.
    NeedsInput,
    /// Waiting for an agent's review, or being reviewed by one.
    Reviewing,
    /// The work is complete and waits for the user's decision about it.
    InReview,
    /// Waiting to be merged, or being merged.
    Approved,
    Done,
    /// Waiting for the user to retry or cancel.
    Failed,
    Cancelled,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Changed => "changed",
            Self::NoChange => "no_change",
            Self::Research => "research",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Self::Changed, Self::NoChange, Self::Research]
            .into_iter()
            .find(|outcome| outcome.as_str() == text)
    }
}

impl AssignmentState {
    /// Only work that an agent does or will do can be paused. Otherwise says why not.
    pub fn may_be_paused(self) -> Result<(), String> {
        let why = match self {
            Self::Queued | Self::Running | Self::NeedsInput | Self::Reviewing => return Ok(()),
            Self::InReview => "no worker is busy with this work, because it waits for your review",
            Self::Approved => "this work is approved and is being merged",
            Self::Failed => "no worker is busy with this work, because it has failed",
            Self::Done | Self::Cancelled => "this work has already ended",
        };
        Err(why.into())
    }

    const ALL: [(Self, &str); 9] = [
        (Self::Queued, "queued"),
        (Self::Running, "running"),
        (Self::NeedsInput, "needs_input"),
        (Self::Reviewing, "reviewing"),
        (Self::InReview, "in_review"),
        (Self::Approved, "approved"),
        (Self::Done, "done"),
        (Self::Failed, "failed"),
        (Self::Cancelled, "cancelled"),
    ];

    pub fn as_str(self) -> &'static str {
        let entry = Self::ALL.iter().find(|(state, _)| *state == self);
        entry.expect("every state has a name").1
    }

    pub fn parse(text: &str) -> Option<Self> {
        let entry = Self::ALL.iter().find(|(_, name)| *name == text)?;
        Some(entry.0)
    }

    pub fn is_finished(self) -> bool {
        matches!(self, Self::Done | Self::Cancelled)
    }
}

/// An assignment as clients see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Assignment {
    pub id: AssignmentId,
    pub title: String,
    pub state: AssignmentState,
    /// When `state` changed for the last time, in milliseconds since the Unix epoch. Nothing if that
    /// is not known. `times.rs` tells since when it is in the state that the user sees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state_since: Option<i64>,
    pub outcome: Option<Outcome>,
    /// The worker's summary, or the reason for a failure.
    pub summary: Option<String>,
    /// What the worker thinks should be done because of its research. It belongs to the summary, and
    /// is no decision of the user.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<String>,
    /// What the worker suggests for the documentation, oldest first. It stays when the work goes back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub suggestions: Vec<Suggestion>,
    /// Why finished work came back to the user.
    pub problem: Option<String>,
    pub question: Option<Question>,
    /// The sum of the runs.
    pub usage: Usage,
    /// Oldest first.
    pub runs: Vec<RunUsage>,
    pub progress: Box<WorkProgress>,
    /// Whether the finished work fits what was merged since. Work that goes back to its worker
    /// because of this keeps the reason until it is handed in again.
    #[serde(default)]
    pub fit: Box<Fit>,
    /// The tasks of a group in the order of the work. Empty if the assignment has a single task.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub group: Vec<Member>,
    /// The worker shows its approach before it changes anything. This was decided when it got the
    /// work.
    #[serde(default)]
    pub approach_first: bool,
    /// The newest version of the approach, once there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approach: Option<Box<Approach>>,
    /// The work does not go on until it is resumed. The state says what it waits for then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pause: Option<Box<Pause>>,
    /// What the user, the planner and connected agents wrote to the worker, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub messages: Vec<WorkMessage>,
    /// The questions that connected agents answered, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answered: Vec<Answered>,
    /// What connected agents recommend about this finished work, oldest first, also about earlier
    /// versions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub work_advice: Vec<WorkAdvice>,
    /// What connected agents decided about this finished work, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub work_decisions: Vec<WorkDecision>,
}

/// Something that the worker has to know before its work is finished.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkMessage {
    pub by: Author,
    /// What the program of a connected agent calls itself, if it has a name. Nobody has verified it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub text: String,
    /// In milliseconds since the Unix epoch, like the next one.
    pub sent_at: i64,
    /// When the worker reacted for the first time in a turn that had the message. Until then, it
    /// is part of the next turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivered_at: Option<i64>,
}

impl WorkMessage {
    /// Who wrote it, for the user and at the start of a text. An unverified name never stands alone.
    pub fn who(&self) -> String {
        match (self.by, &self.agent) {
            (Author::User, _) => "You".into(),
            (Author::Planner, _) => "The planner".into(),
            (Author::Mcp, Some(name)) => format!("{name}, a connected agent"),
            (Author::Mcp, None) => "A connected agent".into(),
        }
    }

    /// How the note about it begins, in the log and in the output of the worker.
    pub fn note_start(&self) -> String {
        let comma = if self.agent.is_some() { "," } else { "" };
        format!("{}{comma} wrote to the worker: ", self.who())
    }
}

/// Who stopped the work on an assignment without giving it up, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pause {
    pub by: Author,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// In milliseconds since the Unix epoch. Nothing if that is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
}

impl Assignment {
    /// Whether the worker must not change anything yet, because the user has not approved its
    /// approach.
    pub fn is_before_approval(&self) -> bool {
        let approach = self.approach.as_ref();
        self.approach_first
            && approach.is_none_or(|approach| approach.state != ApproachState::Approved)
    }

    /// A message needs a worker that goes on by itself, is resumed or is tried again. Otherwise
    /// says what to do instead.
    pub fn may_get_message(&self) -> Result<(), String> {
        let why = match self.state {
            AssignmentState::Queued | AssignmentState::Running | AssignmentState::Failed => {
                return Ok(());
            }
            AssignmentState::NeedsInput if self.waiting_approach().is_some() => {
                "the worker waits for a decision about its approach. Comment on the approach instead"
            }
            AssignmentState::NeedsInput => {
                "the worker waits for an answer. Answer its question instead, and write there what \
                 else it has to know"
            }
            AssignmentState::Reviewing | AssignmentState::InReview => {
                "the worker has handed in this work. Request changes in the review instead"
            }
            AssignmentState::Approved => {
                "this work is approved and is being merged. Plan a new task for what is missing"
            }
            AssignmentState::Done | AssignmentState::Cancelled => {
                "this work has already ended. Plan a new task for what is missing"
            }
        };
        Err(why.into())
    }

    /// Why the user has to look at finished work, maybe not for the first time, and whether it is
    /// not sure that it still fits what was merged since.
    pub fn why_to_look(&self) -> Option<(String, Weight)> {
        let (text, weight) = match &*self.fit {
            Fit::Fits | Fit::Misfit(_) => {
                return Some((self.problem.clone()?, Weight::Problem));
            }
            Fit::Unknown => (
                "Other work was merged since. Whether this still fits is not checked yet.".into(),
                Weight::Note,
            ),
            Fit::Unchecked(problem) => (
                format!(
                    "Other work was merged since. Whether this still fits could not be checked: \
                     {problem}"
                ),
                Weight::Warning,
            ),
        };
        Some(match &self.problem {
            Some(problem) => (format!("{problem} {text}"), weight),
            None => (text, weight),
        })
    }

    /// The approach that the user has to decide about now.
    pub fn waiting_approach(&self) -> Option<&Approach> {
        let approach = self.approach.as_deref();
        approach.filter(|approach| {
            self.state == AssignmentState::NeedsInput && approach.state == ApproachState::Waiting
        })
    }
}

/// A task that a worker got together with others.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub task: TaskId,
    /// Nothing until the work is handed in for the first time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<TaskResult>,
    /// Why it was not done, or whatever else the worker says about the result.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
}

/// What became of one task of a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskResult {
    Done,
    /// It was done already, or something else made it pointless.
    NotNecessary,
    /// It opens again when the rest is merged.
    NotDone,
}

impl fmt::Display for TaskResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Done => "done",
            Self::NotNecessary => "not necessary",
            Self::NotDone => "not done",
        })
    }
}

/// Checks what a worker reports about the tasks that it has. `group` is empty for a single one.
pub fn check_results(group: &[Member], results: &[Member]) -> Result<(), String> {
    if group.is_empty() {
        return match results {
            [] => Ok(()),
            _ => Err("you have a single task, so leave out tasks".into()),
        };
    }
    let mut tasks: Vec<_> = group.iter().map(|member| member.task).collect();
    let all = listed(&tasks);
    for member in results {
        let id = member.task.0;
        let Some(index) = tasks.iter().position(|task| *task == member.task) else {
            return Err(format!(
                "tasks has {id} twice, or it is not one of yours. Yours are {all}"
            ));
        };
        tasks.remove(index);
        match member.result {
            None => return Err(format!("the result of task {id} is missing")),
            Some(TaskResult::NotDone) if member.reason.trim().is_empty() => {
                return Err(format!("say why task {id} was not done"));
            }
            Some(_) => {}
        }
    }
    match tasks.is_empty() {
        true => Ok(()),
        false => Err(format!(
            "tasks needs the result of each task that you have. Missing: {}",
            listed(&tasks)
        )),
    }
}

/// What the work on several tasks is called.
pub fn group_title(titles: &[&str]) -> String {
    match titles {
        [] => String::new(),
        [title] => (*title).into(),
        [first, others @ ..] => format!("{first}, and {} more", others.len()),
    }
}

/// Whether finished work fits the integration branch as it is now.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fit {
    #[default]
    Fits,
    /// Other work was merged since, and the checks did not run on both together yet.
    Unknown,
    /// Other work was merged since, and this is why both could not be checked together.
    Unchecked(String),
    Misfit(Misfit),
}

/// How much [`Assignment::why_to_look`] matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum Weight {
    Note,
    Warning,
    Problem,
}

/// Why finished work does not fit the integration branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Misfit {
    /// Both change the same places of these files.
    Conflicts(Vec<String>),
    /// There are no conflicts, but this command fails on both together.
    Check {
        command: String,
        output: String,
        /// Nothing else was merged, so it fails on the work itself.
        #[serde(default)]
        alone: bool,
    },
}

impl fmt::Display for Misfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        /// More names would hide everything else.
        const NAMES: usize = 5;
        match self {
            Self::Conflicts(files) => {
                write!(
                    f,
                    "conflicts in {}",
                    files[..files.len().min(NAMES)].join(", ")
                )?;
                match files.len().saturating_sub(NAMES) {
                    0 => Ok(()),
                    more => write!(f, " and {more} more"),
                }
            }
            Self::Check {
                command,
                alone: true,
                ..
            } => write!(f, "`{command}` fails"),
            Self::Check { command, .. } => {
                write!(f, "`{command}` fails together with the merged work")
            }
        }
    }
}

/// What a worker has to do besides resolving conflicts, which decides what it is told about them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Besides {
    /// Only conflicts are left, so it runs nothing.
    Nothing,
    /// A review requested changes as well, so it tests them.
    Changes,
    /// The files are generated, and the command that builds them failed.
    FailedBuild,
}

/// When it was found that work does not fit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    /// When it was handed in, or while it waited for a review.
    BeforeApproval,
    AfterApproval,
    /// The work only brings in commits of the main branch.
    NewOnMain,
}

impl Misfit {
    /// Whether a check failed without other merged work.
    pub fn is_alone(&self) -> bool {
        matches!(self, Self::Check { alone: true, .. })
    }

    /// What the worker is told. Its changes were applied again before it reads this.
    pub fn prompt(&self, found: Found) -> String {
        self.prompt_besides(found, Besides::Nothing)
    }

    /// The same if conflicts may not be all that is left.
    pub fn prompt_besides(&self, found: Found, besides: Besides) -> String {
        let intro = match found {
            _ if self.is_alone() => "Choreographer ran the project's checks on your work.",
            Found::BeforeApproval => {
                "Other work was merged since you started, and yours does not fit it. Your changes \
                 were applied again on top of the new state."
            }
            Found::AfterApproval => {
                "Your work was approved, but other work was merged in the meantime and yours does \
                 not fit it any more. Your changes were applied again on top of the new state. \
                 Change only what is necessary to fit it, because everything else needs a new \
                 approval."
            }
            Found::NewOnMain => {
                "The new commits do not fit the integrated work. They were merged into your files, \
                 but not committed."
            }
        };
        let what = match self {
            Self::Conflicts(files) if besides == Besides::FailedBuild => format!(
                "These generated files could not be built again, and only have a line that says so \
                 now: {}\n\nWhy that failed is below. Correct the cause",
                files.join(", ")
            ),
            Self::Conflicts(files) => {
                let end = match besides {
                    Besides::Changes => "Then check the result",
                    _ => {
                        "Run no builds and no tests, because Choreographer runs the project's \
                         checks after you hand in. This replaces every general instruction to run \
                         tests of your own. Hand in as soon as the conflicts are resolved"
                    }
                };
                format!(
                    "These files have conflict markers now: {}\n\nResolve the conflicts so that \
                     both changes keep their purpose. Also look for places without conflict \
                     markers that must change too, such as callers of something that was renamed. \
                     {end}",
                    files.join(", ")
                )
            }
            Self::Check {
                command,
                output,
                alone,
            } => {
                let start = if *alone {
                    ""
                } else {
                    "There are no conflicts, but "
                };
                format!(
                    "{start}`{command}` fails now:\n\n{output}\n\nFix this. If you are sure that your \
                     change is not the cause, leave it as it is and say so in your summary. Then \
                     finish the work"
                )
            }
        };
        format!(
            "{intro}\n\n{what}, and call submit_work again, with a summary of the whole task and \
             not only of this step."
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    pub id: QuestionId,
    /// At least one. All of them are answered together.
    pub parts: Vec<Part>,
    #[serde(default)]
    pub waits_for: Respondent,
    /// Since when it waits for them, in milliseconds since the Unix epoch. Nothing if that is not
    /// known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
    /// What the planner would answer, if it left the decision to the user.
    #[serde(default)]
    pub recommendation: Option<String>,
    /// The options that this recommendation names.
    #[serde(default)]
    pub recommended: Vec<Pointer>,
    /// What connected agents recommend, which is for the user.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from_connected: Vec<Recommendation>,
    /// What came of it last if the user left it to the architect. Nothing if the architect never
    /// had it. It is the same for questions of workers, of the planner and of ideas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handed_over: Option<HandedOverState>,
}

impl Question {
    /// A question that the user has to answer.
    pub fn new(id: QuestionId, parts: Vec<Part>) -> Self {
        Self {
            id,
            parts,
            waits_for: Respondent::User,
            since: None,
            recommendation: None,
            recommended: Vec::new(),
            from_connected: Vec::new(),
            handed_over: None,
        }
    }

    /// Since when the architect has it, if the user left it to the architect and it still decides.
    pub fn with_architect_since(&self) -> Option<i64> {
        self.handed_over.as_ref()?.deciding_since()
    }
}

/// Who should answer a question. The user can always do it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Respondent {
    Planner,
    #[default]
    User,
}

impl Respondent {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Planner => "planner",
            Self::User => "user",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Self::Planner, Self::User]
            .into_iter()
            .find(|respondent| respondent.as_str() == text)
    }
}

/// Work that is ready for a decision. Any later change gives it another commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Review {
    pub assignment: AssignmentId,
    pub commit: String,
    pub checks: Vec<Check>,
    pub diff: String,
    /// The user has decided about another version before, so there may be a [`Since`].
    pub was_reviewed: bool,
}

/// What is new in a [`Review`] since the user last decided about another version of the work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Since {
    pub assignment: AssignmentId,
    pub commit: String,
    /// Nothing if there is nothing to compare: the user has not decided about another version, or
    /// that version is gone or a merge, or the work has another commit now.
    pub changes: Option<NewChanges>,
}

/// What the worker did, without what others merged in between.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewChanges {
    /// Empty if nothing differs.
    pub diff: String,
    /// The files in it that had conflicts with the merged work. There it contains conflict markers
    /// that nobody wrote.
    pub conflicts: Vec<String>,
}

/// Complete files of a [`Review`], because its diff only has the lines around each change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Versions {
    pub assignment: AssignmentId,
    pub commit: String,
    pub files: Vec<FileVersions>,
    /// Files that are too large, or no text.
    pub left_out: Vec<String>,
}

/// A changed file before and after the work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileVersions {
    /// As in the diff. A renamed file has its new name.
    pub path: String,
    /// Nothing if there was none, or if git does not keep it, as for a merge.
    pub old: Option<String>,
    pub new: Option<String>,
}

/// The result of a command from `[checks]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct Check {
    pub command: String,
    pub passed: bool,
    /// The last lines.
    pub output: String,
}

/// Characters of the decision that follows from research.
pub const MAX_DECISION: usize = 1_000;

/// Refuses a decision that is far too long. The worker reads the error.
pub fn check_decision(text: &str) -> Result<(), String> {
    check("decision", text, MAX_DECISION)
}

/// What a worker says it achieved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// Files were changed.
    Changed,
    /// The work was already done, so nothing had to change.
    NoChange,
    /// The result is the report itself.
    Research,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunEnd {
    /// The worker called `submit_work`, and there is nothing to merge.
    Submitted,
    /// The worker called `submit_work`, and its changes need a review.
    ForReview {
        by_agent: bool,
    },
    /// The same, but a check failed again after the work had gone back because of one.
    StillFails {
        by_agent: bool,
        command: String,
    },
    /// The worker adapted work that the user had approved, because it did not fit the merged work.
    Adapted(Adapted),
    /// The reviewing agent accepts the work.
    Accepted,
    /// The reviewing agent wants changes.
    ChangesRequested(String),
    /// The approved work is part of the integration branch.
    Merged,
    /// The finished work does not fit the integration branch, or a check fails. The worker is
    /// told why.
    Outdated(Found, Misfit),
    /// The work that waits for a review still fits the integration branch.
    StillFits,
    /// The worker called `ask_question`.
    Asked,
    /// The worker called `submit_approach`.
    ApproachSubmitted,
    /// The turn ended normally, but without either of the calls above.
    Incomplete,
    /// We stopped the run, for example because the project was stopped.
    Interrupted,
    /// The provider reported that a usage limit is reached, or its program cannot be used. The work
    /// goes on after the reset, or when the user has solved the problem.
    LimitReached,
    /// The agent or the daemon died.
    Crashed,
    Failed(String),
    Cancelled,
}

/// How work goes on that was adapted after the user approved it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Adapted {
    /// It makes exactly the changes that the user approved, so nobody has to look at it.
    Same,
    /// An agent finds out whether it still does what the user approved.
    ForAgent,
    /// The user has to look at it again, for this reason.
    ForUser(String),
}

/// How an assignment continues.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Next {
    pub state: AssignmentState,
    /// What to tell the agent when its session continues.
    pub prompt: Option<String>,
    /// Why the user has to act.
    pub problem: Option<String>,
}

pub const CONTINUE: &str = "Your last turn was interrupted. Check the state of the files, \
    because your last action may be unfinished. Then continue with the task.";

const REMINDER: &str = "Your turn ended, but you have not reported a result. If the work is \
    complete, call submit_work. If you cannot continue without an answer, call ask_question. \
    Otherwise finish the work first.";

/// The same before the user has approved the approach.
const APPROACH_REMINDER: &str = "Your turn ended, but you have not handed in your approach. Call \
    submit_approach. If you cannot even plan the work without an answer, call ask_question.";

/// What happened to an assignment before.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Past {
    /// The worker was already asked to finish.
    pub reminded: bool,
    /// The runs that crashed since the last one that ended normally.
    pub crashes: u32,
    /// How often the work did not fit since the user's last decision about it.
    pub misfits: u32,
    /// The user has not approved the approach that this work needs.
    pub is_before_approval: bool,
}

/// Work that does not fit goes back to its worker, but not forever.
pub fn after_misfit(found: Found, misfit: &Misfit, misfits: u32) -> Next {
    if misfits + 1 < MAX_MISFITS {
        return Next {
            state: AssignmentState::Queued,
            prompt: Some(misfit.prompt(found)),
            problem: None,
        };
    }
    let mut problem = format!("It did not fit the merged work {MAX_MISFITS} times. Now: {misfit}.");
    if matches!(misfit, Misfit::Conflicts(_)) {
        problem += " If you approve it, its worker tries again.";
    }
    Next {
        state: AssignmentState::InReview,
        prompt: None,
        problem: Some(problem),
    }
}

/// What follows when a run of the worker has ended.
pub fn after_run(end: RunEnd, past: Past) -> Next {
    let Past {
        reminded,
        crashes,
        is_before_approval,
        ..
    } = past;
    let state = |state| Next {
        state,
        prompt: None,
        problem: None,
    };
    let queued = |prompt: &str| Next {
        prompt: Some(prompt.into()),
        ..state(AssignmentState::Queued)
    };
    let failed = |problem: String| Next {
        problem: Some(problem),
        ..state(AssignmentState::Failed)
    };
    match end {
        RunEnd::Submitted | RunEnd::Merged => state(AssignmentState::Done),
        RunEnd::ForReview { by_agent: true } => state(AssignmentState::Reviewing),
        RunEnd::ForReview { by_agent: false } => state(AssignmentState::InReview),
        RunEnd::StillFails { by_agent, command } => Next {
            problem: Some(format!(
                "A check failed, so the work went back to its worker once. Now `{command}` fails."
            )),
            ..after_run(RunEnd::ForReview { by_agent }, past)
        },
        RunEnd::Accepted | RunEnd::Adapted(Adapted::Same) => state(AssignmentState::Approved),
        RunEnd::Adapted(Adapted::ForAgent) => state(AssignmentState::Reviewing),
        RunEnd::Adapted(Adapted::ForUser(problem)) => Next {
            problem: Some(problem),
            ..state(AssignmentState::InReview)
        },
        // It only happens once in a row, so it needs no limit.
        RunEnd::Outdated(found, misfit) if misfit.is_alone() => queued(&misfit.prompt(found)),
        RunEnd::Outdated(found, misfit) => after_misfit(found, &misfit, past.misfits),
        RunEnd::StillFits => state(AssignmentState::InReview),
        RunEnd::ChangesRequested(comment) => queued(&changes(&comment, None)),
        RunEnd::Asked | RunEnd::ApproachSubmitted => state(AssignmentState::NeedsInput),
        RunEnd::Cancelled => state(AssignmentState::Cancelled),
        RunEnd::Interrupted | RunEnd::LimitReached => queued(CONTINUE),
        RunEnd::Incomplete if !reminded => queued(match is_before_approval {
            true => APPROACH_REMINDER,
            false => REMINDER,
        }),
        RunEnd::Incomplete => failed("The worker stopped twice without a result".into()),
        RunEnd::Crashed if crashes + 1 < MAX_CRASHES => queued(CONTINUE),
        RunEnd::Crashed => failed(format!("The worker crashed {MAX_CRASHES} times")),
        RunEnd::Failed(problem) => failed(problem),
    }
}

/// The same for a run that merges approved work. No agent takes part in it, so if it fails, the
/// user decides again.
pub fn after_merge(end: RunEnd, past: Past) -> Next {
    let crashes = past.crashes;
    let state = |state, problem| Next {
        state,
        prompt: None,
        problem,
    };
    match end {
        RunEnd::Interrupted | RunEnd::LimitReached => state(AssignmentState::Approved, None),
        RunEnd::Crashed if crashes + 1 < MAX_CRASHES => state(AssignmentState::Approved, None),
        RunEnd::Crashed => {
            let problem = format!("Merging was cut off {MAX_CRASHES} times");
            state(AssignmentState::InReview, Some(problem))
        }
        RunEnd::Failed(problem) => {
            let problem = format!("It could not be merged: {problem}");
            state(AssignmentState::InReview, Some(problem))
        }
        end => after_run(end, past),
    }
}

/// The same for a run in which an agent reviews the work. If it does not reach a decision, the
/// user has to.
pub fn after_review(end: RunEnd, past: Past) -> Next {
    let crashes = past.crashes;
    let undecided = |problem: &str| Next {
        state: AssignmentState::InReview,
        prompt: None,
        problem: Some(format!("No agent has approved it: {problem}")),
    };
    match end {
        RunEnd::Crashed if crashes + 1 >= MAX_CRASHES => undecided("the review crashed too often"),
        RunEnd::Interrupted | RunEnd::LimitReached | RunEnd::Crashed => Next {
            state: AssignmentState::Reviewing,
            prompt: None,
            problem: None,
        },
        RunEnd::Incomplete => undecided("the reviewer ended without a decision"),
        RunEnd::Failed(problem) => undecided(&problem),
        end => after_run(end, past),
    }
}

/// The same for a run in which an agent compares adapted work with what the user approved. It
/// replaces a decision of the user, so everything but a clear yes leads to the user. Only a run
/// that we stopped ourselves, or that reached a limit, starts again.
pub fn after_comparison(end: RunEnd, past: Past) -> Next {
    let undecided = |problem: String| Next {
        state: AssignmentState::InReview,
        prompt: None,
        problem: Some(problem),
    };
    match end {
        RunEnd::Interrupted | RunEnd::LimitReached => after_review(end, past),
        RunEnd::Accepted | RunEnd::Adapted(_) | RunEnd::Cancelled => after_run(end, past),
        RunEnd::ChangesRequested(comment) => undecided(format!(
            "An agent compared both versions and leaves the decision to you: {comment}"
        )),
        RunEnd::Crashed => undecided("The agent that compared both versions crashed.".into()),
        RunEnd::Failed(problem) => {
            undecided(format!("No agent could compare both versions: {problem}"))
        }
        _ => undecided("The agent that compared both versions ended without a decision.".into()),
    }
}

/// The same for a run that checks whether finished work still fits. The user can decide about the
/// work while it runs, so `state` is what the work is in now. Returns nothing if that stays, and
/// the work keeps its problem then.
pub fn after_check(end: RunEnd, state: AssignmentState, past: Past) -> Option<Next> {
    match end {
        RunEnd::Cancelled if !state.is_finished() => Some(after_run(end, past)),
        RunEnd::Outdated(found, misfit) => match state {
            AssignmentState::InReview => Some(after_misfit(found, &misfit, past.misfits)),
            AssignmentState::Approved => {
                Some(after_misfit(Found::AfterApproval, &misfit, past.misfits))
            }
            // The user wanted changes, so the worker hears from it when the work is handed in.
            _ => None,
        },
        // Work that was approved meanwhile is checked again by the merge.
        _ => None,
    }
}

/// What a worker is told after a review. `by` is the connected agent that requested the changes.
pub fn changes(comment: &str, by: Option<&SettledBy>) -> String {
    let reviewed = by.map_or_else(
        || "Your work was reviewed and needs changes".into(),
        |by| {
            format!(
                "{} reviewed your work and requests changes",
                by.capitalized()
            )
        },
    );
    format!(
        "{reviewed}:\n\n{comment}\n\nMake these changes. Then call \
         submit_work again, with a summary of the whole task."
    )
}

/// Whether the planner still looks at the question of this work. The user can answer it, but does
/// not have to.
pub fn is_with_planner(assignment: &Assignment) -> bool {
    let question = assignment.question.as_ref();
    question.is_some_and(|question| question.waits_for == Respondent::Planner)
}

/// Whether the user left the question of this work to the architect, which still decides. The user
/// can answer it, too.
pub fn is_with_architect(assignment: &Assignment) -> bool {
    let question = assignment.question.as_ref();
    question.is_some_and(|question| question.with_architect_since().is_some())
}

/// Whether an agent or a merge works on this now.
pub fn is_running(assignment: &Assignment) -> bool {
    let last = assignment.runs.last();
    assignment.state == AssignmentState::Running
        // Checking work again is not worth a look as long as it fits.
        || !assignment.state.is_finished()
            && last.is_some_and(|run| run.cost == Cost::Running && run.kind != RunKind::Check)
}

/// The numbers of the tasks of a group.
pub fn numbers_of(work: &Assignment) -> String {
    listed(work.group.iter().map(|member| &member.task))
}

/// What is shown as the title of work that waits for the user. A group is there once, with the
/// numbers of all its tasks.
pub fn title_of(work: &Assignment) -> String {
    match work.group.is_empty() {
        true => work.title.clone(),
        false => format!("{}: {}", numbers_of(work), work.title),
    }
}

/// What the agent is that works on this now.
pub fn role_of(work: &Assignment) -> &'static str {
    match work.state {
        AssignmentState::Reviewing => "reviewer",
        AssignmentState::Approved => "merge",
        _ => "worker",
    }
}

/// The step that a worker is at now: its number, and its name. Nothing if nobody works on it.
pub fn step_of(work: &Assignment) -> Option<(usize, &str)> {
    if work.state != AssignmentState::Running {
        return None;
    }
    let progress = &work.progress;
    let step = progress.steps.get(progress.done)?;
    Some((progress.done + 1, step))
}

/// The same where there is little space, such as "3/6 Write the tests".
pub fn short_step_of(work: &Assignment) -> Option<String> {
    let (number, step) = step_of(work)?;
    Some(format!("{number}/{} {step}", work.progress.steps.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crashed(crashes: u32) -> Past {
        Past {
            crashes,
            ..Past::default()
        }
    }

    const REMINDED: Past = Past {
        reminded: true,
        crashes: 99,
        misfits: 0,
        is_before_approval: false,
    };

    #[test]
    fn a_worker_without_a_result_is_reminded_once() {
        let first = after_run(RunEnd::Incomplete, Past::default());
        assert_eq!(
            (first.state, first.prompt),
            (AssignmentState::Queued, Some(REMINDER.into()))
        );
        let second = after_run(RunEnd::Incomplete, REMINDED);
        assert_eq!(second.state, AssignmentState::Failed);
        assert!(second.problem.is_some());
    }

    #[test]
    fn a_worker_waits_with_its_approach_and_is_reminded_of_the_right_tool() {
        let before = Past {
            is_before_approval: true,
            ..Past::default()
        };
        let next = after_run(RunEnd::ApproachSubmitted, before);
        assert_eq!(
            (next.state, next.prompt, next.problem),
            (AssignmentState::NeedsInput, None, None)
        );
        let next = after_run(RunEnd::Incomplete, before);
        assert_eq!(next.state, AssignmentState::Queued);
        let prompt = next.prompt.unwrap();
        assert!(prompt.contains("submit_approach") && !prompt.contains("submit_work"));
        let reminded = Past {
            reminded: true,
            ..before
        };
        let next = after_run(RunEnd::Incomplete, reminded);
        assert_eq!(next.state, AssignmentState::Failed);
    }

    #[test]
    fn crashes_are_retried_until_the_limit() {
        let states = [0, 1, 2].map(|crashes| after_run(RunEnd::Crashed, crashed(crashes)).state);
        use AssignmentState::{Failed, Queued};
        assert_eq!(states, [Queued, Queued, Failed]);
    }

    #[test]
    fn an_interruption_is_never_counted_as_a_problem() {
        let next = after_run(RunEnd::Interrupted, REMINDED);
        assert_eq!(
            (next.state, next.prompt),
            (AssignmentState::Queued, Some(CONTINUE.into()))
        );
    }

    #[test]
    fn a_failed_merge_needs_a_new_decision_but_an_interrupted_one_goes_on() {
        let state = |end| after_merge(end, Past::default()).state;
        assert_eq!(state(RunEnd::Interrupted), AssignmentState::Approved);
        assert_eq!(state(RunEnd::Crashed), AssignmentState::Approved);
        assert_eq!(state(RunEnd::Failed("x".into())), AssignmentState::InReview);
        assert_eq!(state(RunEnd::Merged), AssignmentState::Done);
        let end = RunEnd::Outdated(Found::AfterApproval, conflict());
        let outdated = after_merge(end, Past::default());
        assert_eq!(outdated.state, AssignmentState::Queued);
        assert!(outdated.prompt.unwrap().contains("was approved"));
    }

    fn conflict() -> Misfit {
        Misfit::Conflicts(vec!["src/a.rs".into()])
    }

    #[test]
    fn work_that_does_not_fit_goes_back_until_the_limit() {
        let end = RunEnd::Outdated(Found::BeforeApproval, conflict());
        let next = |misfits| {
            let past = Past {
                misfits,
                ..Past::default()
            };
            after_run(end.clone(), past)
        };
        let first = next(0);
        assert_eq!(
            (first.state, first.problem),
            (AssignmentState::Queued, None)
        );
        let prompt = first.prompt.unwrap();
        assert!(prompt.contains("src/a.rs") && prompt.contains("the whole task"));
        assert!(prompt.contains("Run no builds and no tests"), "{prompt}");
        assert!(!prompt.contains("approved"), "{prompt}");
        assert_eq!(next(1).state, AssignmentState::Queued);
        let last = next(2);
        assert_eq!((last.state, last.prompt), (AssignmentState::InReview, None));
        assert!(last.problem.unwrap().contains("conflicts in src/a.rs"));
    }

    #[test]
    fn a_failed_check_goes_back_without_a_word_about_other_work() {
        let failure = Misfit::Check {
            command: "make test".into(),
            output: "broken".into(),
            alone: true,
        };
        // Work that did not fit before still gets its attempt.
        let past = Past {
            misfits: MAX_MISFITS,
            ..Past::default()
        };
        let next = after_run(RunEnd::Outdated(Found::BeforeApproval, failure), past);
        assert_eq!(next.state, AssignmentState::Queued);
        let prompt = next.prompt.unwrap();
        assert!(prompt.contains("`make test` fails now:\n\nbroken"));
        assert!(!prompt.contains("merged"), "{prompt}");
    }

    #[test]
    fn a_check_of_waiting_work_never_undoes_a_decision() {
        use AssignmentState::{Approved, Cancelled, InReview, Queued};
        let next = |end, state| after_check(end, state, Past::default());
        let outdated = || RunEnd::Outdated(Found::BeforeApproval, conflict());
        assert_eq!(next(outdated(), InReview).unwrap().state, Queued);
        // The merge would have found the same.
        let approved = next(outdated(), Approved).unwrap();
        assert_eq!(approved.state, Queued);
        assert!(approved.prompt.unwrap().contains("was approved"));
        assert_eq!(next(outdated(), Queued), None);
        for state in [InReview, Approved, Queued] {
            for end in [
                RunEnd::StillFits,
                RunEnd::Interrupted,
                RunEnd::Crashed,
                RunEnd::Failed("x".into()),
            ] {
                assert_eq!(next(end, state), None);
            }
            let cancelled = next(RunEnd::Cancelled, state).unwrap();
            assert_eq!(cancelled.state, Cancelled);
        }
    }

    #[test]
    fn a_long_list_of_conflicts_is_cut_for_people_but_not_for_the_worker() {
        let files: Vec<_> = (1..=7).map(|number| format!("f{number}")).collect();
        let misfit = Misfit::Conflicts(files);
        assert_eq!(
            misfit.to_string(),
            "conflicts in f1, f2, f3, f4, f5 and 2 more"
        );
        assert!(misfit.prompt(Found::NewOnMain).contains("f6, f7"));
    }

    #[test]
    fn the_user_decides_when_a_reviewing_agent_does_not() {
        let state = |end| after_review(end, Past::default()).state;
        assert_eq!(state(RunEnd::Accepted), AssignmentState::Approved);
        assert_eq!(state(RunEnd::Interrupted), AssignmentState::Reviewing);
        for end in [RunEnd::Incomplete, RunEnd::Failed("x".into())] {
            assert_eq!(state(end), AssignmentState::InReview);
        }
        let changes = after_review(RunEnd::ChangesRequested("Shorter".into()), Past::default());
        assert_eq!(changes.state, AssignmentState::Queued);
        assert!(changes.prompt.unwrap().contains("Shorter"));
    }

    #[test]
    fn adapted_work_needs_the_user_only_if_something_else_changed() {
        let next = |adapted| after_run(RunEnd::Adapted(adapted), Past::default());
        assert_eq!(next(Adapted::Same).state, AssignmentState::Approved);
        assert_eq!(next(Adapted::ForAgent).state, AssignmentState::Reviewing);
        let user = next(Adapted::ForUser("`test` fails".into()));
        assert_eq!(
            (user.state, user.problem.as_deref()),
            (AssignmentState::InReview, Some("`test` fails"))
        );
    }

    #[test]
    fn only_a_clear_yes_replaces_the_second_approval() {
        let next = |end| after_comparison(end, Past::default());
        assert_eq!(next(RunEnd::Accepted).state, AssignmentState::Approved);
        assert_eq!(next(RunEnd::Interrupted).state, AssignmentState::Reviewing);
        assert_eq!(next(RunEnd::Cancelled).state, AssignmentState::Cancelled);
        for end in [
            RunEnd::ChangesRequested("It lost a test".into()),
            RunEnd::Crashed,
            RunEnd::Incomplete,
            RunEnd::Failed("x".into()),
            RunEnd::Submitted,
            RunEnd::Merged,
        ] {
            let next = next(end.clone());
            assert_eq!(next.state, AssignmentState::InReview, "{end:?}");
            assert!(next.problem.is_some() && next.prompt.is_none(), "{end:?}");
        }
        let no = next(RunEnd::ChangesRequested("It lost a test".into()));
        assert!(no.problem.unwrap().contains("It lost a test"));
    }

    #[test]
    fn state_names_survive_storage() {
        for (state, name) in AssignmentState::ALL {
            assert_eq!(state.as_str(), name);
            assert_eq!(AssignmentState::parse(name), Some(state));
        }
    }

    #[test]
    fn a_group_needs_a_result_for_each_task() {
        let member = |task, result, reason: &str| Member {
            task: TaskId(task),
            result,
            reason: reason.into(),
        };
        let group = [member(4, None, ""), member(5, None, "")];
        let (done, not_done) = (Some(TaskResult::Done), Some(TaskResult::NotDone));
        let four = member(4, done, "");
        for (results, problem) in [
            (vec![four.clone(), member(5, not_done, "No access")], None),
            (vec![four.clone()], Some("Missing: 5")),
            (vec![four.clone(), four.clone()], Some("4 twice")),
            (
                vec![four.clone(), member(6, done, "")],
                Some("Yours are 4 and 5"),
            ),
            (
                vec![four.clone(), member(5, not_done, " ")],
                Some("why task 5"),
            ),
        ] {
            let checked = check_results(&group, &results);
            let found = checked.as_ref().err();
            assert_eq!(found.is_some(), problem.is_some(), "{found:?}");
            assert!(
                found.is_none_or(|found| found.contains(problem.unwrap())),
                "{found:?}"
            );
        }
        assert!(check_results(&[], &[]).is_ok());
        assert!(check_results(&[], &[four]).is_err());
    }
}
