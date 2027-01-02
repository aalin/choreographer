//! What the page and its server say to each other. The TypeScript types follow from these.

use choreographer_core::activity::CallState;
use choreographer_core::assignment::{AssignmentId, Check, Weight};
use choreographer_core::board::Column;
use choreographer_core::files::FileKind;
use choreographer_core::graph::{ProposalId, TaskId};
use choreographer_core::idea::IdeaId;
use choreographer_core::image::ImageId;
use choreographer_core::limits::Level;
use choreographer_core::needs::Kind;
use choreographer_core::project::{Project, ProjectId};
use choreographer_core::question::{Answer, QuestionId};
use choreographer_core::spent::UsageKind;
use choreographer_core::state::{self, State};
use choreographer_core::times::Time;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Everything that the page may ask for. A list of its own instead of the commands of the daemon,
/// because those are also for agents and take any path. Refer to projects by their ID here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum FromPage {
    ListProjects {},
    /// Open a project and keep it open. A stopped one stays stopped.
    OpenProject {
        project: ProjectId,
    },
    PauseProject {
        project: ProjectId,
    },
    /// Let the planner write notes and go on with them in a new session.
    StartFresh {
        project: ProjectId,
    },
    /// Let a paused or stopped project go on, and open it.
    ResumeProject {
        project: ProjectId,
    },
    /// Answer all parts of a question of the planner, or of the worker on `work`.
    AnswerQuestion {
        project: ProjectId,
        work: Option<AssignmentId>,
        question: QuestionId,
        answers: Vec<Answer>,
    },
    /// Close a question of the planner without an answer.
    DismissQuestion {
        project: ProjectId,
        question: QuestionId,
    },
    /// Accept a proposal whose changes were shown for this revision of the plan.
    AcceptProposal {
        project: ProjectId,
        proposal: ProposalId,
        revision: i64,
    },
    /// The comment is for the planner, and may be empty.
    RejectProposal {
        project: ProjectId,
        proposal: ProposalId,
        comment: String,
    },
    /// Approve this version, with an answer to each of its questions.
    ApproveApproach {
        project: ProjectId,
        work: AssignmentId,
        version: u32,
        answers: Vec<Answer>,
    },
    /// Say what has to be different in this version. Answers can be missing.
    CommentApproach {
        project: ProjectId,
        work: AssignmentId,
        version: u32,
        comment: String,
        answers: Vec<Answer>,
    },
    /// Read the changes of finished work. They are too large for the live connection.
    ReadReview {
        project: ProjectId,
        work: AssignmentId,
    },
    /// Read what the plan says about a task, and how its work goes.
    ReadTask {
        project: ProjectId,
        task: TaskId,
    },
    /// Read where the graph has the tasks and the lines between them.
    ReadGraph {
        project: ProjectId,
        finished: bool,
    },
    /// Read what the agents used, for the graphs.
    ReadUsage {
        project: ProjectId,
        /// The name of the time zone of the device, such as "Europe/Berlin". Days begin there.
        zone: String,
    },
    /// Read the newest decisions of connected agents, or those before this one.
    ReadSettled {
        project: ProjectId,
        before: Option<i64>,
    },
    /// Mark a decision as read, or also all that are older.
    MarkSettledRead {
        project: ProjectId,
        decision: i64,
        and_older: bool,
    },
    /// List the files on the integration branch.
    ListFiles {
        project: ProjectId,
        /// The commit of the list that the page has.
        known: Option<String>,
    },
    /// Read one of them, in the newest commit.
    ReadFile {
        project: ProjectId,
        /// Exactly as in [`ListedFile::path`].
        path: String,
    },
    /// Read the newest output of the work on a task, in short.
    ReadOutput {
        project: ProjectId,
        work: AssignmentId,
        /// The entries that were running in the last answer. They are in the next one, too,
        /// also if they are not among the newest any more.
        #[serde(default)]
        running: Vec<String>,
    },
    /// Read some of the entries before this one, in short.
    ReadOlderOutput {
        project: ProjectId,
        work: AssignmentId,
        before: String,
    },
    /// Read everything about one entry.
    ReadEntry {
        project: ProjectId,
        work: AssignmentId,
        entry: String,
    },
    /// Read what is new in this commit since the user last decided about another version.
    ReadSince {
        project: ProjectId,
        work: AssignmentId,
        commit: String,
    },
    /// Merge the work, exactly as it was shown in this commit.
    ApproveWork {
        project: ProjectId,
        work: AssignmentId,
        commit: String,
    },
    /// Send the work back to its worker, with at least one comment.
    RequestChanges {
        project: ProjectId,
        work: AssignmentId,
        commit: String,
        /// About the work as a whole. May be empty if there are others.
        comment: String,
        /// On what was shown in this commit.
        placed: Vec<PlacedComment>,
        /// On earlier versions of the work.
        earlier: Vec<EarlierComment>,
    },
    /// Cancel finished work, and put its tasks on hold. The reason may be empty.
    RejectWork {
        project: ProjectId,
        work: AssignmentId,
        reason: String,
    },
    /// Let failed work go on.
    RetryWork {
        project: ProjectId,
        work: AssignmentId,
    },
    /// Cancel failed work. Its branch is kept.
    CancelWork {
        project: ProjectId,
        work: AssignmentId,
    },
    /// Begin an idea with its first message. The text may be empty if there are images. The answer
    /// is [`ToPage::IdeaStarted`].
    StartIdea {
        project: ProjectId,
        text: String,
        /// The tokens of [`ToPage::Uploaded`].
        #[serde(default)]
        images: Vec<String>,
    },
    /// The same for the agent of an idea that is open.
    TellIdea {
        project: ProjectId,
        idea: IdeaId,
        text: String,
        #[serde(default)]
        images: Vec<String>,
    },
    /// Answer all parts of an open question of an idea.
    AnswerIdea {
        project: ProjectId,
        idea: IdeaId,
        question: QuestionId,
        answers: Vec<Answer>,
    },
    /// Close a question of an idea without an answer.
    DismissIdeaQuestion {
        project: ProjectId,
        idea: IdeaId,
        question: QuestionId,
    },
    /// Let the agent of an idea decide everything that is open.
    DecideRest {
        project: ProjectId,
        idea: IdeaId,
    },
    /// Put the draft into the plan that was shown with this mark.
    PlanIdea {
        project: ProjectId,
        idea: IdeaId,
        /// That of [`IdeaDraft::mark`].
        draft: String,
    },
    CloseIdea {
        project: ProjectId,
        idea: IdeaId,
    },
    /// Go on with an idea that is planned or closed.
    ReopenIdea {
        project: ProjectId,
        idea: IdeaId,
    },
    /// Stop the architect in the conversation about this idea, or else in the one with the planner.
    StopArchitect {
        project: ProjectId,
        idea: Option<IdeaId>,
        /// When the question was asked that the user saw. Another one is not stopped.
        since: i64,
    },
    /// Leave the decision about this to the architect. The user can still decide.
    HandOver {
        project: ProjectId,
        what: Handed,
    },
    /// Stop the architect, which decides about this. Everything else that it has in the same
    /// conversation stops, too.
    TakeBack {
        project: ProjectId,
        what: Handed,
        /// Since when it had the decision that the user saw. Another one is not stopped.
        since: i64,
    },
    /// Write to the planner. The text may be empty if there are images.
    TellPlanner {
        project: ProjectId,
        text: String,
        /// The tokens of [`ToPage::Uploaded`].
        #[serde(default)]
        images: Vec<String>,
    },
}

