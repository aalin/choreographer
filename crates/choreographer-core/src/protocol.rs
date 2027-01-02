//! Messages between clients and the daemon: one JSON object per line over a Unix socket.
//!
//! A connection starts with [`Hello`], answered by [`Welcome`]. Those two types must stay
//! readable by every version, because they are how a version mismatch is discovered. After
//! that the client sends [`Request`]s and the daemon sends [`ServerMessage`]s.

use crate::activity::Entry;
use crate::approach::ApproachSetting;
use crate::asked::{AskedId, Origin, StateFilter};
use crate::assignment::{
    Assignment, AssignmentId, Member, Outcome, Question, Review, Since, Versions,
};
use crate::cause::BecauseOf;
use crate::events::{Cursor, EventKind};
use crate::files::{FileList, FileRead};
use crate::finding::FindingReport;
use crate::graph::{
    Edit, Graph, HandedOver, HandedOverState, Progress, Proposal, ProposalId, Readiness, TaskId,
};
use crate::idea::{Decider, Decision, DecisionId, Draft, Idea, IdeaId, IdeaState, IdeaSummary};
use crate::image::{Image, ImageId, NewImage};
use crate::known::Known;
use crate::limits::Limits;
use crate::model::Offered;
use crate::permission::Permission;
use crate::progress::ProgressReport;
use crate::project::{Project, ProjectId};
use crate::question::{Answer, Part, Pointer, QuestionId};
use crate::recommended::Advice;
use crate::search::{Around, Hit, Kind, Whole};
use crate::seen::{SeenImage, SeenIn};
use crate::settled::{SettledBy, SettledId, SettledPage, SettledRead};
use crate::so_far::SoFar;
use crate::theme::ThemeSetting;
use crate::usage::{ContextOf, SessionContext, Spending};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Increase this whenever a message changes in a way that older programs cannot read.
pub const PROTOCOL: u32 = 62;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    pub protocol: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Welcome {
    pub protocol: u32,
    pub version: String,
    pub pid: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    /// Chosen by the client and repeated in the response.
    pub id: u64,
    #[serde(flatten)]
    pub command: Command,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Command {
    /// Attach this connection to a project. The project counts it as a client until the
    /// connection closes, and it receives the project's events.
    Open {
        path: PathBuf,
    },
    /// List the known projects, or only the one at `path`.
    Status {
        path: Option<PathBuf>,
    },
    Pause {
        path: PathBuf,
    },
    Resume {
        path: PathBuf,
    },
    Stop {
        path: PathBuf,
    },
    /// Allow these commands from `choreographer.toml` to run. They must be the ones that the
    /// user saw, so this fails if the file has changed since then.
    Trust {
        path: PathBuf,
        commands: Vec<String>,
    },
    /// Let connected agents do this. It fails if `choreographer.toml` does not ask for it at this
    /// moment. Only for the user, so agents have no call for it, and there is no command for it.
    ConfirmPermission {
        path: PathBuf,
        permission: Permission,
    },
    /// Connected agents may not do this until the user confirms it again.
    RevokePermission {
        path: PathBuf,
        permission: Permission,
    },
    /// The user has seen that connected agents ask for these, so the hint about them ends.
    SeePermissions {
        path: PathBuf,
        permissions: Vec<Permission>,
    },
    /// Use the data of a project that was moved from `from` to `to`.
    Move {
        from: PathBuf,
        to: PathBuf,
    },
    /// Give a worker a task that the user wrote.
    AddTask {
        path: PathBuf,
        title: String,
        description: String,
    },
    /// Answer all parts of the question that the user saw. This fails if it was answered since,
    /// also if the same work asks something else now.
    Answer {
        assignment: AssignmentId,
        question: QuestionId,
        answers: Vec<Answer>,
    },
    /// Approve the version of an approach that the user saw, with the answers to all of its
    /// questions. This fails if there is a newer one, or if it was decided already. Only for the
    /// user, so agents have no call for it.
    ApproveApproach {
        assignment: AssignmentId,
        version: u32,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        answers: Vec<Answer>,
    },
    /// Say what has to be different in this version. The worker hands in a new one. Some answers or
    /// all of them can be missing.
    CommentApproach {
        assignment: AssignmentId,
        version: u32,
        comment: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        answers: Vec<Answer>,
    },
    Cancel {
        assignment: AssignmentId,
    },
    /// Cancel finished work that waits for the user's review, and put its tasks on hold with the
    /// reason, so that nothing starts until the user releases them. The reason may be empty.
    /// [`Command::Reject`] is for proposals instead.
    RejectWork {
        assignment: AssignmentId,
        reason: String,
    },
    /// Stop the work on an assignment, but keep its files, its session and what it waits for. It
    /// goes on only after [`Command::ResumeWork`]. The reason may be empty. [`Command::Pause`] is
    /// for a whole project instead.
    PauseWork {
        assignment: AssignmentId,
        reason: String,
    },
    /// Let paused work go on when a slot is free.
    ResumeWork {
        assignment: AssignmentId,
    },
    /// Tell the worker something that it has to know now. A running turn is interrupted for it, and
    /// its session goes on with the message. [`Command::Tell`] is for the planner instead.
    MessageWorker {
        assignment: AssignmentId,
        text: String,
    },
    /// Continue an assignment that failed.
    Retry {
        assignment: AssignmentId,
    },
    /// Read the changes that wait for a review.
    ReadReview {
        assignment: AssignmentId,
    },
    /// Read what is new in the review of `commit` since the user last decided about another version
    /// of the same work.
    ReadSince {
        assignment: AssignmentId,
        commit: String,
    },
    /// Read some of the changed files completely, as they are in the review of `commit`.
    ReadVersions {
        assignment: AssignmentId,
        commit: String,
        files: Vec<String>,
    },
    /// The client shows what this unfinished work has changed so far, or nothing of that kind any
    /// more. Until it says something else, it gets [`Event::SoFar`] at first and after changes.
    LookAt {
        assignment: Option<AssignmentId>,
    },
    /// Merge the work, exactly as it is in `commit`.
    Approve {
        assignment: AssignmentId,
        commit: String,
    },
    /// Send the work back to its worker.
    RequestChanges {
        assignment: AssignmentId,
        commit: String,
        comment: String,
    },
    /// Read what the worker did in its latest run.
    Activity {
        assignment: AssignmentId,
    },
    /// Write to the planner. The text may be empty if there are images.
    Tell {
        path: PathBuf,
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        images: Vec<NewImage>,
    },
    /// Let the planner write notes and go on with them in a new session, after its current turn if it
    /// has one. This fails if there is nothing to do, or if the planner cannot work now.
    StartFresh {
        path: PathBuf,
    },
    /// Stop the architect, and take back everything in this conversation that waits for it. The agent
    /// that asked goes on without the advice, and proposals wait for the user again. This fails if
    /// nothing waits for the architect.
    StopArchitect {
        path: PathBuf,
        /// The conversation about this idea, or else the one with the planner.
        idea: Option<IdeaId>,
    },
    /// Start what waits for the limit of a provider now, in all projects, because the limit can be
    /// lifted earlier. If it is still reached, the work waits again.
    TryNow {
        path: PathBuf,
    },
    /// Ask the planner to propose a task that writes instructions for agents. This ends the hint
    /// that there are none.
    AskForInstructions {
        path: PathBuf,
    },
    /// Never show this hint again.
    DismissInstructions {
        path: PathBuf,
    },
    /// Answer all parts of a question of the planner. This fails if it is not open any more.
    AnswerPlanner {
        path: PathBuf,
        question: QuestionId,
        answers: Vec<Answer>,
    },
    /// Close a question of the planner without an answer.
    DismissQuestion {
        path: PathBuf,
        question: QuestionId,
    },
    /// Begin to discuss an idea. The reply is the whole idea. The text may be empty if there are
    /// images.
    StartIdea {
        path: PathBuf,
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        images: Vec<NewImage>,
    },
    /// Write to the agent of an idea. This fails if the idea is not open, like the next two.
    TellIdea {
        path: PathBuf,
        idea: IdeaId,
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        images: Vec<NewImage>,
    },
    /// Answer all parts of a question of an idea. This fails if it is not open any more.
    AnswerIdea {
        path: PathBuf,
        idea: IdeaId,
        question: QuestionId,
        answers: Vec<Answer>,
    },
    /// Close a question of an idea without an answer.
    DismissIdeaQuestion {
        path: PathBuf,
        idea: IdeaId,
        question: QuestionId,
    },
    CloseIdea {
        path: PathBuf,
        idea: IdeaId,
    },
    /// Put the draft of an idea into the plan, which ends the discussion. This fails if the draft is
    /// not `draft` any more, which is what the user saw, or if it does not fit the newest graph.
    PlanIdea {
        path: PathBuf,
        idea: IdeaId,
        draft: Vec<Edit>,
    },
    /// Go on with an idea that is planned or closed.
    ReopenIdea {
        path: PathBuf,
        idea: IdeaId,
    },
    ReadIdea {
        path: PathBuf,
        idea: IdeaId,
    },
    /// Agree to a proposal that was shown on top of `revision`.
    Accept {
        proposal: ProposalId,
        revision: i64,
    },
    Reject {
        proposal: ProposalId,
        comment: String,
    },
    /// Leave the decision about a proposal, which was shown on top of `revision`, to the architect.
    /// The user can still decide at any time. [`Plan::handed_over`] says what comes of it.
    HandOver {
        proposal: ProposalId,
        revision: i64,
    },
    /// The same for a question that waits for the user: of a worker, the planner or an idea. It is
    /// not for approaches. [`Question::handed_over`] says what comes of it.
    ///
    /// [`Question::handed_over`]: crate::assignment::Question::handed_over
    HandOverQuestion {
        path: PathBuf,
        question: AskedId,
    },
    /// Let a task of the plan start before the task `before`, or after all others. This applies
    /// to the newest plan, whatever changed since the user saw it.
    MoveTask {
        path: PathBuf,
        task: TaskId,
        before: Option<TaskId>,
    },
    /// Keep a task of the plan from starting. The reason may be empty. Like a move, this applies
    /// to the newest plan.
    HoldTask {
        path: PathBuf,
        task: TaskId,
        reason: String,
    },
    /// Let a task that is on hold start again.
    ReleaseTask {
        path: PathBuf,
        task: TaskId,
    },
    /// Choose one of the offered models for a task that no worker has yet, or without a name the
    /// setting for workers.
    ChooseModel {
        path: PathBuf,
        task: TaskId,
        model: Option<String>,
    },
    /// Decide whether the worker shows its approach first, for a task that no worker has yet.
    SetApproachFirst {
        path: PathBuf,
        task: TaskId,
        is_wanted: bool,
    },
    /// Dissolve the group of a task, so that each of its tasks starts on its own.
    UngroupTasks {
        path: PathBuf,
        task: TaskId,
    },
    /// Attach images to a task of the plan, and take others away from it. A worker that already has
    /// the task hears about them in its next turn.
    ChangeImages {
        path: PathBuf,
        task: TaskId,
        add: Vec<NewImage>,
        remove: Vec<ImageId>,
    },
    /// Read the newest plan.
    ReadPlan {
        path: PathBuf,
    },
    /// Read what the states of tasks depend on. Unlike [`Self::Open`], this lets no work start.
    ReadStanding {
        path: PathBuf,
    },
    /// Bring the merged work into the main branch, up to the commit that the user saw. Only for
    /// the user, so agents have no call for it.
    Promote {
        path: PathBuf,
        commit: String,
    },
    /// Read which tokens the runs of a project used.
    ReadUsage {
        path: PathBuf,
    },
    /// Read what fills the context of an agent in one session.
    ReadContext {
        path: PathBuf,
        of: ContextOf,
        /// The oldest session is 0. Without a choice, it is the newest one that matters most.
        session: Option<usize>,
    },
    /// List the files on the integration branch.
    ListFiles {
        path: PathBuf,
        /// The commit of the list that the client has. If it is still the newest, no list follows.
        #[serde(default)]
        known: Option<String>,
    },
    /// Read one file from the newest commit of the integration branch.
    ReadFile {
        path: PathBuf,
        /// From the root of the repository.
        file: String,
    },
    /// List the images that agents opened. Clients read the files themselves, like those of the
    /// images that the user attached.
    ListSeen {
        path: PathBuf,
        of: SeenIn,
    },
    /// Read what connected agents have decided about questions and approaches, newest first. The
    /// reply has a portion of it.
    ListSettled {
        path: PathBuf,
        /// Only older ones than this, to go on from the last entry of a portion.
        #[serde(default)]
        before: Option<SettledId>,
    },
    /// Note which of these decisions the user has read, for all clients. They stay in the list. Only
    /// for the user, so agents have no call for it.
    MarkSettledRead {
        path: PathBuf,
        read: SettledRead,
    },
    /// Find what was written in a project.
    Search {
        path: PathBuf,
        text: String,
    },
    /// Read the whole text of something that was found, or a message with those around it.
    ReadFound {
        path: PathBuf,
        kind: Kind,
        id: i64,
    },
    /// A call from an agent, through its MCP server.
    Agent {
        token: String,
        call: AgentCall,
    },
    /// A call from an agent that the user connected, such as their own Claude session.
    Connected {
        path: PathBuf,
        call: ConnectedCall,
    },
    /// Stop all projects and exit.
    Shutdown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentCall {
    Worker(WorkerCall),
    /// A worker says where it is in its task. Not a [`WorkerCall`], because its turn goes on.
    Progress(ProgressReport),
    /// A worker noticed something outside of its task. Its turn goes on, too.
    Finding(FindingReport),
    Plan(PlanCall),
    Idea(IdeaCall),
    /// The planner or the agent of an idea wants advice. The answer starts a new turn.
    AskArchitect {
        question: String,
    },
    /// The architect decides about a proposal that the user left to it.
    DecideProposal(ProposalCall),
    /// The same for a question.
    DecideQuestion(QuestionCall),
    Review(Verdict),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectedCall {
    Plan(PlanCall),
    Talk(TalkCall),
    Read(ReadCall),
    /// Not a [`ReadCall`], because its answer takes a while.
    Wait(WaitCall),
    Control(ControlCall),
    Signed {
        /// What the program of the agent calls itself. Nobody has verified it.
        agent: String,
        call: SignedCall,
    },
}

/// What others see together with the name of the agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tool", rename_all = "snake_case")]
pub enum SignedCall {
    /// Advice for the worker of a task. Needs [`Permission::MessageWorkers`].
    MessageWorker { task: TaskId, text: String },
    /// Feedback on the draft of an idea, for the agent of the idea. Needs
    /// [`Permission::MessageIdeas`].
    SuggestIdeaChanges {
        idea: IdeaId,
        /// The draft that it is about. Refused if there is a newer one.
        revision: i64,
        text: String,
    },
    /// Anything else for the agent of an idea. Needs [`Permission::MessageIdeas`].
    TellIdea { idea: IdeaId, text: String },
    /// Something for the user to consider. It settles nothing. Only advice about finished work
    /// needs a permission, [`Permission::RecommendWorkDecisions`].
    Recommend {
        /// A question or an approach. Otherwise the next two name finished work.
        #[serde(default)]
        asked: Option<AskedId>,
        #[serde(default)]
        assignment: Option<AssignmentId>,
        /// The version that was reviewed.
        #[serde(default)]
        commit: Option<String>,
        #[serde(flatten)]
        advice: Advice,
    },
    /// Settles a question. Needs the permission for its origin.
    AnswerQuestion {
        question: AskedId,
        /// One for each part.
        answers: Vec<Answer>,
        /// For the user. Those who asked do not read it.
        reason: String,
    },
    /// Settles a version of an approach. Needs [`Permission::ApproveApproaches`].
    DecideApproach {
        approach: AskedId,
        decision: ApproachDecision,
        /// For the user. The worker does not read it.
        reason: String,
        /// What the worker has to do differently. Only if changes are requested, and then required.
        #[serde(default)]
        changes: String,
        /// To the questions of the approach. An approval needs all of them.
        #[serde(default)]
        answers: Vec<Answer>,
    },
    /// Settles finished work. Needs [`Permission::ApproveWork`] or
    /// [`Permission::RequestWorkChanges`].
    DecideWork {
        assignment: AssignmentId,
        /// The version that was reviewed. Refused if there is a newer one.
        commit: String,
        decision: ApproachDecision,
        /// For the user. The worker does not read it.
        reason: String,
        /// What the worker has to do differently. Only if changes are requested, and then required.
        #[serde(default)]
        changes: String,
    },
}

/// Also for finished work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApproachDecision {
    Approve,
    RequestChanges,
}

/// Controlling a project and its work, like the user does with the commands of the same names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tool", rename_all = "snake_case")]
pub enum ControlCall {
    PauseProject,
    ResumeProject,
    StopProject,
    /// Needs [`Permission::RetryAndCancelWork`].
    CancelWork {
        assignment: AssignmentId,
    },
    /// Needs [`Permission::RetryAndCancelWork`].
    RetryWork {
        assignment: AssignmentId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tool", rename_all = "snake_case")]
pub enum TalkCall {
    TellPlanner {
        text: String,
    },
    ReadConversation,
    /// What a worker did in its latest run.
    ReadWork {
        assignment: AssignmentId,
    },
}

/// Reading more about a project and its work. It changes nothing. `start` is where a long answer
/// goes on, in characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tool", rename_all = "snake_case")]
pub enum ReadCall {
    /// The changed files, or the diffs of some of them.
    ReadChanges {
        assignment: AssignmentId,
        #[serde(default)]
        files: Vec<String>,
        #[serde(default)]
        start: usize,
    },
    /// The latest results of the project's checks.
    ReadChecks {
        assignment: AssignmentId,
        #[serde(default)]
        start: usize,
    },
    /// Files and directories of the integration branch, or of this work.
    ReadFiles {
        assignment: Option<AssignmentId>,
        #[serde(default)]
        paths: Vec<String>,
        /// The first and the last line, counted from 1.
        from_line: Option<usize>,
        to_line: Option<usize>,
        #[serde(default)]
        start: usize,
    },
    ReadOverview,
    /// What waits for a decision, or did.
    ReadQuestions {
        task: Option<TaskId>,
        origin: Option<Origin>,
        #[serde(default)]
        state: StateFilter,
        #[serde(default)]
        start: usize,
    },
    /// The ideas in short form, newest first.
    ListIdeas {
        /// Only those in this state.
        state: Option<IdeaState>,
        #[serde(default)]
        start: usize,
    },
    /// Everything about an idea.
    ReadIdea {
        idea: IdeaId,
        /// Also all messages.
        #[serde(default)]
        conversation: bool,
        #[serde(default)]
        start: usize,
    },
    /// The revisions of an idea's draft in short form, newest first, or one of them in full.
    ReadIdeaHistory {
        idea: IdeaId,
        revision: Option<i64>,
        #[serde(default)]
        start: usize,
    },
    /// What changed between two revisions of an idea's draft.
    CompareIdeaRevisions {
        idea: IdeaId,
        /// The one before `to` if left out.
        from: Option<i64>,
        /// The newest if left out.
        to: Option<i64>,
        #[serde(default)]
        start: usize,
    },
    /// What has happened, in its order.
    ReadEvents {
        /// Only what came after it. Without one, only the newest.
        cursor: Option<Cursor>,
        /// All kinds if it is empty.
        #[serde(default)]
        kinds: Vec<EventKind>,
        task: Option<TaskId>,
        /// Only those of this idea: its drafts and its questions.
        idea: Option<IdeaId>,
    },
    /// What connected agents decided, newest first.
    ReadDecisions {
        /// Only those that are older than this one.
        before: Option<SettledId>,
        #[serde(default)]
        start: usize,
    },
}

/// Waiting until something happens, or until the time is over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaitCall {
    /// What came after it counts. Without one, only what comes after the call.
    pub cursor: Option<Cursor>,
    /// [`EventKind::RELEVANT`] if it is empty.
    #[serde(default)]
    pub kinds: Vec<EventKind>,
    pub task: Option<TaskId>,
    /// Only events of this idea: its drafts and its questions.
    pub idea: Option<IdeaId>,
    /// [`crate::events::WAIT`] if left out.
    pub seconds: Option<u64>,
}

/// Reading and changing the graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tool", rename_all = "snake_case")]
pub enum PlanCall {
    /// The newest graph without the long texts, or a whole earlier one.
    ReadPlan {
        revision: Option<i64>,
        /// Also the finished tasks of the newest graph, and not only their numbers.
        #[serde(default)]
        all: bool,
    },
    /// `decisions` also returns those about the idea of the task. Only the planner has to ask.
    ReadTask {
        task: TaskId,
        #[serde(default)]
        decisions: bool,
    },
    /// The newest revisions in short form. The fields can be combined.
    ReadHistory {
        /// Only revisions after this number.
        since: Option<i64>,
        /// Only revisions before this number.
        before: Option<i64>,
        /// Only revisions with an edit about this task.
        task: Option<TaskId>,
    },
    /// Find what was written in the project.
    Search { text: String },
    /// Look up how Choreographer works, in its own documentation. Without both, all headings.
    ReadDocumentation {
        words: Option<String>,
        /// The number of a passage, to read all of it. The words do not count then.
        passage: Option<usize>,
    },
    /// The settings that apply to the project now, and where each comes from.
    ReadSettings,
    ChangePlan {
        /// The revision that the author looked at.
        revision: i64,
        reason: String,
        /// The findings and decisions behind the change. They explain it, and never approve it.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        because_of: Vec<BecauseOf>,
        edits: Vec<Edit>,
    },
    /// Stop the work on a task, so that the task can be changed. Only for the planner.
    CancelWork { task: TaskId, reason: String },
    /// Stop the work on a task until it is resumed, and keep it. Only for the planner.
    PauseWork { task: TaskId, reason: String },
    /// Let paused work go on. Only for the planner.
    ResumeWork { task: TaskId },
    /// Tell the worker of a task something that it has to know now. Only for the planner. Connected
    /// agents have [`SignedCall::MessageWorker`].
    MessageWorker { task: TaskId, text: String },
    /// Answer the open question of a task's worker, with one text or with `answers` for all of
    /// its parts. Only for the planner.
    AnswerQuestion {
        task: TaskId,
        #[serde(default)]
        answer: String,
        #[serde(default)]
        answers: Vec<Answer>,
    },
    /// Leave the open question of a task's worker to the user. Only for the planner.
    PassOnQuestion {
        task: TaskId,
        recommendation: String,
        /// The options that the recommendation names.
        #[serde(default)]
        options: Vec<Pointer>,
    },
    /// Ask the user something. The turn goes on. Only for the planner.
    AskUser { parts: Vec<Part> },
    /// Take back a question to the user. Only for the planner.
    WithdrawQuestion { question: QuestionId },
}

/// What the agent of an idea does in its own idea. The turn goes on after each of these. It reads
/// the plan with [`PlanCall`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tool", rename_all = "snake_case")]
pub enum IdeaCall {
    AskUser {
        parts: Vec<Part>,
    },
    WithdrawQuestion {
        question: QuestionId,
    },
    RecordDecision {
        text: String,
        by: Decider,
        /// The question that it follows from.
        #[serde(default)]
        question: Option<QuestionId>,
    },
    ChangeDecision {
        decision: DecisionId,
        text: String,
        by: Decider,
    },
    RemoveDecision {
        decision: DecisionId,
    },
    /// Replaces the whole draft. Without edits, it removes the draft.
    SetDraft {
        edits: Vec<Edit>,
    },
}

/// What the architect decided about a proposal, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalCall {
    pub proposal: ProposalId,
    /// The revision of the graph that the architect looked at.
    pub revision: i64,
    pub decision: ProposalDecision,
    /// The user reads it.
    pub reason: String,
    /// What the planner should do differently. Required for a rejection.
    #[serde(default)]
    pub comment: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalDecision {
    Accept,
    Reject,
    /// The reason is then advice.
    LeaveToUser,
}

/// What the architect decided about a question, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionCall {
    pub question: AskedId,
    pub decision: QuestionDecision,
    /// One for each part if it answers, and otherwise none.
    #[serde(default)]
    pub answers: Vec<Answer>,
    /// The user and the one who asked read it.
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestionDecision {
    Answer,
    /// The reason is then advice.
    LeaveToUser,
}

/// What a reviewing agent decided. This ends its turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Verdict {
    pub approved: bool,
    /// What has to change, or why the work is fine.
    pub comment: String,
}

/// How a worker ends its turn. Progress on the way is [`AgentCall::Progress`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "tool", rename_all = "snake_case")]
pub enum WorkerCall {
    SubmitWork {
        outcome: Outcome,
        summary: String,
        /// A few sentences for the message of the commit. The settings decide whether it is used.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        commit_text: Option<String>,
        /// What should be done because of the research, and the main reason.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        decision: Option<String>,
        /// The result of each task, if the worker has several.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tasks: Vec<Member>,
    },
    AskQuestion {
        parts: Vec<Part>,
    },
    /// What the worker will do, before it changes anything. The user decides about it.
    SubmitApproach {
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        parts: Vec<Part>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Response { id: u64, result: Reply },
    Event(Box<Event>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reply", rename_all = "snake_case")]
pub enum Reply {
    Done,
    Projects {
        projects: Vec<Project>,
        /// The global color theme, for clients that have no project open.
        #[serde(default)]
        theme: Option<ThemeSetting>,
    },
    Opened(Box<Opened>),
    /// The entries of a [`Log`](crate::activity::Log).
    Activity {
        assignment: AssignmentId,
        entries: Vec<Entry>,
        /// When the last of them came, if the run has not ended. Milliseconds since the Unix epoch.
        since: Option<i64>,
    },
    Plan(Box<Plan>),
    Standing(Box<Standing>),
    Review(Box<Review>),
    Usage(Box<Spending>),
    Idea(Box<Idea>),
    Versions(Box<Versions>),
    Since(Box<Since>),
    Files(Box<FileList>),
    File(Box<FileRead>),
    Seen {
        images: Vec<SeenImage>,
    },
    Settled(Box<SettledPage>),
    /// Nothing if no agent has worked on it.
    Context {
        session: Option<Box<SessionContext>>,
    },
    /// How a promote ended. If the main branch did not move, the text says why.
    Promoted {
        has_moved: bool,
        text: String,
    },
    /// The best results for a text, grouped by kind. The client may have typed more since.
    Hits {
        text: String,
        hits: Vec<Hit>,
    },
    Found(Whole),
    /// The same for a message.
    Messages(Around),
    /// The answer to an agent's call.
    Text {
        text: String,
    },
    Error {
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    ProjectChanged {
        project: Project,
    },
    Logged {
        entry: LogEntry,
    },
    AssignmentChanged {
        assignment: Assignment,
    },
    /// Something that a worker just did, or a new state of an earlier entry with the same ID.
    Activity {
        assignment: AssignmentId,
        entry: Box<Entry>,
    },
    /// What the work has changed that this client looks at, see [`Command::LookAt`], or why that is
    /// not known. Other clients do not get it.
    SoFar {
        assignment: AssignmentId,
        changes: Result<Box<SoFar>, String>,
    },
    /// Something that the planner just did, apart from what it wrote in the conversation.
    PlannerActivity {
        line: String,
    },
    /// What the planner does from now on, until it writes a message or its turn ends.
    PlannerNow {
        now: PlannerNow,
    },
    /// The planner writes. What clients have of its text is valid up to the byte `from`, and `text`
    /// follows there. It is no message yet: the next [`Event::Chat`] of the planner replaces it.
    PlannerText {
        from: usize,
        text: String,
    },
    /// The planner opened an image that was kept.
    PlannerSaw {
        image: SeenImage,
    },
    /// An agent reported how much of the provider's limits is used. All projects share them.
    LimitsChanged {
        limits: Limits,
    },
    /// The user changed what clients need to know of the global settings.
    SettingsChanged {
        settings: ClientSettings,
    },
    PlanChanged {
        plan: Plan,
    },
    /// A new message in the conversation with the planner, or a new state of one with the same ID.
    Chat {
        message: ChatMessage,
    },
    /// A turn of the planner has started with all messages up to this one.
    PlannerRead {
        message: i64,
    },
    /// The questions of the planner that wait for the user now, oldest first.
    QuestionsChanged {
        questions: Vec<Question>,
    },
    /// An idea is new, or its short form has changed. This follows every other event of an idea,
    /// except for [`Event::IdeaNow`] and [`Event::IdeaText`].
    IdeaChanged {
        idea: IdeaSummary,
    },
    /// A new message in the conversation about an idea, or a new state of one with the same ID.
    IdeaMessage {
        idea: IdeaId,
        message: ChatMessage,
    },
    /// Like [`Event::PlannerNow`], for the agent of an idea.
    IdeaNow {
        idea: IdeaId,
        now: PlannerNow,
    },
    /// Like [`Event::PlannerText`], for the agent of an idea. The next [`Event::IdeaMessage`] of
    /// the agent replaces it.
    IdeaText {
        idea: IdeaId,
        from: usize,
        text: String,
    },
    /// The questions of an idea that wait for the user now, oldest first.
    IdeaQuestionsChanged {
        idea: IdeaId,
        questions: Vec<Question>,
    },
    /// All decisions of an idea.
    IdeaDecisionsChanged {
        idea: IdeaId,
        decisions: Vec<Decision>,
    },
    /// The new draft of an idea. A change of the plan alone does not send it, although the draft
    /// may not fit any more.
    IdeaDraftChanged {
        idea: IdeaId,
        draft: Draft,
    },
    /// A connected agent has decided something, or the user has read such decisions. A client that
    /// shows the list has to read it again.
    SettledChanged {
        /// How many the user has not read.
        unread: usize,
    },
    /// The daemon ends because a user asked for it, so clients must not start it again.
    ShuttingDown,
}

/// Everything that a client needs to show a project. Events report what changes later.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opened {
    pub project: Project,
    pub assignments: Vec<Assignment>,
    pub history: Vec<LogEntry>,
    pub plan: Plan,
    pub chat: Vec<ChatMessage>,
    /// The newest message that a turn of the planner has started with.
    pub planner_read: Option<i64>,
    /// The questions of the planner that wait for the user, also if they are older than `chat`.
    pub questions: Vec<Question>,
    /// All ideas, oldest first.
    #[serde(default)]
    pub ideas: Vec<IdeaSummary>,
    /// How many decisions of connected agents the user has not read.
    #[serde(default)]
    pub unread_settled: usize,
    /// What the planner did last in its current turn.
    pub planner_activity: Option<String>,
    pub planner_now: Option<PlannerNow>,
    /// What the planner has written of a message that is not complete.
    #[serde(default)]
    pub planner_text: String,
    pub limits: Limits,
    pub settings: ClientSettings,
}

/// What [`Known`] borrows, as it is now. No events follow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Standing {
    pub project: Project,
    pub plan: Plan,
    pub assignments: Vec<Assignment>,
}

impl Standing {
    pub fn known(&self) -> Known<'_> {
        Known {
            project: Some(&self.project),
            plan: &self.plan,
            assignments: &self.assignments,
        }
    }
}

/// The global settings for clients. They come from the daemon, so that a mistake in the file has
/// the same effect everywhere.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientSettings {
    /// The terminal tells the user when something needs them.
    pub notifications: bool,
    /// Panes slide in and out, and NEEDS YOU pulses.
    pub animations: bool,
    /// The models that can be chosen for a task.
    pub models: Vec<Offered>,
    /// Which workers show their approach first, unless the user decided it for a task.
    pub approach_first: ApproachSetting,
    /// The color theme of all projects that name none.
    #[serde(default)]
    pub theme: Option<ThemeSetting>,
    /// The panes without the focus are dimmed from the start.
    #[serde(default)]
    pub focus_mode: bool,
    /// The user's own settings have an architect. Only for older programs:
    /// [`Project::has_architect`] also knows that of the project.
    #[serde(default)]
    pub has_architect: bool,
}

/// What the planner, or the agent of an idea, does while it writes nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannerNow {
    /// The call that runs, in one line. Without one, it thinks.
    pub running: Option<String>,
    /// Milliseconds since the Unix epoch.
    pub since: i64,
}

/// The newest graph, and what waits for a decision about it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub revision: i64,
    pub graph: Graph,
    /// One entry for each task, in the same order.
    pub states: Vec<TaskState>,
    pub proposals: Vec<Proposal>,
    /// Those of the proposals that the user left to the architect, with what came of it last.
    #[serde(default)]
    pub handed_over: Vec<HandedOver>,
}