/// What the architect can decide for the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Handed {
    Proposal {
        id: ProposalId,
        /// That of the plan on which the user saw it.
        revision: i64,
    },
    /// Without work, it is of the planner.
    Question {
        work: Option<AssignmentId>,
        id: QuestionId,
    },
    IdeaQuestion {
        idea: IdeaId,
        id: QuestionId,
    },
}

/// Which image to read. The answer is its content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReadImage {
    /// One that the user sent, in the conversation with the planner or about an idea.
    Sent { project: ProjectId, image: ImageId },
    /// One that an agent opened.
    Seen { project: ProjectId, file: String },
}

/// Which image of the repository to read, as it is on the integration branch. The answer is its
/// content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct ReadFileImage {
    pub project: ProjectId,
    /// From the root of the repository.
    pub path: String,
}

/// A comment on a [`ChangedFile`] or one of its lines, named by their positions from 0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct PlacedComment {
    pub file: usize,
    /// Nothing for the whole file.
    pub line: Option<usize>,
    pub text: String,
    /// The positions are those in [`ToPage::Since`], and not in [`ToPage::Review`].
    #[serde(default)]
    pub is_new: bool,
}

/// A comment that stays with its old place, because the work is different now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct EarlierComment {
    /// The name of the file.
    pub file: String,
    /// Like [`Line::number`]. Nothing for the whole file.
    pub number: Option<usize>,
    pub is_removed: bool,
    pub text: String,
}

/// What the page asks about the notifications of its device. The answer is
/// [`ToPage::Notifications`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum AskNotifications {
    Read {},
    /// Also if the browser has another subscription now.
    TurnOn {
        subscription: Subscription,
    },
    TurnOff {},
    /// Send a test, and answer when the push service has.
    Test {},
    /// Send a test after a while, and answer at once.
    TestLater {},
}

/// Where the push service of a browser takes messages for us, and the keys to encrypt them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Subscription {
    pub endpoint: String,
    /// `p256dh` in the browser.
    pub public_key: String,
    /// `auth` in the browser.
    pub secret: String,
}

/// What the server knows about the notifications of a device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Notifications {
    /// Our public key. A subscription for another one is useless.
    pub key: String,
    /// Where it sends to. Nothing if they are off.
    pub endpoint: Option<String>,
    pub test: NotificationTest,
}

/// How the last test went. Nobody but the user knows whether it has arrived.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NotificationTest {
    /// There was none for a while.
    None {},
    Waiting {},
    /// By the push service.
    Accepted {},
    /// The push service does not know the subscription any more, so it was removed.
    Ended {},
    Failed {
        message: String,
    },
}

/// What the live connection is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Live {
    /// A project that was opened before, or none for the list of all.
    pub project: Option<ProjectId>,
    /// Only the conversation about this idea of the project, beside the connection for the project.
    #[serde(default)]
    pub idea: Option<IdeaId>,
}

/// What the page gets, as the answer to a request or through the live connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToPage {
    Projects {
        projects: Vec<Project>,
    },
    /// What waits for the user in all projects that the server has open, whatever the page shows.
    Waiting {
        /// Also those where nothing waits, so that the page can tell "nothing" from "unknown".
        projects: Vec<Waiting>,
    },
    /// A project with the small part that changes often.
    Project {
        project: Box<Project>,
        /// Nothing for a stopped project, and until the server has opened it.
        overview: Option<Overview>,
    },
    /// The large part of an open project, which changes rarely.
    Tasks {
        sections: Vec<Section>,
    },
    /// Which task and other work of the sections is where on the board. It comes after them.
    Board {
        /// From left to right.
        columns: Vec<BoardColumn>,
        /// The one to look at first.
        first: Column,
    },
    /// Another number says that [`FromPage::ReadGraph`] has another answer now.
    GraphMark {
        mark: u32,
    },
    /// What is left of the subscription's limits, for all projects. Empty if nothing is known.
    Limits {
        windows: Vec<LimitWindow>,
    },
    /// What connected agents decided in an open project, in short. It never waits for the user.
    Decisions {
        /// How many the user has not read.
        unread: usize,
        /// There are some, also if all are read.
        has_any: bool,
        /// Another number says that [`FromPage::ReadSettled`] has another answer now.
        mark: u32,
        /// The approaches whose newest version a connected agent decided about.
        approaches: Vec<DecidedApproach>,
    },
    /// All ideas of a project, in their order. Also of one that was stopped while it was open.
    Ideas {
        ideas: Vec<ListedIdea>,
    },
    /// What the agents of ideas do that work now.
    IdeaWork {
        working: Vec<WorkingIdea>,
    },
    /// The questions that wait for the user in the idea of this connection.
    IdeaQuestions {
        questions: Vec<OpenQuestion>,
    },
    /// What was decided in the idea of this connection, the oldest first.
    IdeaDecisions {
        decisions: Vec<IdeaDecision>,
    },
    /// The draft of the idea of this connection.
    IdeaDraft {
        /// Nothing if there is none that could go into the plan.
        draft: Option<IdeaDraft>,
        /// The tasks of the plan that came from this idea.
        planned: Vec<PlannedTask>,
    },
    /// The answer to [`FromPage::StartIdea`].
    IdeaStarted {
        idea: IdeaId,
    },
    /// All questions of an open project that can be answered on the page. They come before the
    /// project that names them.
    Questions {
        questions: Vec<OpenQuestion>,
    },
    /// All proposals of an open project. Like the approaches, they come before the project, as the
    /// questions do.
    Proposals {
        proposals: Vec<OpenProposal>,
    },
    /// All approaches that wait for a decision.
    Approaches {
        approaches: Vec<OpenApproach>,
    },
    /// All finished work that waits for a decision, without its changes.
    Reviews {
        reviews: Vec<OpenReview>,
    },
    /// All work that has failed.
    Failures {
        failures: Vec<OpenFailure>,
    },
    /// The answer to [`FromPage::ReadReview`].
    Review {
        /// Any later change of the work gives it another one.
        commit: String,
        /// Failed ones first.
        checks: Vec<Check>,
        /// Such as "3 files, 12 lines added, 4 removed".
        total: String,
        files: Vec<ChangedFile>,
        /// The user has decided about another version before, so [`FromPage::ReadSince`] may have
        /// something.
        was_reviewed: bool,
        /// The files of the images that agents opened for this work, the newest first. [`ReadImage`]
        /// gets their content.
        images: Vec<String>,
    },
    /// The answer to [`FromPage::ReadSince`].
    Since {
        commit: String,
        /// Nothing if there is nothing to compare.
        changes: Option<NewChanges>,
    },
    /// The answer to [`FromPage::ReadTask`].
    Task {
        details: Box<TaskDetails>,
    },
    /// The answer to [`FromPage::ReadSettled`].
    Settled {
        /// The newest first.
        entries: Vec<Decision>,
        /// There are older ones.
        has_more: bool,
    },
    /// The answer to [`FromPage::ReadGraph`]. The page has the titles and states already.
    Graph {
        graph: Arrangement,
    },
    /// The answer to [`FromPage::ReadUsage`].
    Usage {
        spent: Box<Spent>,
    },
    /// The answer to [`FromPage::ReadOutput`] and [`FromPage::ReadOlderOutput`].
    Output {
        /// Without a gap, the newest one last.
        entries: Vec<Entry>,
        /// Older ones that were running, as they are now.
        changed: Vec<Entry>,
        /// The oldest one that the page can ask for.
        first: Option<String>,
    },
    /// The answer to [`FromPage::ReadEntry`].
    Entry {
        /// Nothing if the daemon does not have the entry any more.
        whole: Option<Box<Whole>>,
        /// That of the entry, see [`Entry::version`].
        version: Option<u32>,
    },
    /// What is new in the conversation with the planner, after everything else of an open project.
    /// Or in that about an idea, where the planner is the agent of the idea.
    /// It is one message, so that what the planner has written takes the place of the text that
    /// has grown at the same moment.
    Conversation {
        /// All messages, or only those that are new or have changed.
        messages: Vec<Message>,
        /// The same for the images that the planner opened, in this order.
        seen: Vec<SeenPicture>,
        is_all: bool,
        /// The planner has started a turn with all messages up to this one.
        read: i64,
        /// What the planner does, if it works and writes nothing.
        does: Option<String>,
        writing: Box<Writing>,
        /// Nothing if the planner has no session, so that it starts fresh anyway.
        session: Option<Box<SessionState>>,
        /// When the question was asked that the architect has not answered yet, in milliseconds
        /// since the Unix epoch.
        architect_since: Option<i64>,
    },
    /// The color theme for the pages of a project, or for the list. Without the daemon, the page
    /// gets none and keeps the last one.
    Theme {
        theme: Theme,
    },
    /// Whether the user can write to the architect, before everything else of an open project. And
    /// why it does not get a message, in the words of the core, see
    /// [`refusal`](choreographer_core::to_architect::refusal).
    Architect {
        is_there: bool,
        not_set_up: String,
        no_question: String,
        still_asked: String,
    },
    /// The server keeps an image for a while, for a message that names this token.
    Uploaded {
        token: String,
        /// How the conversation will call it.
        name: String,
    },
    /// The answer to [`FromPage::ListFiles`].
    Files {
        list: FileList,
    },
    /// The answer to [`FromPage::ReadFile`].
    File {
        file: OpenFile,
    },
    /// The answer to [`AskNotifications`].
    Notifications {
        state: Notifications,
    },
    /// The daemon did what was asked. What follows from it comes through the live connection.
    Done {},
    NoDaemon {
        reason: NoDaemon,
    },
    /// The daemon could not do what was asked.
    Failed {
        message: String,
    },
}

/// Which colors the page has while the phone is in light and in dark mode. Nothing is the look of
/// `base.css`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Theme {
    /// The project names it. Otherwise it is also that of the list, and of all others that name
    /// none.
    pub is_of_project: bool,
    pub light: Option<Look>,
    pub dark: Option<Look>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Look {
    /// For the parts of the browser, such as scroll bars.
    pub is_light: bool,
    /// The values of the variables in `base.css`, by their names without `--`.
    pub colors: BTreeMap<String, String>,
}

/// Something that was settled in the discussion of an idea.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct IdeaDecision {
    pub text: Vec<Block>,
    /// Such as "you".
    pub who: String,
}

/// The milestones and tasks that an idea would add to the plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct IdeaDraft {
    /// Another one says that the draft is another one.
    pub mark: String,
    /// Why it does not fit the plan any more.
    pub misfit: Option<String>,
    pub parts: Vec<DraftPart>,
}

/// A milestone or task of a draft.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DraftPart {
    /// Stays the same when the agent changes it. Nobody sees it.
    pub key: String,
    /// Another one says that the user would see a difference.
    pub mark: String,
    /// Nothing for a milestone.
    pub number: Option<usize>,
    pub title: String,
    /// Such as "milestone Checkout".
    pub milestone: Option<String>,
    pub after: Vec<After>,
    pub text: Vec<Block>,
}

/// What a task of a draft comes after.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum After {
    /// A task of the same draft.
    Draft {
        number: usize,
    },
    Plan {
        task: TaskId,
    },
    Missing {},
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PlannedTask {
    pub task: TaskId,
    pub title: String,
}