impl Plan {
    /// What the architect does or did with an open proposal. Nothing if it never had it.
    pub fn with_architect(&self, proposal: ProposalId) -> Option<&HandedOverState> {
        let mut all = self.handed_over.iter();
        let found = all.find(|handed| handed.proposal == proposal);
        found.map(|handed| &handed.state)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskState {
    pub task: TaskId,
    pub progress: Progress,
    pub readiness: Readiness,
    /// The task is ready, but waits for this one because both change the same code.
    #[serde(default)]
    pub held_back_by: Option<TaskId>,
    pub assignment: Option<AssignmentId>,
}

/// Who wrote a message in the conversation with the planner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speaker {
    User,
    Planner,
    /// The daemon reports that something happened.
    Event,
    /// An agent that the user connected.
    Mcp,
    /// Gives advice on the plan. Its messages decide nothing, except answers to questions that the
    /// user left to it, which have `closes`.
    Architect,
}

impl Speaker {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Planner => "planner",
            Self::Event => "event",
            Self::Mcp => "mcp",
            Self::Architect => "architect",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [
            Self::User,
            Self::Planner,
            Self::Event,
            Self::Mcp,
            Self::Architect,
        ]
        .into_iter()
        .find(|speaker| speaker.as_str() == text)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: i64,
    pub speaker: Speaker,
    pub text: String,
    /// Milliseconds since the Unix epoch.
    pub at: i64,
    /// What the planner asks with this message. The question has the ID of the message.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asks: Vec<Part>,
    /// The question that this message has closed: with an answer if it is from the user, a
    /// connected agent or the architect, or else because it was dismissed or withdrawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closes: Option<QuestionId>,
    /// Who answered that question. Nothing if it was closed without an answer, or if that is not
    /// known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settled_by: Option<SettledBy>,
    /// What the program of the connected agent calls itself that wrote this in an idea. It can be
    /// empty. An answer has it in `settled_by` instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The revision of the draft that the connected agent gives feedback on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<Image>,
    /// The planner was interrupted while it wrote this.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_unfinished: bool,
    /// It is a question to the architect, of the agent or of the user.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub for_architect: bool,
}

impl ChatMessage {
    /// The connected agent that wrote this in an idea by itself, and not as an answer.
    pub fn adviser(&self) -> Option<SettledBy> {
        let name = self.agent.clone()?;
        Some(SettledBy::Connected { name })
    }
}

/// A line in a project's history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogEntry {
    pub id: i64,
    pub project: ProjectId,
    /// Milliseconds since the Unix epoch.
    pub at: i64,
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn requests_are_flat_json_objects() {
        let request = Request {
            id: 7,
            command: Command::Pause { path: "/p".into() },
        };
        let value = serde_json::to_value(&request).unwrap();
        assert_eq!(value, json!({"id": 7, "command": "pause", "path": "/p"}));
        assert_eq!(serde_json::from_value::<Request>(value).unwrap(), request);
    }

    #[test]
    fn server_messages_survive_a_round_trip() {
        let entry = LogEntry {
            id: 1,
            project: ProjectId(2),
            at: 3,
            message: "opened".into(),
        };
        for message in [
            ServerMessage::Response {
                id: 1,
                result: Reply::Done,
            },
            ServerMessage::Event(Box::new(Event::Logged { entry })),
        ] {
            let line = serde_json::to_string(&message).unwrap();
            assert!(!line.contains('\n'));
            assert_eq!(
                serde_json::from_str::<ServerMessage>(&line).unwrap(),
                message
            );
        }
    }

    #[test]
    fn a_greeting_from_a_newer_version_is_still_readable() {
        let hello: Hello = serde_json::from_value(json!({"protocol": 99, "new": true})).unwrap();
        assert_eq!(hello.protocol, 99);
    }
}