/// An idea in the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ListedIdea {
    pub id: IdeaId,
    pub title: String,
    pub status: IdeaStatus,
    /// The user has to do something, apart from reading an answer.
    pub waits: bool,
    /// Milliseconds since the Unix epoch, like the next.
    pub changed_at: i64,
    /// When an agent wrote last. If that is not known exactly, it is later. The device knows what
    /// its user has read.
    pub answered_at: i64,
    /// Why the agent failed. It then waits until the user writes again.
    pub problem: Option<String>,
    /// How many groups of questions wait for the user, without those that the architect decides.
    pub questions: usize,
    pub decisions: usize,
    /// How many tasks of the plan came from it.
    pub planned: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct WorkingIdea {
    pub id: IdeaId,
    /// What its agent does, in a few words such as "writes".
    pub words: String,
}

/// `ideas.tsx` has the words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum IdeaStatus {
    /// [`ToPage::IdeaWork`] says what it does.
    Works,
    /// The agent goes on when the architect has answered.
    AsksArchitect,
    Failed,
    Asks,
    Draft,
    Open,
    Planned,
    Closed,
}

/// What the planner writes now. The text grows, so its first blocks rarely change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Writing {
    /// How many blocks of what the page has stay. The others are replaced by `blocks`.
    pub keep: usize,
    pub blocks: Vec<Block>,
}

/// A message in the conversation with the planner. Later ones have a higher ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Message {
    pub id: i64,
    pub from: Author,
    /// Which connected agent answered a question with it, or wrote it in an idea. It takes the place
    /// of the name.
    pub who: Option<String>,
    /// Milliseconds since the Unix epoch.
    pub at: i64,
    /// Empty if the message asks something.
    pub text: Vec<Block>,
    /// What the planner asks with this message. The question has the ID of the message.
    pub asks: Vec<Asked>,
    /// The question that this message answers, if that is not the message before it.
    pub answers: Option<String>,
    /// It is a question to the architect.
    pub for_architect: bool,
    pub images: Vec<Picture>,
    /// The planner was interrupted while it wrote this.
    pub is_unfinished: bool,
    /// What the user wrote, so that the page recognises what it has sent.
    pub source: Option<String>,
}

/// An image that the planner opened. [`ReadImage`] gets its content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SeenPicture {
    /// The planner can open the same file several times.
    pub id: String,
    pub file: String,
    /// The ID of the newest message at that time, or 0.
    pub after: i64,
}

/// An image of a message. [`ReadImage`] gets its content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Picture {
    pub id: ImageId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Author {
    User {},
    Planner {},
    /// An agent that the user connected.
    Agent {},
    Architect {},
    /// The daemon reports something. The icon says how it went, if that is known.
    Report {
        icon: Option<Icon>,
    },
}

/// One of the questions in a message, in short. [`OpenQuestion`] has everything.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Asked {
    pub text: Vec<Block>,
    pub options: Vec<AskedOption>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AskedOption {
    pub title: Vec<Block>,
    pub is_recommended: bool,
}

/// The last report about a limit. It counts until the window resets, which the page notices itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct LimitWindow {
    /// Such as "5h".
    pub name: String,
    /// In percent. Nothing if the provider has not said it.
    pub left: Option<u8>,
    /// Nothing is left, whatever the number says.
    pub is_reached: bool,
    /// The same in words, such as "61% left".
    pub words: String,
    pub level: LimitLevel,
    /// In milliseconds since the Unix epoch, like the next.
    pub resets_at: Option<i64>,
    pub reported_at: i64,
}

/// The same names as `Kind` in `status.ts`, which has the colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum LimitLevel {
    Good,
    Warning,
    Bad,
    Quiet,
}

impl From<Level> for LimitLevel {
    fn from(level: Level) -> Self {
        match level {
            Level::Good => Self::Good,
            Level::Low => Self::Warning,
            Level::Critical => Self::Bad,
            Level::Unknown => Self::Quiet,
        }
    }
}

/// Whether the planner can go on in a new session, with the texts of the core.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SessionState {
    /// It goes on until the user agrees to this question.
    GoesOn { question: String },
    /// The fresh start follows after the current turn, which these words say.
    Waits { words: String },
    /// The planner writes its notes.
    StartsFresh {},
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Waiting {
    pub project: ProjectId,
    pub name: String,
    /// The same as in [`Overview::needs`].
    pub needs: Vec<Need>,
    /// The same as in [`Overview::with_architect`].
    pub with_architect: Vec<Need>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Overview {
    /// The most important first.
    pub needs: Vec<Need>,
    /// What the architect decides now, and since when. It does not wait for the user. Questions of
    /// ideas are not there, because the ideas have them.
    pub with_architect: Vec<Need>,
    /// Those that run now.
    pub agents: Vec<Agent>,
}

/// What the page draws for a state or for something that waits for the user. `icons.tsx` has the
/// drawings and their colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum Icon {
    Working,
    AgentReviews,
    Merging,
    /// Somebody put it on hold or paused it.
    OnHold,
    /// Other tasks come first.
    ComesAfter,
    /// Nothing but a free worker is missing, or that the project goes on.
    WaitsForTurn,
    NeedsInstructions,
    Done,
    Cancelled,
    // What needs the user has the same icon as a state and as a card.
    Answer,
    Approach,
    Review,
    Failed,
    // These are only cards.
    Plan,
    Planner,
    Idea,
    Draft,
    Warning,
}

impl From<&State> for Icon {
    fn from(state: &State) -> Self {
        match state {
            State::OnHold(_) | State::WorkPaused(_) | State::WorkPausing => Self::OnHold,
            State::BehindHold(_) | State::Blocked(_) | State::HeldBack(_) => Self::ComesAfter,
            State::NeedsInstructions | State::PlannerPrepares => Self::NeedsInstructions,
            // The first three have to be the same: a paused project would change many stops.
            State::WaitsForWorker
            | State::Paused
            | State::CannotStart
            | State::LimitReached(_)
            | State::ReviewLimitReached(_)
            | State::WaitsForReviewer
            | State::WaitsForMerge => Self::WaitsForTurn,
            State::Working
            | State::PreparesApproach
            | State::ResolvesConflicts
            | State::FixesChecksAfterMerge
            | State::FixesCheck
            | State::AsksPlanner
            | State::ArchitectDecides => Self::Working,
            State::AgentReviews => Self::AgentReviews,
            State::NeedsAnswer => Self::Answer,
            State::NeedsApproval => Self::Approach,
            State::NeedsReview => Self::Review,
            State::Merging => Self::Merging,
            State::Done => Self::Done,
            State::Failed => Self::Failed,
            State::Cancelled => Self::Cancelled,
        }
    }
}

impl From<Kind> for Icon {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Proposal => Self::Plan,
            Kind::PlannerQuestion => Self::Planner,
            Kind::IdeaQuestion => Self::Idea,
            Kind::IdeaDraft => Self::Draft,
            Kind::Question => Self::Answer,
            Kind::Approach => Self::Approach,
            Kind::Review => Self::Review,
            Kind::Failure => Self::Failed,
        }
    }
}

/// A part of the words of a state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Words {
    Text { text: String },
    Tasks { tasks: Vec<TaskId> },
}

impl From<state::Words> for Words {
    fn from(words: state::Words) -> Self {
        match words {
            state::Words::Text(text) => Self::Text { text },
            state::Words::Tasks(tasks) => Self::Tasks { tasks },
        }
    }
}

/// Something that waits for the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Need {
    pub icon: Icon,
    pub words: String,
    /// The tasks of the work that it is about. Often none.
    pub tasks: Vec<TaskId>,
    pub title: String,
    /// What the user decides about. A note about the project has none.
    pub about: Option<About>,
    /// Since when it waits, in milliseconds since the Unix epoch. Nothing if that is not known.
    pub since: Option<i64>,
}

/// How long something takes. Nobody has to ask again while it counts up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Elapsed {
    /// It counts up from here, in milliseconds since the Unix epoch.
    Since { at: i64 },
    /// It stays the same, such as "took 3h 5m".
    Over { words: String },
}

impl From<Time> for Elapsed {
    fn from(time: Time) -> Self {
        match time {
            Time::Since(at) => Self::Since { at },
            // That does not depend on the time now.
            Time::Took(_) => Self::Over {
                words: time.words(0),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum About {
    Proposal {
        id: ProposalId,
    },
    /// One of [`ToPage::Questions`]. Without work, it is of the planner. Workers number theirs
    /// separately.
    Question {
        work: Option<AssignmentId>,
        id: QuestionId,
    },
    Idea {
        id: IdeaId,
        /// It is about its draft, and not about its questions.
        has_draft: bool,
    },
    /// One of [`ToPage::Approaches`].
    Approach {
        id: AssignmentId,
        version: u32,
    },
    /// One of [`ToPage::Reviews`].
    Review {
        id: AssignmentId,
    },
    /// One of [`ToPage::Failures`].
    Work {
        id: AssignmentId,
    },
}

/// A change of the plan that waits for the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct OpenProposal {
    pub id: ProposalId,
    /// Such as "The planner proposes".
    pub who: String,
    pub reason: Vec<Block>,
    /// The findings and decisions behind it, a line for each.
    pub causes: Vec<String>,
    /// The revision of the plan on which `changes` build.
    pub revision: i64,
    /// Why it does not fit the plan any more. Then it can only be rejected.
    pub problem: Option<String>,
    /// What is new comes first, and what is removed last.
    pub changes: Vec<Change>,
    pub architect: Option<WithArchitect>,
}

/// What came of it that the user left a decision to the architect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WithArchitect {
    Deciding {
        /// Milliseconds since the Unix epoch.
        since: i64,
        /// To take it back also stops something else.
        stops_more: bool,
    },
    /// The user decides, with this advice.
    LeftToUser { advice: Vec<Block> },
    /// There is no decision, so the user decides.
    Failed { why: String },
}

/// A milestone or task that is different afterwards.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Change {
    pub kind: ChangeKind,
    /// Nothing for a milestone.
    pub task: Option<TaskId>,
    pub title: String,
    pub details: Vec<ChangeDetail>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Added,
    Changed,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChangeDetail {
    Line {
        text: String,
    },
    Text {
        /// Such as "Instructions". The description has none.
        name: Option<String>,
        text: Vec<Block>,
        /// The text that it replaces. Empty if there was none.
        old: Vec<Block>,
    },
}

/// What the worker did since the user last decided, without what others merged in between.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct NewChanges {
    /// Like that of a review.
    pub total: String,
    /// Empty if nothing differs.
    pub files: Vec<ChangedFile>,
    /// The files that also show how the work was fitted to the merged work, with conflict markers.
    pub conflicts: Vec<String>,
}

/// One version of what a worker wants to do. It never changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct OpenApproach {
    pub work: AssignmentId,
    pub version: u32,
    /// The title of the work.
    pub from: String,
    pub tasks: Vec<TaskId>,
    pub text: Vec<Block>,
    /// What connected agents recommend for all of it.
    pub advice: Vec<Advice>,
    /// Often none.
    pub parts: Vec<QuestionPart>,
}

/// What is always known of finished work. Another version of the work can have the same.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct OpenReview {
    pub work: AssignmentId,
    /// The title of the work.
    pub from: String,
    /// A rejection puts them on hold.
    pub tasks: Vec<TaskId>,
    pub why: Option<WhyToLook>,
    /// Of the worker, because of its research. Often empty.
    pub decision: Vec<Block>,
    pub summary: Vec<Block>,
    /// What the worker suggests for the documentation. Often none.
    pub suggestions: Vec<Suggested>,
    /// Only for a group: what became of each task.
    pub results: Vec<TaskOutcome>,
    /// What the worker has read during the work, the oldest first.
    pub told: Vec<Told>,
    /// What connected agents recommend about its newest version, the oldest first.
    pub advice: Vec<WorkAdvice>,
    /// The last times that connected agents sent it back, the newest first.
    pub sent_back: Vec<SentBack>,
}

/// What a worker suggests for a document of the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Suggested {
    pub title: String,
    pub details: Vec<Block>,
}

/// What a connected agent recommends about finished work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct WorkAdvice {
    /// The version that it is about. The page can still show an older one.
    pub commit: String,
    pub advice: Advice,
}

/// A connected agent requested changes of an earlier version of finished work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SentBack {
    /// Such as "Codex, a connected agent, sent this work back before".
    pub words: String,
    pub changes: Vec<Block>,
    /// Too long to be shown at once.
    pub is_long: bool,
}

/// Work that has failed. The user lets it try again or cancels it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct OpenFailure {
    pub work: AssignmentId,
    /// The title of the work.
    pub from: String,
    pub tasks: Vec<TaskId>,
    /// Empty if nobody has said it.
    pub reason: Vec<Block>,
}

/// Why the user has to look at the work, maybe again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct WhyToLook {
    pub text: String,
    pub weight: Weight,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct TaskOutcome {
    pub task: TaskId,
    /// Empty if the plan does not have it any more.
    pub title: String,
    pub icon: Icon,
    /// Such as "not done".
    pub words: String,
    /// Can be empty.
    pub reason: String,
}

/// A message to the worker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Told {
    pub who: String,
    pub text: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ChangedFile {
    pub name: String,
    pub added: usize,
    pub removed: usize,
    pub lines: Vec<Line>,
}

/// The files on the integration branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FileList {
    /// No work was merged yet.
    NoBranch {},
    /// The list that the page has is still the newest.
    Unchanged {},
    Files {
        commit: String,
        /// Folders follow from the paths.
        files: Vec<ListedFile>,
        /// How many more there are.
        left_out: usize,
        roots: Roots,
    },
}

/// Where the files are on the computer, because agents often write whole paths. All end with `/`.
/// Symbolic links can give each of them two names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Roots {
    pub projects: Vec<String>,
    /// What contains the worktrees of the project, each in a directory of its own.
    pub worktrees: Vec<String>,
}

/// There can be many thousand, so what is usual is left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ListedFile {
    /// From the root of the repository. Only to ask for the file, because it can contain anything.
    pub path: String,
    /// The path to show, with as many parts, if it is not the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub shown: Option<String>,
    /// Nothing for a normal file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub kind: Option<FileKind>,
}

/// A file of the integration branch that the user reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct OpenFile {
    /// Its path, to show.
    pub name: String,
    pub commit: Option<String>,
    /// In bytes. Only files and links have one.
    pub size: Option<u64>,
    pub content: FileContent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FileContent {
    Text {
        lines: Vec<CodeLine>,
        /// How else it can be shown.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        drawn: Option<Drawn>,
    },
    /// The page asks for its content with [`ReadFileImage`].
    Image {},
    TooLarge {},
    /// Neither a text nor an image.
    Binary {},
    /// A symbolic link, which is not followed.
    Link {
        target: String,
    },
    Submodule {
        commit: String,
    },
    /// There is no such file, or not any more.
    Missing {},
}

/// What a text describes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Drawn {
    Markdown {
        blocks: Vec<Block>,
    },
    /// The page asks for its content with [`ReadFileImage`], and only draws it in an `<img>`.
    Svg {},
}

/// Its position says its number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct CodeLine {
    pub text: String,
    /// The same as [`Line::looks`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub looks: Option<Vec<usize>>,
}

/// Its file, its number and whether it was removed say which line this is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Line {
    pub kind: LineKind,
    /// In the new file, or in the old one if it was removed.
    pub number: Option<usize>,
    pub text: String,
    /// The colors of the text from its start: how many UTF-16 units, then their look, and so on.
    /// The rest is plain. For the looks, see `looks` in `review.rs`. Numbers alone, because there
    /// can be many thousand lines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub looks: Option<Vec<usize>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum LineKind {
    Hunk,
    Added,
    Removed,
    Context,
    /// What git says about the file, such as a new mode.
    Note,
}

/// Never changes into another question, but a recommendation can come later, or the architect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct OpenQuestion {
    /// Nothing if the planner asks.
    pub work: Option<AssignmentId>,
    pub id: QuestionId,
    /// The planner, or the title of the work.
    pub from: String,
    pub tasks: Vec<TaskId>,
    /// All of them are answered together.
    pub parts: Vec<QuestionPart>,
    pub architect: Option<WithArchitect>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct QuestionPart {
    pub text: Vec<Block>,
    /// A recommendation that is about no single option.
    pub note: Option<Recommendation>,
    /// What connected agents recommend, as far as it is about no single option.
    pub advice: Vec<Advice>,
    /// Without any, the answer is a text.
    pub options: Vec<QuestionOption>,
    /// Several options can be chosen together.
    pub multiple: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct QuestionOption {
    pub title: Vec<Block>,
    pub explanation: Vec<Block>,
    pub recommendations: Vec<Recommendation>,
    pub advice: Vec<Advice>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Recommendation {
    /// Such as "The planner recommends".
    pub who: String,
    /// Can be empty.
    pub reason: Vec<Block>,
}

/// What a connected agent recommends. It is no [`Recommendation`], so that nobody takes it for the
/// opinion of the worker or the planner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Advice {
    /// Such as "Codex, a connected agent, recommends".
    pub who: String,
    /// An answer in own words, or what has to be different. Often empty.
    pub what: Vec<Block>,
    /// Can be empty.
    pub reason: Vec<Block>,
}

/// An approach that does not wait any more, because a connected agent decided about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DecidedApproach {
    pub work: AssignmentId,
    pub version: u32,
    /// Such as "Codex, a connected agent, approved this approach."
    pub words: String,
}

/// The same with everything about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SettledApproach {
    pub version: u32,
    pub words: String,
    pub text: Vec<Block>,
    /// Empty if it was approved.
    pub comment: Vec<Block>,
    /// Often empty.
    pub answers: Vec<Block>,
}

/// A question of a worker that a connected agent answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AnsweredBy {
    /// Such as "Answered by Codex, a connected agent".
    pub words: String,
    /// Milliseconds since the Unix epoch.
    pub at: i64,
    pub question: Vec<Block>,
    pub answer: Vec<Block>,
    pub reason: Vec<Block>,
}

/// Finished work that a connected agent approved or sent back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ReviewedBy {
    /// Such as "Approved by Codex, a connected agent".
    pub words: String,
    /// Milliseconds since the Unix epoch.
    pub at: i64,
    /// Empty if it was approved.
    pub changes: Vec<Block>,
    pub reason: Vec<Block>,
}

/// What a connected agent decided. Texts that it does not have are empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Decision {
    /// Higher numbers are newer.
    pub id: i64,
    /// Such as "Codex, a connected agent".
    pub who: String,
    /// Milliseconds since the Unix epoch.
    pub at: i64,
    /// More than one only for a group. None if it is about no work.
    pub tasks: Vec<TaskId>,
    /// The idea that it is about.
    pub idea: Option<IdeaId>,
    /// The title of the work, or what else it is about.
    pub about: String,
    /// Only for an approach, such as "Approved the approach, version 2", and for finished work.
    pub decided: Option<String>,
    /// What has to be different in the approach.
    pub comment: Vec<Block>,
    /// What has to be different in the finished work.
    pub changes: Vec<Block>,
    pub question: Vec<Block>,
    pub answer: Vec<Block>,
    /// There is more than one question.
    pub has_several: bool,
    pub reason: Vec<Block>,
    pub is_read: bool,
}

/// A part of a text in Markdown, see `markdown.rs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    Paragraph {
        content: Vec<Inline>,
    },
    Heading {
        /// From 1 to 6.
        level: u8,
        content: Vec<Inline>,
        /// What an [`Inline::Place`] calls it. Only in a file.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(test, ts(optional))]
        id: Option<String>,
    },
    Code {
        text: String,
    },
    Quote {
        blocks: Vec<Block>,
    },
    List {
        items: Vec<ListItem>,
    },
    Table {
        head: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
    },
    Rule {},
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ListItem {
    /// Nothing in a list without numbers.
    pub number: Option<u64>,
    pub blocks: Vec<Block>,
}

/// A part of a line. Texts can have line breaks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Inline {
    Text {
        text: String,
    },
    Code {
        text: String,
    },
    Emphasis {
        content: Vec<Inline>,
    },
    Strong {
        content: Vec<Inline>,
    },
    Strikethrough {
        content: Vec<Inline>,
    },
    /// Only to `http` and `https`.
    Link {
        address: String,
        content: Vec<Inline>,
    },
    /// To a file on the integration branch. This and what follows is only in a file.
    File {
        path: String,
        content: Vec<Inline>,
    },
    /// To a heading of the same file.
    Place {
        id: String,
        content: Vec<Inline>,
    },
    /// An image on the integration branch.
    Picture {
        path: String,
        /// What it shows, or else how the text names it.
        name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Agent {
    pub icon: Icon,
    /// What it works on, all tasks of a group.
    pub tasks: Vec<TaskId>,
    /// Its role, with the title of its work if that has no task.
    pub name: String,
    /// Its step, or else the words of its state.
    pub does: String,
    /// The planner and its architect have none.
    pub work: Option<AssignmentId>,
    /// The task at which it is shown, for a group the first. Nothing if it is about no task.
    pub task: Option<TaskId>,
    /// Nothing if it has not said any, or does something else now.
    pub steps: Option<Steps>,
    /// That of its work. Nothing if it is not known.
    pub time: Option<Elapsed>,
}

/// How far a worker has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Steps {
    /// The one that it is at now, counted from 1.
    pub number: usize,
    pub count: usize,
}

/// The tasks of a milestone, those without one, or other work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Section {
    /// Stays the same while its content changes.
    pub key: String,
    pub title: String,
    pub open: Vec<Item>,
    pub finished: Vec<Item>,
    /// What proposals would add here. Those at the same place are in their order.
    pub sketches: Vec<Sketch>,
    /// The proposal that would add this milestone, which does not exist yet.
    pub proposal: Option<ProposalId>,
}

/// A task that a proposal would add.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Sketch {
    pub proposal: ProposalId,
    /// The number that it would get. Tasks of several proposals can have the same.
    pub task: TaskId,
    pub title: String,
    /// The open task of the section that it follows. Without one, it comes before all of them.
    pub after: Option<TaskId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Item {
    /// Its number. Work outside of the plan has none.
    pub task: Option<TaskId>,
    /// Nothing until the work on the task has started.
    pub work: Option<AssignmentId>,
    pub title: String,
    pub icon: Icon,
    /// What its state is called.
    pub words: Vec<Words>,
    /// What follows these words. Nothing if it is not known or the work has not started.
    pub time: Option<Elapsed>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BoardColumn {
    pub column: Column,
    pub name: String,
    /// What to say without cards.
    pub nothing: String,
    /// In their order.
    pub cards: Vec<BoardCard>,
}

/// Its texts are those of the [`Item`] with the same task, or with the same work if it has no task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BoardCard {
    pub task: Option<TaskId>,
    /// Only for work outside of the plan.
    pub work: Option<AssignmentId>,
    /// Its place among the coming tasks, such as "1st".
    pub place: Option<String>,
    /// The other tasks of its group.
    pub with: Vec<TaskId>,
}

/// What the agents of a project used, for each switch of the graphs. All texts are finished, and
/// sizes are only for the lengths of bars.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Spent {
    /// No agent has run yet.
    pub is_empty: bool,
    pub today: SpentIn,
    pub week: SpentIn,
    pub all: SpentIn,
    /// What the dollars are.
    pub prices: String,
}

/// What was used in one period.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SpentIn {
    /// Such as "12 runs". Nothing if there was none.
    pub runs: Option<String>,
    pub tokens: Measured,
    pub dollars: Measured,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Measured {
    /// The parts of the columns in their order, and then what is not in them.
    pub amounts: Vec<Amount>,
    /// What the numbers leave out.
    pub notes: Vec<String>,
    /// The size at the top of the axis.
    pub top: u64,
    /// The numbers at the top, in the middle and at the bottom.
    pub marks: [String; 3],
    pub columns: Vec<SpentColumn>,
    pub kinds: Vec<SpentKind>,
    /// The largest first, and the last one can stand for all others.
    pub tasks: Vec<SpentRow>,
    pub milestones: Vec<SpentRow>,
}

/// Such as "326k" and "new context".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Amount {
    pub amount: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SpentColumn {
    /// For below it, such as "24 Dec".
    pub label: String,
    /// Such as "Thu 24 Dec".
    pub name: String,
    /// All digits, and the runs.
    pub numbers: String,
    /// The sizes, from the bottom.
    pub parts: Vec<u64>,
    /// Something was used, but nobody knows how much.
    pub is_unknown: bool,
}

/// A kind of work, such as "Planning".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SpentKind {
    pub kind: UsageKind,
    pub name: String,
    /// Such as "40%".
    pub share: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SpentRow {
    /// Empty for everything that is no task. Several if one worker did them together.
    pub tasks: Vec<TaskId>,
    pub title: String,
    /// How many tasks a milestone has. Can be empty.
    pub count: String,
    pub amount: String,
    /// The sizes, like those of a column. Nothing for the row that stands for all others.
    pub parts: Option<Vec<u64>>,
}

/// Where the graph has everything, in cells as those of a terminal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Arrangement {
    pub width: usize,
    pub height: usize,
    /// The size of every box.
    pub box_width: usize,
    pub box_height: usize,
    pub boxes: Vec<TaskBox>,
    pub ways: Vec<Way>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct TaskBox {
    pub task: TaskId,
    pub column: usize,
    pub x: usize,
    pub y: usize,
}

/// A part of the line from a task to those that wait for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Way {
    pub from: TaskId,
    /// All tasks that this part leads to.
    pub to: Vec<TaskId>,
    /// The corners, including both ends.
    pub points: Vec<(usize, usize)>,
    /// It ends at a box.
    pub arrives: bool,
}

/// When the work on a task started and ended, and how long it took.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct TaskTimes {
    /// In milliseconds since the Unix epoch.
    pub started: i64,
    /// Nothing if it goes on.
    pub ending: Option<Ending>,
    /// From the start to the end.
    pub total: Option<Elapsed>,
    /// What agents needed of it, in all runs together.
    pub agents: Option<Elapsed>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Ending {
    /// Such as "merged".
    pub words: String,
    /// In milliseconds since the Unix epoch.
    pub at: i64,
}

/// Everything about a task that is not in its [`Item`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct TaskDetails {
    pub task: TaskId,
    pub milestone: Option<String>,
    /// These have to be done first.
    pub waits_for: Vec<TaskId>,
    /// These come after it.
    pub needed_by: Vec<TaskId>,
    /// Nothing until it has started.
    pub work: Option<AssignmentId>,
    /// Nothing if they are not known, such as for old work.
    pub times: Option<TaskTimes>,
    /// An agent or a merge works on it now, so there is new output.
    pub is_running: bool,
    /// Only while a worker works on it, and often none.
    pub steps: Vec<String>,
    /// How many of them are finished.
    pub steps_done: usize,
    pub has_failed: bool,
    /// What became of this task of a group, such as "not necessary: it was there already".
    pub result: Option<String>,
    /// Of the worker, because of its research. Often empty.
    pub decision: Vec<Block>,
    /// Of finished work, or why it has failed.
    pub summary: Vec<Block>,
    /// What the worker suggests for the documentation. Often none.
    pub suggestions: Vec<Suggested>,
    /// The newest version of the approach, if a connected agent decided about it.
    pub approach: Option<SettledApproach>,
    /// The questions of the worker that connected agents answered, the oldest first.
    pub answered: Vec<AnsweredBy>,
    /// What connected agents decided about the finished work, the oldest first.
    pub reviewed: Vec<ReviewedBy>,
    pub description: Vec<Block>,
    /// Empty until the planner has written it.
    pub specification: Vec<Block>,
    /// Their names.
    pub images: Vec<String>,
    /// Which model was chosen for it, by whom and why.
    pub model: Option<String>,
    pub group: Option<Together>,
}

/// Tasks that one worker does together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Together {
    pub tasks: Vec<TaskId>,
    /// What they have in common. Can be empty.
    pub text: String,
}

/// Something that an agent did, in short.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Entry {
    /// Stays the same when the entry changes: the numbers of the run and of the entry in it.
    pub id: String,
    pub said: Said,
    /// When it began, as long as it runs or waits. Milliseconds since the Unix epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub since: Option<i64>,
    /// How long it took, in milliseconds, once it has ended. Nothing if that is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub took: Option<u64>,
    /// Only there if [`FromPage::ReadEntry`] has more to show. Another number says that this has
    /// changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub version: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Said {
    /// The agent wrote it.
    Text { text: Vec<Block> },
    Line {
        /// Such as "runs cargo test".
        words: String,
        /// In a few words, if there is any.
        result: Option<String>,
        /// Nothing if it cannot fail, such as a note.
        state: Option<CallState>,
        /// The files of the images that it opened.
        images: Vec<String>,
    },
}

/// Everything about an entry that its line does not say. The daemon has shortened long texts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Whole {
    /// An agent wrote it.
    Text {
        text: Vec<Block>,
    },
    /// A note.
    Plain {
        text: String,
    },
    /// The turn of the agent ended.
    Ended {
        error: Option<String>,
        /// Actions that were not allowed.
        denied: Vec<String>,
    },
    Call(Box<WholeCall>),
}

/// A tool or a command. Everything can be empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct WholeCall {
    /// What it was used on, unless the line says all of it.
    pub target: Option<String>,
    /// The result in a few words, unless it is so short that the line has room for all of it.
    pub summary: Option<String>,
    pub steps: Vec<ListedStep>,
    /// Another command may have changed the files.
    pub maybe_others: bool,
    /// Where lines are left out, a note says how many.
    pub files: Vec<ChangedFile>,
    /// How many more files changed.
    pub more_files: usize,
    /// Several lines each. The middle of a long output is missing.
    pub start: String,
    /// How many lines are missing between the start and the end.
    pub left_out: usize,
    pub end: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ListedStep {
    pub text: String,
    pub state: StepPlace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum StepPlace {
    Done,
    Now,
    Open,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum NoDaemon {
    NotRunning,
    /// It speaks another version of the protocol, so one of the programs has to be restarted.
    Incompatible,
}

/// The code from the terminal, which a device sends once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Pair {
    pub code: String,
}

/// The secret that a device sends with every request from now on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Paired {
    pub secret: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use ts_rs::{Config, TS, TypeVisitor};

    struct Declarations(Config, BTreeMap<String, String>);

    impl TypeVisitor for Declarations {
        fn visit<T: TS + 'static + ?Sized>(&mut self) {
            // Types such as `string` have no declaration of their own.
            if T::output_path().is_none() {
                return;
            }
            let declaration = format!("export {}\n", T::decl(&self.0));
            if self.1.insert(T::ident(&self.0), declaration).is_none() {
                T::visit_dependencies(self);
            }
        }
    }

    #[test]
    fn the_types_of_the_page_are_up_to_date() {
        // All our numbers are far below 2^53, and JSON has no `bigint`.
        let config = Config::new().with_large_int("number");
        let mut found = Declarations(config, BTreeMap::new());
        found.visit::<FromPage>();
        found.visit::<AskNotifications>();
        found.visit::<Live>();
        found.visit::<ReadImage>();
        found.visit::<ReadFileImage>();
        found.visit::<ToPage>();
        found.visit::<Pair>();
        found.visit::<Paired>();
        let mut types = String::from("// Made from the Rust types by `bin/build-web`.\n\n");
        for line in found.1.values().flat_map(|declaration| declaration.lines()) {
            types += line.trim_end();
            types.push('\n');
        }

        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("page/src/types.ts");
        if std::env::var_os("CHOREOGRAPHER_WRITE_TYPES").is_some() {
            std::fs::write(&file, &types).unwrap();
        }
        let written = std::fs::read_to_string(&file).unwrap_or_default();
        assert!(written == types, "run bin/build-web");
    }
}
