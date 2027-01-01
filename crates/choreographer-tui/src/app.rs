//! What the TUI knows and how it reacts. Nothing here touches the terminal or the network.

pub mod approach;
pub mod architect;
pub mod choosing;
pub mod conversation;
pub mod decision;
pub mod draft;
pub mod dragging;
mod files;
pub mod finding;
pub mod finished;
pub mod focus_mode;
mod fresh;
pub mod graph;
pub mod handed_over;
pub mod help;
pub mod ideas;
pub mod images;
pub mod instructions;
pub mod limited;
mod linked;
pub mod models;
pub mod opening;
mod pause;
pub mod permissions;
pub mod place;
pub mod pointer;
pub mod ready;
mod reject;
pub mod related;
pub mod scrollbars;
pub mod seen;
pub mod sent;
pub mod settled;
mod so_far;
mod steer;
pub mod themes;
pub mod usage;
pub mod wide;

use self::choosing::{Asked, Choices};
use self::conversation::Conversation;
use self::decision::{After, Decided};
use self::dragging::Dragging;
use self::files::FileList;
use self::finding::{Find, opens_find};
use self::finished::Finished;
use self::focus_mode::FocusMode;
use self::graph::GraphView;
use self::handed_over::Handed;
use self::help::Help;
use self::ideas::Ideas;
use self::linked::Linked;
use self::opening::Opening;
use self::permissions::PermissionList;
use self::place::Place;
use self::pointer::Pointer;
use self::ready::Ready;
use self::related::Trail;
use self::scrollbars::Scrolled;
use self::seen::Seen;
use self::themes::{ThemeList, Themes};
use self::wide::Wide;
use crate::animation::Animations;
use crate::arrival::Arrived;
use crate::bars::Bars;
use crate::board::{Board, Cards, Step};
use crate::clipboard;
use crate::elapsed::Elapsed;
use crate::form::{Form, Outcome, Purpose};
use crate::glide::Glides;
use crate::links::{Address, LinkedImage};
use crate::markdown::{self, Markdown};
use crate::mouse::{Area, Hits, Target};
use crate::output::Output;
use crate::panes::{Columns, Pane, Panes};
use crate::picture::GraphPicture;
use crate::previews::Previews;
use crate::pulse::Pulse;
use crate::review::Reviewing;
use crate::review::outline::Outline;
use crate::rows::{Pages, Row};
use crate::scroll::{Follow, Reading};
use crate::selection::{Region, Released, STEP, Selecting};
use crate::signs::Signs;
use crate::slide::Slides;
use crate::so_far::Watched;
use crate::usage::Spent;
use crate::view::review::look_around;
use choreographer_core::activity::{EntryId, What};
use choreographer_core::approach::ApproachSetting;
use choreographer_core::assignment::{
    Assignment, AssignmentId, AssignmentState, FileVersions, Fit, Question,
};
pub use choreographer_core::assignment::{is_running, is_with_planner, numbers_of, title_of};
use choreographer_core::graph::{
    Edit, Graph, Progress, Proposal, ProposalId, Readiness, Task, TaskId,
};
use choreographer_core::idea::IdeaId;
use choreographer_core::image::ImageId;
use choreographer_core::known::{Known, forget_replaced};
use choreographer_core::layout::Direction;
use choreographer_core::limits::Limits;
use choreographer_core::model::Offered;
pub use choreographer_core::needs::Kind;
use choreographer_core::needs::{self, About, Need};
use choreographer_core::project::{Project, ProjectState};
use choreographer_core::protocol::{
    ClientSettings, Command, Event, LogEntry, Plan, Reply, ServerMessage, Speaker,
};
use choreographer_core::question::QuestionId;
use choreographer_core::text;
use choreographer_core::usage::Cost;
use jiff::tz::TimeZone;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Position;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Older lines are dropped, so that a long session does not use more and more memory.
const LOG_LENGTH: usize = 1000;
/// How many lines a page key moves.
const PAGE: isize = 10;
/// How many cards a page key moves on the board.
const CARDS: isize = 4;
/// How many lines one step of the mouse wheel moves.
const WHEEL: isize = 3;
/// A click on a button of a decision that has appeared so recently was meant for something else, or
/// is the second one of a double click.
pub const CAUTION: Duration = Duration::from_millis(400);
const DECIDED: &str = "This work does not wait for a review any more";
const MISFIT: &str = "This work does not fit the merged work any more and goes back to its worker";

#[derive(Debug)]
pub enum Message {
    Key(KeyEvent),
    Mouse(MouseEvent),
    /// The same step of the wheel several times, without a drawing in between.
    Wheel {
        mouse: MouseEvent,
        steps: usize,
    },
    Paste(String),
    /// A pasted text that names no images, and why if it looks like it.
    PastedText(String, Option<String>),
    Images(images::Place, Arrived),
    /// The functions in the diff of a review.
    Functions {
        assignment: AssignmentId,
        commit: String,
        outline: Outline,
    },
    Server(ServerMessage),
    Connected,
    Disconnected,
    ConnectFailed(String),
    /// The program that opens links failed.
    NotOpened {
        /// The address, or the name of an image.
        address: String,
        error: String,
    },
    /// The text from the user's own editor, or what to tell the user.
    Written(Result<String, String>),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Send(Command),
    /// Open a link in the browser.
    Open(Address),
    /// Open an image in the program of the system. The path is checked already.
    OpenImage {
        path: PathBuf,
        name: String,
    },
    /// Put a text into the clipboard. It is clean, see [`text::clean`].
    Copy(String),
    /// Add the image files that a pasted text names, or paste it as a text.
    AddFiles {
        place: images::Place,
        text: String,
    },
    ReadClipboard(images::Place),
    /// Open the text of the box in the user's own editor, see [`App::text_to_write`].
    WriteInEditor,
    /// Ask the terminal for the color of its background.
    AskBackground,
    /// Find the functions in the files of a review. This takes too long for the thread that draws.
    FindFunctions {
        assignment: AssignmentId,
        commit: String,
        diff: String,
        files: Vec<FileVersions>,
    },
    Quit,
    /// Connect again, and start the daemon if `start` is set.
    Reconnect {
        start: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connection {
    Connected,
    /// The daemon went away unexpectedly, and we are trying to reach it.
    Reconnecting,
    /// Somebody stopped the daemon. It stays that way until the user starts it.
    DaemonStopped,
}

/// Something that needs a second key press.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Confirm {
    Stop,
    /// Close the TUI and lose what was not sent.
    Quit,
    Cancel(AssignmentId),
    /// Accept what the user saw, even if something newer has arrived since.
    Accept(ProposalId, i64),
    /// Approve the commit that was shown.
    Approve(AssignmentId, String),
    /// Approve this version of an approach, which has no questions.
    ApproveApproach(AssignmentId, u32),
    /// Close a question of the planner without an answer.
    Dismiss(QuestionId),
    /// Leave the review and lose its comments.
    LeaveReview(AssignmentId),
    /// Let the planner go on in a new session.
    StartFresh,
    /// Stop the architect in the conversation about this idea, or else in the one with the planner.
    /// The number is the time of the question, because a later one can follow.
    StopArchitect(Option<IdeaId>, i64),
    /// Take this back from the architect, which ends everything that it has in the same conversation.
    TakeBack(Handed),
    /// Open a link whose text does not say where it leads.
    Open(Address),
    /// Close an idea without tasks.
    CloseIdea(IdeaId),
    /// Close a question of an idea without an answer.
    DismissInIdea(IdeaId, QuestionId),
    /// Let the agent of an idea decide what is open, which ends the discussion.
    DecideRest(IdeaId),
    /// Put this draft of an idea into the plan, which ends the discussion.
    PlanIdea(IdeaId, Vec<Edit>),
    /// Take an image away from a task.
    RemoveImage(TaskId, ImageId),
    /// Allow these commands of the project. Only a click asks, because it can be an accident.
    Trust(Vec<String>),
    /// Bring the merged work up to this commit into the main branch.
    Promote {
        main: String,
        commits: usize,
        commit: String,
    },
}

/// What the user looks at. The work on a task follows from the task.
pub use choreographer_core::board::Subject as Selection;

/// What the middle pane shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// What happened in the project.
    Log,
    /// What a proposal changes.
    Changes,
    /// What the planner asks.
    Question,
    /// What the worker did.
    Output,
    /// What unfinished work has changed.
    SoFar,
    /// The steps of the worker, and its notes.
    Progress,
    /// What the worker will do, before it changes anything.
    Approach,
    /// What the worker has to do.
    Instructions,
    Review,
    /// The plan, or what a proposal would make of it.
    Graph,
}

/// What the middle pane shows, and about what. The number is the version of an approach.
type Shown = (
    View,
    Option<Selection>,
    Option<ProposalId>,
    Option<QuestionId>,
    Option<u32>,
);

impl View {
    /// The name on its button.
    pub fn name(self) -> String {
        match self {
            Self::SoFar => "Changes so far".into(),
            _ => format!("{self:?}"),
        }
    }
}

/// The button was pressed here. What is there reacts when the button is released, unless the mouse
/// has moved.
#[derive(Debug)]
struct Pressed {
    position: Position,
    area: Option<Area>,
    on: PressedOn,
}

#[derive(Debug, PartialEq)]
enum PressedOn {
    /// The user could read the whole address, or has to be asked.
    Link {
        address: Address,
        is_readable: bool,
    },
    /// The number of a task in a text.
    Task(TaskId),
    /// The preview or the name of an image.
    Image(Rc<LinkedImage>),
    /// The button that copies this code.
    Code(Rc<str>),
    Target(Option<Target>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub kind: Kind,
    pub title: String,
    pub target: Target,
    /// The middle pane shows it already.
    pub is_open: bool,
    /// Since when it waits, if that is known.
    pub since: Option<i64>,
}

/// The number of the message that the planner writes now, for its place in the conversation. It gets
/// its own one when it is complete.
pub const WRITING: i64 = i64::MAX - 1;

pub struct App {
    path: PathBuf,
    pub connection: Connection,
    pub project: Option<Project>,
    pub log: Vec<LogEntry>,
    pub assignments: Vec<Assignment>,
    /// Without a selection, the project's log is shown.
    pub selection: Option<Selection>,
    /// The work whose activity was requested.
    followed: Option<AssignmentId>,
    /// What the worker of the followed work did.
    pub output: Output,
    /// The latest line of all work that is running.
    pub latest: BTreeMap<AssignmentId, String>,
    /// The entries that these lines are from. A result that arrives later is not the latest.
    latest_entries: BTreeMap<AssignmentId, EntryId>,
    /// The same for the planner.
    pub planner_activity: Option<String>,
    pub limits: Limits,
    /// What the user writes now. It gets all keys.
    pub form: Option<Form>,
    /// Texts that the user has left without sending them, at most one about the same thing.
    pub drafts: Vec<Form>,
    /// What the user chose for questions.
    choices: Choices,
    /// What an older daemon says about all projects together. Ask [`Self::has_architect`].
    pub has_architect: bool,
    /// The models that can be chosen for a task.
    pub models: Vec<Offered>,
    pub model_list: Option<models::ModelList>,
    /// Which workers show their approach first, if nobody decided it for the task.
    pub approach_setting: ApproachSetting,
    pub panes: Panes,
    /// What has the whole width.
    wide: Option<Wide>,
    pub animations: Animations,
    /// Whether the terminal tells the user what waits for them. `notify.rs` does it.
    pub notifications: bool,
    pub slides: Slides,
    pub focus_mode: FocusMode,
    pub pulse: Pulse,
    /// The cards of the board that move, the bars that grow, and the signs of running agents.
    pub glides: Glides,
    pub bars: Bars,
    pub signs: Signs,
    /// When the times on the screen change.
    pub elapsed: Elapsed,
    /// Covers the panes when it is open.
    pub board: Board,
    /// The view of the tokens that were used. It covers the panes, too.
    pub spent: Spent,
    /// The ideas with their conversations. They cover the panes as well.
    pub ideas: Ideas,
    /// The card of the board that the user moves.
    pub dragging: Dragging,
    /// Messages to workers on their way.
    steering: steer::Steering,
    /// The view that the user chose for the selection. Otherwise its state decides.
    chosen: Option<View>,
    /// The middle pane shows a graph instead of details.
    as_graph: bool,
    /// The middle pane shows this proposal instead of the selection.
    open_proposal: Option<ProposalId>,
    /// The same with a question of the planner.
    open_question: Option<QuestionId>,
    pub plan: Plan,
    /// The conversation with the planner.
    pub chat: Conversation,
    /// What the user has opened last from the search.
    pub place: Option<Place>,
    /// How many lines the user scrolled away from the start of a text. Drawing limits it to what
    /// exists.
    pub details_scroll: Cell<usize>,
    /// The position in an output or the log, which grow.
    pub details_follow: Follow,
    pub markdown: Markdown,
    pub help_scroll: Cell<usize>,
    /// The first visible line of the list of tasks.
    pub tasks_top: Cell<usize>,
    /// The list stays where the scrollbar has put it, as long as this is selected.
    pub tasks_stay: Cell<Option<Option<Selection>>>,
    /// The lines that hide finished tasks.
    finished: Finished,
    /// Which items the rows at the top show.
    pub needs_pages: Pages,
    pub now_pages: Pages,
    pub tab_pages: Pages,
    /// What the tabs were drawn for. For anything else, they start with the first page.
    pub tabs_of: Cell<Option<(Option<Selection>, View)>>,
    /// How much of the notices at the top the user has seen.
    pub notices: Reading,
    /// What `details_scroll` and `details_follow` belong to.
    shown: Shown,
    /// The way through the tasks that belong together.
    pub trail: Trail,
    /// The column and row of the graph in the upper left corner. Drawing limits it.
    pub pan: Cell<(usize, usize)>,
    pub graph_view: GraphView,
    /// The selected task has to be moved into view with the next drawing of the graph.
    pub reveal: Cell<bool>,
    pub help: Help,
    /// The search for a task. It covers everything else and gets all keys.
    pub find: Option<Find>,
    /// The list of what waits for the main branch. It covers everything else, too.
    pub ready: Option<Ready>,
    /// The color themes with the choice of the user, and the list to choose another one.
    pub themes: Themes,
    pub theme_list: Option<ThemeList>,
    /// What connected agents may do. It gets all keys, too.
    pub permission_list: Option<PermissionList>,
    /// How many decisions of connected agents the user has not read.
    unread_settled: usize,
    /// The list of the changed files. It covers a part of the diff.
    pub files: Option<FileList>,
    /// What the user looked at in this session, the newest first.
    recent: Vec<Selection>,
    /// What the last drawing showed where.
    pub hits: RefCell<Hits>,
    pub pointer: Pointer,
    /// The link that the keys have selected.
    pub linked: Option<Linked>,
    /// Which images agents opened.
    pub seen: Seen,
    /// The images that the terminal shows.
    pub previews: Previews,
    pub picture: GraphPicture,
    /// Where the mouse was when it last moved with a pressed button.
    dragged: Position,
    /// The button was pressed in the text box, so the mouse selects text.
    selects_text: bool,
    pressed: Option<Pressed>,
    /// Texts that the user selects with the mouse.
    pub selecting: RefCell<Selecting>,
    /// When the text moved last because the mouse is beyond its edge.
    moved: Option<Instant>,
    /// Finished work that was read. Comments stay here while the user looks at something else.
    pub reviews: BTreeMap<AssignmentId, Reviewing>,
    /// Reviews with comments whose work went back to its worker because it did not fit the merged
    /// work. The comments move to its next version.
    returned: BTreeMap<AssignmentId, Reviewing>,
    /// The changes of unfinished work.
    pub so_far: Watched,
    /// The work whose review took the place of its changes so far, and when.
    led: Option<(AssignmentId, i64)>,
    /// The review that was requested last.
    requested: Option<AssignmentId>,
    /// Something went wrong with the last action.
    pub notice: Option<String>,
    /// What has just worked, such as sending a text to the clipboard.
    pub copied: Option<String>,
    pub confirming: Option<Confirm>,
    /// What the user has just decided.
    pub after: Option<After>,
    /// How long a button of a decision has to be visible before it reacts to a click.
    pub caution: Duration,
    /// The time in milliseconds since the Unix epoch. Tests stop it.
    pub clock: fn() -> i64,
    /// For the times on the screen.
    pub zone: TimeZone,
    /// The request that stops the project before the TUI closes.
    pub stop_request: Option<u64>,
    pub opening: Opening,
}

impl App {
    pub fn new(path: PathBuf) -> Self {
        let markdown = Markdown::default();
        let previews = Previews::default();
        Self {
            path,
            connection: Connection::Reconnecting,
            project: None,
            log: Vec::new(),
            assignments: Vec::new(),
            selection: None,
            followed: None,
            output: Output::default(),
            latest: BTreeMap::new(),
            latest_entries: BTreeMap::new(),
            planner_activity: None,
            limits: Limits::default(),
            form: None,
            drafts: Vec::new(),
            choices: Choices::default(),
            models: Vec::new(),
            model_list: None,
            approach_setting: ApproachSetting::default(),
            panes: Panes::default(),
            wide: None,
            animations: Animations::default(),
            notifications: true,
            slides: Slides::default(),
            focus_mode: FocusMode::default(),
            has_architect: false,
            pulse: Pulse::default(),
            glides: Glides::default(),
            bars: Bars::default(),
            signs: Signs::default(),
            elapsed: Elapsed::default(),
            board: Board::default(),
            spent: Spent::default(),
            ideas: Ideas::new(markdown.links().clone()),
            dragging: Dragging::default(),
            steering: steer::Steering::default(),
            chosen: None,
            as_graph: false,
            open_proposal: None,
            open_question: None,
            plan: Plan::default(),
            chat: Conversation::new(markdown.links().clone()),
            place: None,
            details_scroll: Cell::new(0),
            details_follow: Follow::default(),
            markdown,
            help_scroll: Cell::new(0),
            tasks_top: Cell::new(0),
            tasks_stay: Cell::new(None),
            finished: Finished::default(),
            needs_pages: Pages::default(),
            now_pages: Pages::default(),
            tab_pages: Pages::default(),
            tabs_of: Cell::default(),
            notices: Reading::default(),
            shown: (View::Log, None, None, None, None),
            trail: Trail::default(),
            pan: Cell::new((0, 0)),
            graph_view: GraphView::default(),
            reveal: Cell::new(false),
            help: Help::default(),
            find: None,
            ready: None,
            themes: Themes::default(),
            theme_list: None,
            permission_list: None,
            unread_settled: 0,
            files: None,
            recent: Vec::new(),
            hits: RefCell::default(),
            pointer: Pointer::default(),
            linked: None,
            seen: Seen::default(),
            picture: GraphPicture::new(previews.used()),
            previews,
            dragged: Position::ORIGIN,
            selects_text: false,
            pressed: None,
            selecting: RefCell::default(),
            moved: None,
            copied: None,
            reviews: BTreeMap::new(),
            returned: BTreeMap::new(),
            so_far: Watched::default(),
            led: None,
            requested: None,
            notice: None,
            confirming: None,
            after: None,
            caution: CAUTION,
            clock: now,
            zone: TimeZone::system(),
            stop_request: None,
            opening: Opening::default(),
        }
    }

    pub fn update(&mut self, message: Message) -> Vec<Action> {
        let followed = self.themes.choice().follows;
        let mut actions = self.react(message);
        if !followed && self.themes.choice().follows {
            // The background can have changed since the start.
            actions.push(Action::AskBackground);
        }
        actions.extend(self.settle());
        actions
    }

    /// Asks for what the middle pane shows now, and starts new content at its beginning.
    fn settle(&mut self) -> Vec<Action> {
        self.check_opening();
        self.check_choices();
        self.check_models();
        self.check_approach();
        self.check_texts();
        self.check_message_to_worker();
        self.check_after();
        self.check_draft();
        self.trail.check(self.selection);
        self.remember_selection();
        self.refresh_find();
        self.check_drag();
        self.check_files();
        self.check_help();
        self.check_permissions();
        self.check_wide();
        let shown = self.showing();
        if shown != self.shown {
            self.shown = shown;
            self.selecting.get_mut().clear_details();
            self.hits.get_mut().scrollbars.leave_details();
            self.trail.start();
            self.details_scroll.set(0);
            self.details_follow.reset();
        }
        self.check_place();
        // New text must not move what the user is selecting, or a text whose scrollbar they hold.
        let dragged = self.selecting.get_mut().dragged();
        let held = self.hits.get_mut().scrollbars.held();
        let holds_chat =
            dragged == Some(Region::Conversation) || held == Some(Scrolled::Conversation);
        self.talk().follow.hold_while(holds_chat);
        self.talk().writing.borrow_mut().hold(holds_chat);
        self.details_follow
            .hold_while(dragged == Some(Region::Details) || held == Some(Scrolled::Output));
        if self.board.is_open() {
            self.board.follow(&Cards::of(self.known()), self.selection);
        }
        let work = self.work().map(|work| work.id);
        let mut commands = Vec::new();
        if work != self.followed {
            self.followed = work;
            self.output.clear();
            commands.extend(work.map(|assignment| Command::Activity { assignment }));
        }
        // Before the review, so that its rows do not move when they arrive.
        commands.extend(self.ask_for_seen());
        if self.view() != View::Review {
            self.requested = None;
        } else if self.reviewing().is_none() && work != self.requested {
            self.requested = work;
            commands.extend(work.map(|assignment| Command::ReadReview { assignment }));
        }
        commands.extend(self.follow_changes());
        commands.extend(self.search_texts());
        if self.connection == Connection::Connected {
            commands.extend(self.ask_usage());
        }
        if self.connection != Connection::Connected {
            // The answer to `Open` asks again.
            return Vec::new();
        }
        commands.extend(self.check_ideas());
        commands.extend(self.tell_seen_permissions());
        commands.extend(self.ask_decisions());
        commands.extend(self.ask_for_files());
        commands.into_iter().map(Action::Send).collect()
    }

    /// What the middle pane shows, and about what.
    fn showing(&self) -> Shown {
        let proposal = self.shown_proposal().map(|proposal| proposal.id);
        let question = self.shown_question().map(|question| question.id);
        let view = self.view();
        let work = self.work().filter(|_| view == View::Approach);
        let version = work.and_then(|work| Some(work.approach.as_ref()?.version));
        (view, self.selection, proposal, question, version)
    }

    fn react(&mut self, message: Message) -> Vec<Action> {
        match message {
            Message::Key(key) => {
                self.pointer.rest();
                if self.key_ends_drag(key) {
                    return Vec::new();
                }
                self.key(key)
            }
            Message::Mouse(mouse) => {
                self.pointer.follow(&mouse);
                self.mouse(mouse)
            }
            Message::Wheel { mouse, steps } => {
                self.pointer.follow(&mouse);
                for _ in 0..steps {
                    let before = self.diff().map(|reviewing| reviewing.cursor);
                    self.mouse(mouse);
                    // The other lists need nothing that only drawing finds out.
                    if let Some(before) = before {
                        look_around(self, before);
                    }
                }
                Vec::new()
            }
            Message::Paste(_) if self.opening.failed.is_some() => Vec::new(),
            Message::Paste(text) if self.find.is_some() => {
                self.find_paste(&text);
                Vec::new()
            }
            Message::Paste(text) => self.paste(text),
            Message::PastedText(text, problem) => {
                self.paste_text(&text);
                self.notice = problem.or(self.notice.take());
                Vec::new()
            }
            Message::Images(place, arrived) => self.arrived(place, arrived),
            Message::Functions {
                assignment,
                commit,
                outline,
            } => {
                self.functions_found(assignment, &commit, outline);
                Vec::new()
            }
            Message::Server(ServerMessage::Event(event)) => {
                self.event(*event);
                Vec::new()
            }
            Message::Server(ServerMessage::Response { id, result }) => self.response(id, result),
            Message::Connected => {
                self.connection = Connection::Connected;
                // A mistake in the file of the themes has nothing to do with the connection.
                let mistake = self.themes.mistake.as_ref();
                self.notice = self.notice.take().filter(|text| Some(text) == mistake);
                self.open_project()
            }
            Message::Disconnected => {
                self.stop_request = None;
                self.opening.disconnected();
                self.talks_mut().for_each(Conversation::lose_sent);
                self.lose_moves();
                self.lose_messages();
                self.spent.disconnected();
                self.seen.disconnected();
                if let Some(list) = &mut self.permission_list {
                    list.decisions.disconnected();
                }
                if let Some(list) = &mut self.ready {
                    list.is_promoting = false;
                }
                // The daemon announced it when it was stopped on purpose.
                let start = self.connection != Connection::DaemonStopped;
                if start {
                    self.connection = Connection::Reconnecting;
                }
                vec![Action::Reconnect { start }]
            }
            Message::ConnectFailed(error) => {
                self.notice = Some(error);
                Vec::new()
            }
            Message::NotOpened { address, error } => {
                self.notice = Some(format!("Could not open {address} because {error}"));
                Vec::new()
            }
            Message::Written(result) => {
                match (result, &mut self.form) {
                    (Ok(text), Some(form)) => {
                        form.replace(&text);
                        self.notice = None;
                    }
                    (Ok(_), None) => {}
                    (Err(problem), _) => self.notice = Some(problem),
                }
                Vec::new()
            }
        }
    }

    /// The text that the user can write in their own editor now.
    pub fn text_to_write(&self) -> Option<String> {
        let is_covered = self.confirming.is_some()
            || self.find.is_some()
            || self.theme_list.is_some()
            || self.permission_list.is_some()
            || self.ready.is_some();
        let form = self.form.as_ref().filter(|_| !is_covered)?;
        (!form.purpose.is_one_line()).then(|| form.text())
    }

    fn key(&mut self, key: KeyEvent) -> Vec<Action> {
        self.copied = None;
        self.hits.get_mut().scrollbars.let_go_on();
        if self.find.is_some() {
            return self.find_key(key);
        }
        if self.theme_list.is_some() {
            return self.theme_key(key);
        }
        if self.permission_list.is_some() {
            return self.permission_key(key);
        }
        if self.opening.failed.is_some() {
            return self.opening_key(key);
        }
        if self.files.is_some() {
            return self.files_key(key);
        }
        // A question gets the keys first. The text box stays as it is.
        let writes = self.form.is_some() && self.confirming.is_none();
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            let form = self.form.as_ref().filter(|_| writes);
            return match form.and_then(|form| form.editor.selected_text()) {
                Some(text) => self.copy(&text),
                None => vec![Action::Quit],
            };
        }
        self.pressed = None;
        self.selecting.get_mut().cancel_press();
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('v') {
            let place = self.image_place();
            return place.map(Action::ReadClipboard).into_iter().collect();
        }
        if writes && key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('g')
        {
            let text = self.text_to_write();
            return text.map(|_| Action::WriteInEditor).into_iter().collect();
        }
        if key.code == KeyCode::Esc && self.confirming.is_none() && self.selecting.get_mut().clear()
        {
            return Vec::new();
        }
        if writes && matches!(key.code, KeyCode::PageUp | KeyCode::PageDown) {
            self.scroll_beside(page(key.code));
            return Vec::new();
        }
        let form = self.form.as_mut().filter(|_| writes);
        let outcome = form.map(|form| form.key(key));
        if outcome == Some(Outcome::Editing) {
            // A notice stays, because it could be missed while writing.
            return Vec::new();
        }
        self.notice = None;
        match outcome {
            Some(Outcome::Submitted) => return self.submit(),
            Some(_) => {
                self.leave();
                return Vec::new();
            }
            None => {}
        }
        if self.confirming.is_some() || self.help.is_open() {
            self.choices.appear();
        }
        if let Some(confirm) = self.confirming.take() {
            return match key.code {
                KeyCode::Char('y') => self.confirmed(confirm),
                _ => Vec::new(),
            };
        }
        if self.ready.is_some() {
            return self.ready_key(key);
        }
        if opens_find(key) {
            self.open_find();
            return Vec::new();
        }
        if self.help_resumes(key.code) {
            return self.send(|path| Command::Resume { path });
        }
        if self.help.is_open() {
            self.help_key(key.code);
            return Vec::new();
        }
        if let Some(actions) = self.link_key(key) {
            return actions;
        }
        if let Some(actions) = self.instructions_key(key) {
            return actions;
        }
        if let Some(actions) = self.choice_key(key) {
            return actions;
        }
        if let Some(actions) = self.model_key(key) {
            return actions;
        }
        if self.goes_on(key.code) {
            return Vec::new();
        }
        // Nothing else can be done without the daemon.
        if key.code == KeyCode::Char('r') && self.connection == Connection::DaemonStopped {
            self.connection = Connection::Reconnecting;
            return vec![Action::Reconnect { start: true }];
        }
        if self.board.is_open()
            && let Some(actions) = self.move_card_key(key)
        {
            return actions;
        }
        if self.board.is_open() && self.board_key(key.code) {
            return Vec::new();
        }
        if self.spent.is_open() && self.usage_key(key.code) {
            return Vec::new();
        }
        if self.ideas.is_open()
            && let Some(actions) = self.idea_key(key.code)
        {
            return actions;
        }
        // These keys decide about something, so it must be visible.
        if self.shows_details()
            && let Some(actions) = self.decide(key.code)
        {
            return actions;
        }
        match key.code {
            KeyCode::Char('?') => self.open_help(),
            KeyCode::Char('q') if self.has_unsent() => self.confirming = Some(Confirm::Quit),
            KeyCode::Char('q') => return vec![Action::Quit],
            KeyCode::Char('S') => self.confirming = Some(Confirm::Stop),
            KeyCode::Char('P') => self.open_ready(),
            KeyCode::Char('1') => self.panes.focus(Pane::Tasks),
            KeyCode::Char('2') => self.panes.focus(Pane::Details),
            KeyCode::Char('3') => self.panes.focus(Pane::Planner),
            KeyCode::Tab => self.panes.next(true),
            KeyCode::BackTab => self.panes.next(false),
            KeyCode::Char('<') => self.panes.toggle(Pane::Tasks),
            KeyCode::Char('>') => self.panes.toggle(Pane::Planner),
            KeyCode::Char(key @ ('+' | '-' | '=')) if self.graph_zooms() => self.zoom_key(key),
            KeyCode::Char('+') => {
                if !self.panes.widen(true) {
                    self.notice = Some("This pane cannot get wider here".into());
                }
            }
            KeyCode::Char('-') => {
                if !self.panes.widen(false) {
                    self.notice = Some("This pane cannot get narrower here".into());
                }
            }
            KeyCode::Char('=') => self.panes.reset(),
            KeyCode::Char('o') => {
                let next = self.next_decision();
                self.after = None;
                if let Some(decision) = next {
                    return self.activate(decision.target);
                }
            }
            KeyCode::Char('b') => self.open_board(),
            KeyCode::Char('u') => self.open_usage(),
            KeyCode::Char('i') => self.open_ideas(),
            KeyCode::Char('g') => self.toggle_graph(),
            KeyCode::Char('f') if self.graph_has_focus() && self.graph_fills().is_some() => {
                self.toggle_full_graph();
            }
            KeyCode::Char('d') if self.graph_has_focus() => self.toggle_graph_finished(),
            KeyCode::Char('s') if self.graph_has_focus() && self.picture.is_supported() => {
                self.toggle_picture();
            }
            KeyCode::Char('v') => {
                let views = self.views();
                let current = views.iter().position(|view| *view == self.view());
                self.show_view(views[current.map_or(0, |index| (index + 1) % views.len())]);
                self.widen_review();
            }
            KeyCode::Char('e') if self.shows_output() => {
                self.details_follow.hold();
                self.output.toggle_all();
            }
            KeyCode::Char('H') => return self.toggle_hold(),
            KeyCode::Char('w') => self.write_to_worker(),
            KeyCode::Char('M') => self.open_models(),
            KeyCode::Char('F') => return self.toggle_approach(),
            KeyCode::Char('U') => return self.ungroup(),
            KeyCode::Char('T') => self.open_themes(),
            permissions::OPEN => self.open_permissions(),
            focus_mode::KEY => self.toggle_focus_mode(),
            KeyCode::Char('C') => return self.copy_newest_code(),
            KeyCode::Char('G') => self.talk().show_newest(),
            KeyCode::Char('m') => self.open_form(Purpose::Message),
            KeyCode::Char('n') => self.open_form(Purpose::Title),
            KeyCode::Char('N') => self.ask_fresh_start(),
            architect::STOP => self.ask_to_stop_architect(),
            KeyCode::Char('R') => return self.try_now(),
            KeyCode::Enter | KeyCode::Char(' ') if self.focused_line().is_some() => {
                self.toggle_line();
            }
            KeyCode::Enter if self.panes.focused() == Pane::Planner => {
                self.open_form(Purpose::Message);
            }
            KeyCode::Char(']') => self.next_related(1),
            KeyCode::Char('[') => self.next_related(-1),
            KeyCode::Backspace => self.go_back(),
            KeyCode::Enter if self.related_row().is_some() => return self.open_related(),
            KeyCode::Char('x') if self.remove_related() => {}
            KeyCode::Enter => self.open(),
            KeyCode::Esc if self.leave_related() || self.leave_full_graph() => {}
            KeyCode::Esc => self.back(),
            KeyCode::Char('p') if self.is_running() => {
                return self.send(|path| Command::Pause { path });
            }
            KeyCode::Char('p') => return self.send(|path| Command::Resume { path }),
            KeyCode::Char('t') => return self.trust(),
            code => self.move_by_key(code),
        }
        Vec::new()
    }

    /// Whether the user sees what the middle pane shows.
    pub fn shows_details(&self) -> bool {
        !self.covers_panes() && self.panes.is_visible(Pane::Details)
    }

    fn shows_output(&self) -> bool {
        self.shows_details() && self.help != Help::Complete && self.view() == View::Output
    }

    /// Whether the screen says for how long something runs.
    pub fn shows_running(&self) -> bool {
        let shows_planner = self.chat.now.is_some() && self.panes.is_visible(Pane::Planner);
        let shows_agent = self.ideas.is_open() && self.talk().now.is_some();
        let shows_architect = self.architect_asked().is_some()
            && (self.ideas.is_open() || self.panes.is_visible(Pane::Planner));
        shows_planner
            || shows_agent
            || shows_architect
            || self.shows_output() && self.work().is_some_and(is_running)
    }

    fn open_board(&mut self) {
        self.spent.close();
        self.close_ideas();
        self.board.open(&Cards::of(self.known()), self.selection);
    }

    /// Handles the keys that mean something else on the board, or nothing. The ones that decide
    /// must not do it here, because the board does not show what they are about.
    fn board_key(&mut self, key: KeyCode) -> bool {
        match key {
            KeyCode::Char('b') | KeyCode::Esc => self.board.close(),
            KeyCode::Enter => self.open_card(),
            KeyCode::Down | KeyCode::Char('j') => self.select_card(Step::Down(1)),
            KeyCode::Up | KeyCode::Char('k') => self.select_card(Step::Down(-1)),
            KeyCode::PageDown => self.select_card(Step::Down(CARDS)),
            KeyCode::PageUp => self.select_card(Step::Down(-CARDS)),
            KeyCode::Left | KeyCode::Char('h') | KeyCode::BackTab => self.select_card(Step::Left),
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Tab => self.select_card(Step::Right),
            KeyCode::Char('g') if self.has_graph() => {
                self.board.close();
                self.show_view(View::Graph);
                self.panes.focus(Pane::Details);
            }
            // The commands of the project can be allowed as soon as the panes are back.
            KeyCode::Char('t') if !self.notice_text().is_empty() => self.board.close(),
            KeyCode::Char('1' | '2' | '3') => {
                self.board.close();
                return false;
            }
            KeyCode::Char(
                '?' | 'q' | 'S' | 'P' | 'E' | 'o' | 'm' | 'n' | 'p' | 'g' | 'H' | 'U' | 'u' | 'i'
                | 'w',
            ) => {
                return false;
            }
            _ => {}
        }
        true
    }

    fn select_card(&mut self, step: Step) {
        let cards = Cards::of(self.known());
        if let Some(card) = self.board.step(&cards, self.selection, step) {
            self.uncover();
            self.select(card.subject);
        }
    }

    /// Shows the selected card in the panes. The user has to see it before deciding about it.
    fn open_card(&mut self) {
        let cards = Cards::of(self.known());
        let current = self.board.current(&cards, self.selection);
        match cards.find(self.selection) {
            Some((column, _)) if column == current => {
                self.board.close();
                self.uncover();
                self.as_graph = false;
                self.panes.focus(Pane::Details);
                self.widen_review();
            }
            // The user looks at another column.
            _ => self.select_card(Step::Down(0)),
        }
    }

    /// Allows the commands of the project, but only once all of them were visible. Until then it
    /// shows the next part.
    fn trust(&mut self) -> Vec<Action> {
        let notices = self.notice_text();
        if notices.is_empty() {
            return Vec::new();
        }
        if !self.notices.is_complete(&notices) {
            if self.notices.is_visible() {
                self.notices.next_page();
            } else {
                self.notice = Some("Make the terminal larger to read this first".into());
            }
            return Vec::new();
        }
        if self.untrusted().is_empty() {
            self.notices.turn_page();
            return Vec::new();
        }
        let commands = self.untrusted().to_vec();
        self.send(|path| Command::Trust { path, commands })
    }

    /// Whether the user can write to an architect in this project.
    pub fn has_architect(&self) -> bool {
        let project = self.project.as_ref();
        let own = project.and_then(|project| project.has_architect);
        own.unwrap_or(self.has_architect)
    }

    fn apply(&mut self, settings: ClientSettings) {
        self.notifications = settings.notifications;
        self.animations.turn(settings.animations);
        self.focus_mode.set(settings.focus_mode);
        self.has_architect = settings.has_architect;
        self.models = settings.models;
        self.approach_setting = settings.approach_first;
        self.set_themes(self.themes.project().cloned(), settings.theme);
        // What arrived while nothing could move is not news any more.
        self.pulse.opened(self);
    }

    /// What is wrong with the project, and the commands that need consent. Empty if nothing is.
    pub fn notice_text(&self) -> String {
        let problem = self.project.as_ref().and_then(|p| p.problem.as_ref());
        let mistakes = self.project.iter().flat_map(|project| &project.mistakes);
        let mut lines: Vec<_> = problem.into_iter().chain(mistakes).cloned().collect();
        if !self.untrusted().is_empty() {
            lines.push("choreographer.toml wants to run these commands:".into());
            let commands = self.untrusted().iter();
            lines.extend(commands.map(|command| format!("  {command}")));
        }
        lines.join("\n")
    }

    /// Dissolves the group of the selected task.
    fn ungroup(&mut self) -> Vec<Action> {
        let task = self.holdable().map(|(task, _)| task);
        let task = task.filter(|task| self.plan.graph.group_of(*task).is_some());
        let Some(task) = task else {
            let text =
                "Select a task that is in a group and has not started, to dissolve the group";
            self.notice = Some(text.into());
            return Vec::new();
        };
        self.send(|path| Command::UngroupTasks { path, task })
    }

    fn confirmed(&mut self, confirm: Confirm) -> Vec<Action> {
        match confirm {
            Confirm::Stop => self.send(|path| Command::Stop { path }),
            Confirm::Quit => vec![Action::Quit],
            Confirm::Cancel(assignment) => {
                let sent = self.send(|_| Command::Cancel { assignment });
                self.decided(Decided::Cancelled, Target::Decide(assignment), sent)
            }
            Confirm::Accept(proposal, revision) => {
                let sent = self.send(|_| Command::Accept { proposal, revision });
                self.decided(Decided::Accepted, Target::Proposal(proposal), sent)
            }
            Confirm::Approve(assignment, commit) => {
                let sent = self.send(|_| Command::Approve { assignment, commit });
                self.decided(Decided::Approved, Target::Decide(assignment), sent)
            }
            Confirm::ApproveApproach(work, version) => self.approve_approach(work, version),
            Confirm::Dismiss(question) => {
                let sent = self.send(|path| Command::DismissQuestion { path, question });
                self.decided(Decided::Dismissed, Target::Question(question), sent)
            }
            Confirm::LeaveReview(assignment) => {
                self.reviews.remove(&assignment);
                self.requested = None;
                self.chosen = Some(View::Output);
                Vec::new()
            }
            Confirm::StartFresh => self.start_fresh(),
            Confirm::StopArchitect(idea, since) => self.stop_architect(idea, since),
            Confirm::TakeBack(what) => self.take_back(what),
            Confirm::Open(address) => vec![Action::Open(address)],
            Confirm::CloseIdea(idea) => self.send(|path| Command::CloseIdea { path, idea }),
            Confirm::DismissInIdea(idea, question) => {
                self.send(|path| Command::DismissIdeaQuestion {
                    path,
                    idea,
                    question,
                })
            }
            Confirm::DecideRest(idea) => self.decide_rest(idea),
            Confirm::PlanIdea(idea, draft) => self.plan_idea(idea, draft),
            Confirm::RemoveImage(task, image) => self.remove_image(task, image),
            Confirm::Trust(commands) => self.send(|path| Command::Trust { path, commands }),
            Confirm::Promote { commit, .. } => self.promote(commit),
        }
    }

    /// Handles the keys that act on what the middle pane shows.
    fn decide(&mut self, key: KeyCode) -> Option<Vec<Action>> {
        if key == handed_over::KEY {
            return self.hand_over();
        }
        if let Some(proposal) = self.shown_proposal() {
            let (id, revision, fits) = (proposal.id, proposal.revision, proposal.result.is_ok());
            match key {
                KeyCode::Char('a') if fits => {
                    self.confirming = Some(Confirm::Accept(id, revision));
                }
                KeyCode::Char('x') => self.open_form(Purpose::Rejection { proposal: id }),
                _ => return None,
            }
            return Some(Vec::new());
        }
        if let Some(id) = self.shown_question().map(|question| question.id) {
            match key {
                KeyCode::Char('a') => self.answer(Asked::Planner(id)),
                KeyCode::Char('x') => self.confirming = Some(Confirm::Dismiss(id)),
                _ => return None,
            }
            return Some(Vec::new());
        }
        if self.reject_key(key) {
            return Some(Vec::new());
        }
        let view = self.view();
        if view == View::Review {
            return (self.wide_key(key) || self.review_key(key)).then(Vec::new);
        }
        if view == View::SoFar && self.changes_key(key) {
            return Some(Vec::new());
        }
        // The graph and the log do not show the work of one task.
        let shows_work = matches!(
            view,
            View::Output | View::SoFar | View::Progress | View::Approach | View::Instructions
        );
        let work = self.work().filter(|_| shows_work)?;
        let (assignment, state) = (work.id, work.state);
        match key {
            // The buttons are visible in all views of the task. Without the changes there is
            // nothing to approve.
            KeyCode::Char('a' | 'r') if state == AssignmentState::InReview => {
                return self.review_key(key).then(Vec::new);
            }
            KeyCode::Char('a' | 'r') if work.waiting_approach().is_some() => {
                self.approach_key(key);
            }
            KeyCode::Char('a') if state == AssignmentState::NeedsInput => {
                self.answer_worker(assignment);
            }
            KeyCode::Char('c') if !state.is_finished() => {
                self.confirming = Some(Confirm::Cancel(assignment));
            }
            KeyCode::Char('r') if state == AssignmentState::Failed => {
                let sent = self.send(|_| Command::Retry { assignment });
                return Some(self.decided(Decided::Retried, Target::Decide(assignment), sent));
            }
            _ => return None,
        }
        Some(Vec::new())
    }

    /// Whether the key means something for a review.
    fn review_key(&mut self, key: KeyCode) -> bool {
        let Some(work) = self.work().map(|work| work.id) else {
            return false;
        };
        let decides = matches!(key, KeyCode::Char('a' | 'r' | 'c'));
        if decides && self.reviews.contains_key(&work) && self.was_led_here() {
            return true;
        }
        let has_focus = self.panes.focused() == Pane::Details;
        let has_draft = self.unsent_before_approval(work).next().is_some();
        let Some(reviewing) = self.reviews.get_mut(&work) else {
            return false;
        };
        match key {
            KeyCode::Char(']') => reviewing.move_to_file(true),
            KeyCode::Char('[') => reviewing.move_to_file(false),
            KeyCode::Char('f') => self.open_files(),
            KeyCode::Char('e') if self.seen.can_fold.get() => self.seen.toggle(),
            KeyCode::Right | KeyCode::Char('l') if has_focus => reviewing.move_to_file(true),
            KeyCode::Left | KeyCode::Char('h') if has_focus => reviewing.move_to_file(false),
            KeyCode::Char('c') => {
                let row = reviewing.cursor;
                if reviewing.file(row).is_none() {
                    self.notice = Some("Move to a line of a file to comment on it".into());
                    return true;
                }
                let commit = reviewing.review.commit.clone();
                let place = reviewing.place(row);
                self.open_form(Purpose::Comment {
                    assignment: work,
                    commit,
                    row,
                    place,
                });
            }
            KeyCode::Char('r') => {
                let commit = reviewing.review.commit.clone();
                self.open_form(Purpose::Changes {
                    assignment: work,
                    commit,
                });
            }
            // An approval would drop the comments.
            KeyCode::Char('a') if !reviewing.comments.is_empty() => {
                self.notice =
                    Some("Press r to send your comments, or press esc to drop them".into());
            }
            KeyCode::Char('a') if has_draft => {
                let text = "You have unsent text about this work. Send it, or empty its box";
                self.notice = Some(text.into());
            }
            KeyCode::Char('a') => {
                let commit = reviewing.review.commit.clone();
                self.confirming = Some(Confirm::Approve(work, commit));
            }
            _ => return false,
        }
        true
    }

    /// Handles the keys that move something in the pane with the focus.
    fn move_by_key(&mut self, key: KeyCode) {
        let pane = self.panes.focused();
        let (x, y) = match key {
            KeyCode::Down | KeyCode::Char('j') => (0, 1),
            KeyCode::Up | KeyCode::Char('k') => (0, -1),
            KeyCode::Right | KeyCode::Char('l') => (1, 0),
            KeyCode::Left | KeyCode::Char('h') => (-1, 0),
            KeyCode::PageDown | KeyCode::PageUp => {
                let step = page(key);
                match pane {
                    Pane::Planner => self.chat.follow.move_by(step),
                    // The arrows move through the tasks, and these keys through the text beside.
                    _ if self.panes.is_visible(Pane::Details) => self.scroll_details(step),
                    _ => self.select_next(step),
                }
                return;
            }
            _ => return,
        };
        match pane {
            Pane::Tasks => self.select_next(y),
            Pane::Details if self.view() == View::Graph => {
                self.select_neighbor(match (x, y) {
                    (0, 1) => Direction::Down,
                    (0, _) => Direction::Up,
                    (1, _) => Direction::Right,
                    _ => Direction::Left,
                });
            }
            Pane::Details => self.scroll_details(y),
            Pane::Planner => self.chat.follow.move_by(y),
        }
    }

    /// A positive step shows what is further down.
    fn scroll_details(&mut self, step: isize) {
        match self.view() {
            View::Review | View::SoFar => {
                if let Some(reviewing) = self.shown_diff() {
                    reviewing.move_by(step);
                }
            }
            // Texts are read from the start, and those that grow from the end.
            View::Output | View::Log => self.details_follow.move_by(step),
            View::Changes
            | View::Question
            | View::Progress
            | View::Approach
            | View::Instructions
            | View::Graph => {
                scroll(&self.details_scroll, step);
            }
        }
    }

    /// Scrolls the text next to the box in which the user writes.
    fn scroll_beside(&mut self, step: isize) {
        let is_message = self.form.as_ref().map(|form| &form.purpose) == Some(&Purpose::Message);
        let area = if self.board.is_open() {
            Area::Column(self.board.current(&Cards::of(self.known()), self.selection))
        } else if self.spent.is_open() {
            Area::Usage
        } else if self.ideas.is_open() && self.choosing().is_none() {
            Area::Idea
        } else if is_message && self.panes.is_visible(Pane::Planner) {
            Area::Pane(Pane::Planner)
        } else if self.choosing().is_some() {
            return self.scroll_question_or_text(step);
        } else {
            Area::Pane(Pane::Details)
        };
        self.wheel(Some(area), 0, step);
    }

    /// Opens a form next to what it is about, with the text that the user has left there.
    fn open_form(&mut self, purpose: Purpose) {
        self.leave();
        self.after = None;
        match purpose {
            // It has a place for them of its own.
            _ if self.covers_panes() => {}
            Purpose::Message => self.panes.focus(Pane::Planner),
            Purpose::Answer { .. } => {
                self.as_graph = false;
                self.details_follow.reset();
                self.panes.show(Pane::Details);
            }
            Purpose::Changes { .. } => self.show_view(View::Review),
            Purpose::Approach { .. } => self.show_view(View::Approach),
            _ => self.panes.show(Pane::Details),
        }
        let mut drafts = self.drafts.iter();
        let draft = drafts.position(|draft| draft.purpose.is_same(&purpose));
        self.form = Some(match draft {
            Some(index) => self.drafts.remove(index),
            None => {
                let unsent = match purpose {
                    Purpose::Message => self.chat.take_unsent(),
                    Purpose::Idea(_) => self.take_unsent_idea(),
                    _ => None,
                };
                match unsent {
                    Some(unsent) => {
                        let mut form = Form::new(purpose, &unsent.text);
                        form.images = unsent.images;
                        form
                    }
                    None => {
                        let earlier = self.comment(&purpose).unwrap_or_default().to_owned();
                        Form::new(purpose, &earlier)
                    }
                }
            }
        });
    }

    /// Does something else, and keeps the text as a draft.
    fn leave(&mut self) {
        let Some(mut form) = self.form.take() else {
            return;
        };
        if form.over.is_some() {
            self.notice = dropped(&[form]);
            return;
        }
        if let Purpose::Description { title } = &form.purpose
            && form.is_empty()
        {
            // The title is what is left of the text.
            form = Form::new(Purpose::Title, &title.clone());
        }
        let text = form.text();
        let earlier = self.comment(&form.purpose).unwrap_or_default();
        if !form.images.is_empty() || text.trim() != earlier.trim() && !form.is_empty() {
            self.drafts.push(form);
        }
    }

    /// The comment or the answer that this text would replace.
    fn comment(&self, purpose: &Purpose) -> Option<&str> {
        let (assignment, row) = match purpose {
            Purpose::Comment {
                assignment, row, ..
            } => (assignment, row),
            Purpose::Answer {
                asked,
                topic,
                writing,
            } => return Some(self.written(*asked, *topic, *writing)),
            _ => return None,
        };
        let comment = self.reviews.get(assignment)?.comments.get(row)?;
        Some(comment)
    }

    /// The unsent texts about this work, without the one that the user writes now.
    pub fn unsent_about(&self, work: AssignmentId) -> impl Iterator<Item = &Form> {
        let drafts = self.drafts.iter();
        drafts.filter(move |draft| draft.purpose.assignment() == Some(work))
    }

    /// Why a text cannot be sent any more, if what it is about is gone.
    fn over(&self, purpose: &Purpose) -> Option<&'static str> {
        let work = |id: &AssignmentId| self.assignments.iter().find(|work| work.id == *id);
        match purpose {
            // A message to a worker is kept, see `check_message_to_worker`.
            Purpose::Title
            | Purpose::Description { .. }
            | Purpose::Message
            | Purpose::Idea(_)
            | Purpose::Worker { .. } => None,
            Purpose::Answer { asked, .. } => self.answer_over(*asked),
            Purpose::Approach {
                assignment,
                version,
            } => self.approach_over(*assignment, *version),
            Purpose::Comment {
                assignment, commit, ..
            }
            | Purpose::Changes { assignment, commit } => {
                let work = work(assignment);
                if work.is_none_or(|work| work.state != AssignmentState::InReview) {
                    return Some(work.map_or(DECIDED, not_waiting));
                }
                let known = self.reviews.get(assignment);
                let is_same = known.is_none_or(|known| {
                    let is_there = match purpose {
                        Purpose::Comment { row, place, .. } => {
                            *row < known.rows.len() && known.place(*row) == *place
                        }
                        _ => true,
                    };
                    known.review.commit == *commit && is_there
                });
                (!is_same).then_some("There is a newer version of this work")
            }
            Purpose::Hold { task } => {
                let mut states = self.plan.states.iter();
                match states.find(|now| now.task == *task) {
                    None => Some("This task is not in the plan any more"),
                    Some(now) if now.progress != Progress::Open => {
                        Some("This task has started, so it cannot be put on hold any more")
                    }
                    Some(now) if now.readiness == Readiness::OnHold => {
                        Some("This task is on hold already")
                    }
                    Some(_) => None,
                }
            }
            Purpose::Pause { assignment } => self.pause_over(*assignment),
            Purpose::RejectWork { assignment } => {
                let work = work(assignment);
                let waits = work.is_some_and(|work| work.state == AssignmentState::InReview);
                (!waits).then(|| work.map_or(DECIDED, not_waiting))
            }
            Purpose::Rejection { proposal } => {
                let mut proposals = self.plan.proposals.iter();
                let waits = proposals.any(|waiting| waiting.id == *proposal);
                (!waits).then_some("This proposal does not wait for you any more")
            }
        }
    }

    /// Makes sure that no text is sent to anything but what it was written for.
    fn check_texts(&mut self) {
        let form = self.form.as_ref().filter(|form| form.over.is_none());
        if let Some(reason) = form.and_then(|form| self.over(&form.purpose)) {
            self.notice = Some(reason.into());
            self.form
                .iter_mut()
                .for_each(|form| form.over = Some(reason));
        }
        let mut gone = Vec::new();
        for mut draft in std::mem::take(&mut self.drafts) {
            draft.over = self.over(&draft.purpose);
            if draft.over.is_some() {
                gone.push(draft);
            } else {
                self.drafts.push(draft);
            }
        }
        if let Some(notice) = dropped(&gone) {
            self.notice = Some(notice);
        }
    }

    /// Copies a text, and says so. No terminal tells whether it has done it.
    fn copy(&mut self, text: &str) -> Vec<Action> {
        let text = text::clean(text);
        if text.trim().is_empty() {
            return Vec::new();
        }
        if text.len() > clipboard::LIMIT {
            self.notice = Some(format!(
                "Nothing was copied, because {} are {} KB and the limit is {} KB",
                clipboard::size(&text),
                text.len().div_ceil(1000),
                clipboard::LIMIT / 1000,
            ));
            return Vec::new();
        }
        self.notice = None;
        self.copied = Some(format!("Sent {} to the clipboard", clipboard::size(&text)));
        vec![Action::Copy(text)]
    }

    /// Copies the last block of code in the conversation.
    pub fn newest_code(&self) -> Option<Rc<str>> {
        let messages = self.talk().messages.iter().rev();
        let mut messages = messages.filter(|message| message.speaker != Speaker::Event);
        messages.find_map(|message| markdown::last_code(&message.text))
    }

    fn copy_newest_code(&mut self) -> Vec<Action> {
        match self.newest_code() {
            Some(code) => self.copy(&code),
            None => {
                self.notice = Some("There is no code in the conversation".into());
                Vec::new()
            }
        }
    }

    /// Moves the text while the mouse selects beyond its edge. Call it again and again, see
    /// [`Self::idle`].
    pub fn scroll_selection(&mut self, now: Instant) {
        self.scroll_dragged(now);
        let selecting = self.selecting.get_mut();
        let (region, step) = (selecting.dragged(), selecting.beyond());
        if step == 0 {
            self.moved = None;
            return;
        }
        if self.moved.is_some_and(|at| now.duration_since(at) < STEP) {
            return;
        }
        self.moved = Some(now);
        let area = match region {
            Some(Region::Conversation) if self.ideas.is_open() => Area::Idea,
            Some(Region::Conversation) => Area::Pane(Pane::Planner),
            Some(Region::Question) => Area::Question,
            _ if self.ideas.is_open() => Area::Settled,
            _ => Area::Pane(Pane::Details),
        };
        self.wheel(Some(area), 0, step);
    }

    /// How long nothing has to move and no time changes, if nothing happens.
    pub fn idle(&self, now: Instant) -> Option<Duration> {
        if self.selecting.borrow().beyond() == 0 {
            // The mark of a place ends.
            let place = self.place.as_ref();
            let left = place.and_then(|place| place.left((self.clock)()));
            let left = left.map(Duration::from_millis);
            let time = self.elapsed.idle((self.clock)());
            let waits = [left, time, self.pointer_idle(), self.drag_idle(now)];
            return waits.into_iter().flatten().min();
        }
        let since = self.moved.map(|at| now.duration_since(at));
        Some(since.map_or(Duration::ZERO, |since| STEP.saturating_sub(since)))
    }

    /// How many steps of the wheel can be handled before the screen has to be drawn.
    pub fn most_steps(&self, mouse: &MouseEvent) -> usize {
        let position = Position::new(mouse.column, mouse.row);
        let is_notice = self.hits.borrow().area(position) == Some(Area::Notice);
        // Only what was drawn counts as read.
        match is_notice && !self.notices.is_complete(&self.notice_text()) {
            true => 1,
            false => usize::MAX,
        }
    }

    fn mouse(&mut self, mouse: MouseEvent) -> Vec<Action> {
        if self.drags_scrollbar(mouse) {
            return Vec::new();
        }
        if let Some(actions) = self.drags_card(mouse) {
            return actions;
        }
        if self.find.is_some() {
            return self.find_mouse(mouse);
        }
        if self.theme_list.is_some() {
            return self.theme_mouse(mouse);
        }
        if self.permission_list.is_some() {
            return self.permission_mouse(mouse);
        }
        if self.files.is_some() {
            return self.files_mouse(mouse);
        }
        if self.ready.is_some() && self.confirming.is_none() {
            return self.ready_mouse(mouse);
        }
        if self.help == Help::Short && self.confirming.is_none() {
            return self.help_mouse(mouse);
        }
        let position = Position::new(mouse.column, mouse.row);
        let area = self.hits.borrow().area(position);
        if area == Some(Area::Graph) && self.wheel_zooms(&mouse) {
            return Vec::new();
        }
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.dragged = position;
                self.selects_text = false;
                self.panes.release();
                self.pressed = None;
                self.copied = None;
                self.selecting.get_mut().clear();
                let now = self.animations.now();
                if self.hits.borrow().has_slid(position, now) {
                    return Vec::new();
                }
                if self.hits.borrow().is_new(position, self.caution) {
                    return Vec::new();
                }
                let target = self.hits.borrow().target(position);
                // The keys for the selected link are buttons, too.
                self.linked
                    .take_if(|_| !matches!(target, Some(Target::Key(_))));
                match target {
                    // This is about the panes and nothing in them, so everything else stays.
                    Some(Target::Border(pane)) => {
                        self.panes.grab(pane, position.x, Instant::now());
                        return Vec::new();
                    }
                    Some(Target::Toggle(pane)) if self.confirming.is_none() => {
                        self.toggle_pane(pane);
                        return Vec::new();
                    }
                    _ => {}
                }
                // The box has buttons for its keys, too.
                let is_text = matches!(area, Some(Area::Form | Area::Draft))
                    && !matches!(
                        target,
                        Some(Target::Typed(_) | Target::Image(_) | Target::Preview(_))
                    );
                if is_text && self.confirming.is_none() {
                    if area == Some(Area::Draft) {
                        self.notice = None;
                        self.open_form(self.message_purpose());
                    }
                    if let Some(form) = &mut self.form {
                        form.editor.click(position, false);
                        self.selects_text = true;
                    }
                    return Vec::new();
                }
                // With another key, the click is for the terminal.
                if self.confirming.is_none() && mouse.modifiers.is_empty() {
                    self.pressed = Some(self.press(position, area, target));
                    // The user can go on writing after a drag, but sees at once that it reacts.
                    // The keys of a pane depend on the focus, and must not change below it.
                    let is_key = matches!(target, Some(Target::Key(_)));
                    if let (None, Some(Area::Pane(pane)), false) = (&self.form, area, is_key) {
                        self.panes.focus(pane);
                    }
                    return Vec::new();
                }
                return self.click(area, target);
            }
            MouseEventKind::Up(MouseButton::Left) => {
                self.panes.release();
                let pressed = self.pressed.take();
                if let Released::Text(text) = self.selecting.get_mut().release(position) {
                    return self.copy(&text);
                }
                if let Some(pressed) = pressed.filter(|pressed| pressed.position == position) {
                    return self.released(pressed);
                }
            }
            MouseEventKind::Drag(MouseButton::Left) if self.panes.grabbed().is_some() => {
                self.panes.drag_to(position.x);
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                self.pressed.take_if(|pressed| pressed.position != position);
                let from = std::mem::replace(&mut self.dragged, position);
                if self.selects_text {
                    if let Some(form) = &mut self.form {
                        form.editor.click(position, true);
                    }
                } else if self.selecting.get_mut().drag(position) {
                    // It selects text, and drawing shows it.
                } else if area == Some(Area::Graph) {
                    let moved = |from: u16, to: u16| from as isize - to as isize;
                    self.pan_by(moved(from.x, position.x), moved(from.y, position.y));
                }
            }
            // Terminals without a horizontal wheel can use shift.
            MouseEventKind::ScrollDown if mouse.modifiers.contains(KeyModifiers::SHIFT) => {
                self.wheel(area, WHEEL, 0);
            }
            MouseEventKind::ScrollUp if mouse.modifiers.contains(KeyModifiers::SHIFT) => {
                self.wheel(area, -WHEEL, 0);
            }
            MouseEventKind::ScrollDown => self.wheel(area, 0, WHEEL),
            MouseEventKind::ScrollUp => self.wheel(area, 0, -WHEEL),
            MouseEventKind::ScrollRight => self.wheel(area, WHEEL, 0),
            MouseEventKind::ScrollLeft => self.wheel(area, -WHEEL, 0),
            _ => {}
        }
        Vec::new()
    }

    /// Hides or shows a side pane with the mouse. Only a text box that would be hidden is left.
    fn toggle_pane(&mut self, pane: Pane) {
        self.notice = None;
        let written = self.form.as_ref().map(|form| &form.purpose);
        if pane == Pane::Planner && written == Some(&Purpose::Message) {
            self.leave();
        }
        self.panes.toggle(pane);
    }

    /// What happens when the button is released at the same place. Until then, a drag can begin.
    fn press(&mut self, position: Position, area: Option<Area>, target: Option<Target>) -> Pressed {
        let marked = self.marked_at(position);
        let selecting = self.selecting.get_mut();
        // Everything else in a text is a button.
        let is_row = matches!(
            target,
            None | Some(
                Target::Row(_)
                    | Target::Related(_)
                    | Target::Fold(_)
                    | Target::Question(_)
                    | Target::IdeaQuestion(..)
            )
        );
        if marked.is_some() || is_row {
            selecting.press(position, Instant::now());
        }
        if marked.is_some() || !matches!(target, None | Some(Target::Row(_))) {
            // The next click is no second one, because this one does something else.
            selecting.forget_clicks();
        }
        Pressed {
            position,
            area,
            on: marked.unwrap_or(PressedOn::Target(target)),
        }
    }

    /// The link, the number of a task or the button for code at a position.
    fn marked_at(&self, position: Position) -> Option<PressedOn> {
        let (mark, text) = self.hits.borrow().link(position)?;
        let links = self.markdown.links();
        if let Some(code) = links.code(mark) {
            return Some(PressedOn::Code(code));
        }
        if let Some(task) = links.task(mark) {
            return Some(PressedOn::Task(task));
        }
        if let Some(image) = links.image(mark) {
            return Some(PressedOn::Image(image));
        }
        let (_, address) = links.find(mark)?;
        let is_readable = text == address.as_str();
        Some(PressedOn::Link {
            address,
            is_readable,
        })
    }

    /// A click is complete.
    fn released(&mut self, pressed: Pressed) -> Vec<Action> {
        let target = match pressed.on {
            // Something else can be there by now.
            PressedOn::Target(target) => {
                if self.hits.borrow().is_new(pressed.position, self.caution) {
                    return Vec::new();
                }
                let time = self.animations.now();
                if self.hits.borrow().has_slid(pressed.position, time) {
                    return Vec::new();
                }
                let now = self.hits.borrow().target(pressed.position);
                return self.click(pressed.area, target.filter(|_| now == target));
            }
            on => on,
        };
        // The user goes on writing after a look at a link.
        if self.form.is_none() {
            self.click(pressed.area, None);
        }
        self.follow(target)
    }

    /// Does what a link, the number of a task or the button for code is for.
    fn follow(&mut self, target: PressedOn) -> Vec<Action> {
        match target {
            PressedOn::Code(code) => return self.copy(&code),
            PressedOn::Task(task) => self.open_task(task),
            PressedOn::Image(image) => return self.open_image(&image),
            PressedOn::Link {
                address,
                is_readable: true,
            } => return vec![Action::Open(address)],
            PressedOn::Link { address, .. } => self.confirming = Some(Confirm::Open(address)),
            PressedOn::Target(_) => {}
        }
        Vec::new()
    }

    /// Shows the task whose number was clicked in a text.
    fn open_task(&mut self, task: TaskId) {
        if self.plan.graph.task(task).is_none() {
            self.notice = Some(format!("Task {} is not in the plan any more", task.0));
            return;
        }
        // The middle must go on showing what the user writes about, so such a text becomes a draft.
        if self.writes_beside_details() {
            self.leave();
        }
        self.as_graph = false;
        self.activate(Target::Show(Selection::Task(task)));
    }

    #[cfg(test)]
    pub fn last_pressed(&self) -> Position {
        self.dragged
    }

    fn click(&mut self, area: Option<Area>, target: Option<Target>) -> Vec<Action> {
        if self.confirming.is_some() {
            // Like a key, a click on anything else means no.
            if let Some(Target::Key(key)) = target {
                return self.key(key);
            }
            self.confirming = None;
            return Vec::new();
        }
        if let Some(Target::Typed(key)) = target {
            return self.key(key);
        }
        if let Some(Target::Image(index)) = target {
            // It belongs to the text box, which stays open.
            self.remove_draft(index);
            return Vec::new();
        }
        if let Some(Target::Preview(index)) = target {
            return self.open_draft(index);
        }
        if target == Some(Target::Newest) {
            // It only scrolls, so the text box stays open.
            self.talk().show_newest();
            return Vec::new();
        }
        if matches!(target, Some(Target::Key(key)) if opens_find(key)) {
            // The text box stays open below it.
            self.open_find();
            return Vec::new();
        }
        self.notice = None;
        self.leave();
        self.click_beside_choice(area, target);
        if target != Some(Target::Key(KeyCode::Char('o').into())) {
            self.after = None;
        }
        match area {
            Some(Area::Pane(pane)) => self.panes.focus(pane),
            Some(Area::Graph) => self.panes.focus(Pane::Details),
            Some(
                Area::Column(_)
                | Area::Help
                | Area::Notice
                | Area::Form
                | Area::Draft
                | Area::Question
                | Area::Options
                | Area::Find
                | Area::FindText
                | Area::Ready
                | Area::Themes
                | Area::Permissions
                | Area::Decision
                | Area::Usage
                | Area::Idea
                | Area::Ideas
                | Area::Settled
                | Area::Files,
            )
            | None => {}
        }
        target.map_or(Vec::new(), |target| self.activate(target))
    }

    fn activate(&mut self, target: Target) -> Vec<Action> {
        match target {
            Target::Pane(_)
            | Target::View(_)
            | Target::Proposal(_)
            | Target::Question(_)
            | Target::Decide(_)
            | Target::Show(_)
            | Target::Found(_) => self.uncover_panes(),
            Target::Key(_)
            | Target::Typed(_)
            | Target::Select(_)
            | Target::Finished(_)
            | Target::Column(_)
            | Target::Usage(_)
            | Target::Idea(_)
            | Target::IdeaQuestion(..)
            | Target::IdeaDraft(_)
            | Target::More(_)
            | Target::Row(_)
            | Target::Related(_)
            | Target::Fold(_)
            | Target::Border(_)
            | Target::Choice(_)
            | Target::Model(_)
            | Target::Theme(_)
            | Target::Permission(_)
            | Target::ChangePermission(_)
            | Target::Decisions
            | Target::Decision(_)
            | Target::File(_)
            | Target::Image(_)
            | Target::Preview(_)
            | Target::Newest
            | Target::Trust
            | Target::Reject
            | Target::Scrollbar(_)
            | Target::Toggle(_) => {}
        }
        match target {
            Target::Key(key) | Target::Typed(key) => return self.key(key),
            Target::Choice(spot) => return self.choice_click(spot),
            Target::Model(row) => return self.click_model(row),
            Target::Image(index) => self.remove_draft(index),
            Target::Reject => self.reject(),
            Target::Preview(index) => return self.open_draft(index),
            Target::Pane(pane) => self.panes.focus(pane),
            Target::Toggle(pane) => self.toggle_pane(pane),
            Target::Newest => self.talk().show_newest(),
            Target::Trust => {
                let is_read = self.notices.is_complete(&self.notice_text());
                if !is_read || self.untrusted().is_empty() {
                    return self.trust();
                }
                self.confirming = Some(Confirm::Trust(self.untrusted().to_vec()));
            }
            // The mouse holds it, which is no click.
            Target::Border(_) | Target::Scrollbar(_) => {}
            Target::View(view) => {
                self.show_view(view);
                self.widen_review();
            }
            Target::Proposal(id) => {
                self.open_question = None;
                self.open_proposal = Some(id);
                self.as_graph = false;
                self.panes.focus(Pane::Details);
            }
            Target::Question(id) => {
                self.uncover();
                self.open_question = Some(id);
                self.answer(Asked::Planner(id));
            }
            Target::Decide(id) => {
                self.uncover();
                self.as_graph = false;
                self.chosen = None;
                self.select(self.selection_of(id));
                self.panes.focus(Pane::Details);
                self.open();
            }
            Target::Column(column) => self.board.choose(column),
            Target::Usage(spot) => return self.click_used(spot),
            Target::Idea(id) => self.open_idea(id),
            Target::IdeaQuestion(idea, question) => self.ask_about_idea(idea, question),
            Target::IdeaDraft(idea) => self.open_idea_draft(idea),
            Target::Select(selection) if self.board.is_open() => {
                self.board.clicked();
                if self.selection == Some(selection) {
                    self.open_card();
                } else {
                    self.uncover();
                    self.select(selection);
                }
            }
            Target::Select(selection) => {
                let was_selected = self.selection == Some(selection);
                if self.panes.focused() == Pane::Tasks {
                    self.uncover();
                }
                if was_selected {
                    self.finished.leave();
                    self.open();
                } else if self.panes.focused() == Pane::Tasks {
                    self.select_in_list(selection);
                } else {
                    self.select(selection);
                }
            }
            Target::Finished(section) => self.click_finished(section),
            Target::Show(selection) => {
                self.select_in_list(selection);
                self.panes.show(Pane::Details);
            }
            // The search, and the lists of themes, permissions and files handle the mouse themselves.
            Target::Found(_)
            | Target::Theme(_)
            | Target::Permission(_)
            | Target::ChangePermission(_)
            | Target::Decision(_)
            | Target::File(_) => {}
            Target::Decisions => self.open_decisions(),
            Target::Related(row) => self.follow_related(row),
            Target::Fold(entry) => {
                self.details_follow.hold();
                self.output.toggle(entry);
            }
            Target::More(Row::Needs) => self.needs_pages.next(),
            Target::More(Row::Now) => self.now_pages.next(),
            Target::More(Row::Tabs) => self.tab_pages.next(),
            Target::Row(row) => {
                let can_comment = self.view() == View::Review;
                match self.shown_diff() {
                    Some(reviewing) if reviewing.cursor != row => {
                        reviewing.go_to(row);
                    }
                    _ if !can_comment => {}
                    _ => {
                        self.review_key(KeyCode::Char('c'));
                    }
                }
            }
        }
        Vec::new()
    }

    fn wheel(&mut self, area: Option<Area>, x: isize, y: isize) {
        if self.confirming.is_some() {
            return;
        }
        if self.opening.failed.is_some() && !self.help.is_open() {
            scroll(&self.details_scroll, y);
            return;
        }
        let has_details = self.hits.get_mut().scrollbars.has_details();
        match area {
            Some(Area::Help) => scroll(&self.help_scroll, y),
            Some(Area::Notice) => self.notices.move_by(y),
            Some(Area::Graph) => self.pan_by(x * 2, y),
            Some(Area::Column(column)) => self.board.scroll(column, y),
            Some(Area::Usage) => self.wheel_used(y),
            Some(Area::Idea) => self.talk().follow.move_by(y),
            Some(Area::Ideas) => scroll(&self.ideas.top, y),
            Some(Area::Settled) => self.ideas.scroll_settled(y),
            Some(Area::Question) => self.scroll_question(y),
            Some(Area::Options) => self.wheel_over_options(y),
            // Usually the list takes all of the pane while the user writes below it.
            Some(Area::Pane(Pane::Details))
                if self.choosing().is_some() && self.form.is_some() && !has_details =>
            {
                self.scroll_question(y);
            }
            Some(Area::Form) => self.form.iter().for_each(|form| form.editor.scroll(y)),
            Some(Area::Draft) => {
                let draft = self.draft(&self.message_purpose());
                draft.iter().for_each(|draft| draft.editor.scroll(y));
            }
            // The middle must go on showing what the user writes about.
            Some(Area::Pane(Pane::Tasks)) if self.keeps_tasks() => {
                scroll(&self.tasks_top, y);
            }
            Some(Area::Pane(Pane::Tasks)) if y != 0 => self.select_next(y.signum()),
            Some(Area::Pane(Pane::Planner)) => self.chat.follow.move_by(y),
            Some(Area::Pane(Pane::Details))
                if matches!(self.view(), View::Review | View::SoFar) =>
            {
                match self.shown_diff() {
                    Some(reviewing) if x != 0 => reviewing.scroll_line(x),
                    Some(reviewing) => reviewing.scroll_by(y),
                    None => {}
                }
            }
            Some(Area::Pane(Pane::Details)) => self.scroll_details(y),
            // What covers everything else handles the mouse itself.
            Some(
                Area::Pane(Pane::Tasks)
                | Area::Find
                | Area::FindText
                | Area::Ready
                | Area::Themes
                | Area::Permissions
                | Area::Decision
                | Area::Files,
            )
            | None => {}
        }
    }

    /// Whether the user writes about something in the middle pane.
    pub fn writes_beside_details(&self) -> bool {
        let form = self.form.as_ref();
        form.is_some_and(|form| form.purpose != Purpose::Message)
    }

    /// Whether the list of tasks can be scrolled away from the selected one.
    pub fn keeps_tasks(&self) -> bool {
        self.writes_beside_details() || self.tasks_stay.get() == Some(self.selection)
    }

    /// The text that the user has left there.
    pub fn draft(&self, purpose: &Purpose) -> Option<&Form> {
        let mut drafts = self.drafts.iter();
        drafts.find(|draft| draft.purpose.is_same(purpose))
    }

    fn pan_by(&mut self, x: isize, y: isize) {
        if self.shows_picture() {
            return self.graph_view.pan(x, y);
        }
        let (column, row) = self.pan.get();
        self.pan.set((
            column.saturating_add_signed(x),
            row.saturating_add_signed(y),
        ));
    }

    /// Everything that waits for a decision of the user, most important first. Paused work is put
    /// aside, so it is not there.
    pub fn decisions(&self) -> Vec<Decision> {
        let ideas = self.ideas.summaries();
        self.shown_as(needs::decisions(self.known(), &self.chat.questions, ideas))
    }

    /// The same with paused work, about which the user can decide, too.
    fn possible_decisions(&self) -> Vec<Decision> {
        let ideas = self.ideas.summaries();
        self.shown_as(needs::possible_decisions(
            self.known(),
            &self.chat.questions,
            ideas,
        ))
    }

    /// Where a click on these leads, and which of them is open.
    fn shown_as(&self, needs: Vec<Need>) -> Vec<Decision> {
        let decision = |need| {
            let Need {
                kind,
                title,
                about,
                since,
            } = need;
            let target = match about {
                About::Proposal(id) => Target::Proposal(id),
                About::Question(id) => Target::Question(id),
                About::Idea(id) if kind == Kind::IdeaDraft => Target::IdeaDraft(id),
                About::Idea(id) => Target::IdeaQuestion(id, None),
                About::Work(id) => Target::Decide(id),
            };
            let is_open = match about {
                About::Idea(id) => self.ideas.shows(id),
                _ => self.is_shown(kind, target),
            };
            Decision {
                kind,
                title,
                target,
                is_open,
                since,
            }
        };
        needs.into_iter().map(decision).collect()
    }

    /// What the user calls this work. Only tasks have numbers.
    pub fn name(&self, id: AssignmentId) -> String {
        let mut assignments = self.assignments.iter();
        let found = assignments.find(|a| a.id == id);
        if let Some(work) = found.filter(|work| !work.group.is_empty()) {
            return format!("tasks {}", numbers_of(work));
        }
        if let Some(task) = self.task_of(id) {
            return format!("task {}", task.0);
        }
        found.map_or("this work".into(), |a| format!("\"{}\"", a.title))
    }

    /// Shows the selection in detail, and asks for the decision that it needs, if any.
    fn open(&mut self) {
        self.open_selection();
        self.widen_review();
    }

    fn open_selection(&mut self) {
        let was_visible = self.panes.is_visible(Pane::Details);
        self.panes.focus(Pane::Details);
        // The user has to see first what this is about.
        if let Some(id) = self.shown_question().map(|question| question.id)
            && was_visible
        {
            self.answer(Asked::Planner(id));
            return;
        }
        if !was_visible || self.open_proposal.is_some() || self.selection.is_none() {
            return;
        }
        if self.as_graph {
            self.as_graph = false;
            return;
        }
        let Some(work) = self.work() else {
            return;
        };
        match work.state {
            AssignmentState::NeedsInput if work.waiting_approach().is_some() => {
                self.approach_key(KeyCode::Enter);
            }
            AssignmentState::NeedsInput => {
                let id = work.id;
                self.answer_worker(id);
            }
            AssignmentState::InReview => {
                self.chosen = Some(View::Review);
                // An earlier request may have failed.
                self.requested = None;
            }
            _ => {}
        }
    }

    /// Leaves what the middle pane shows, step by step until the log of the project.
    fn back(&mut self) {
        if !self.panes.is_visible(Pane::Details) {
            self.panes.show(Pane::Details);
        } else if self.open_proposal.is_some() || self.open_question.is_some() {
            self.uncover();
        } else if self.as_graph {
            self.as_graph = false;
        } else if self.view() == View::Review {
            match self.reviewing() {
                Some(reviewing) if !reviewing.comments.is_empty() => {
                    let assignment = reviewing.review.assignment;
                    self.confirming = Some(Confirm::LeaveReview(assignment));
                }
                _ => self.chosen = Some(View::Output),
            }
        } else {
            self.selection = None;
            self.chosen = None;
        }
    }

    /// Puts the proposal or the question of the planner aside. It still waits.
    fn uncover(&mut self) {
        let has_question = self.open_question.take().is_some();
        if self.open_proposal.take().is_some() || has_question {
            self.as_graph = false;
            self.keep_selection();
        }
    }

    fn toggle_graph(&mut self) {
        let is_shown = self.panes.is_visible(Pane::Details) && self.view() == View::Graph;
        if is_shown {
            self.as_graph = false;
        } else if self.has_graph() {
            self.show_view(View::Graph);
            self.panes.focus(Pane::Details);
        } else {
            self.notice = Some("There are no tasks yet".into());
        }
    }

    fn show_view(&mut self, view: View) {
        let was_graph = self.panes.is_visible(Pane::Details) && self.view() == View::Graph;
        self.panes.show(Pane::Details);
        self.as_graph = view == View::Graph;
        self.reveal.set(true);
        if self.as_graph && !was_graph {
            self.widen_graph();
        }
        let views = [
            View::Output,
            View::SoFar,
            View::Progress,
            View::Approach,
            View::Instructions,
            View::Review,
        ];
        if views.contains(&view) {
            self.chosen = Some(view);
        }
    }

    /// What the middle pane can show now.
    pub fn views(&self) -> Vec<View> {
        let mut views = Vec::new();
        if self.shown_proposal().is_some() {
            views.push(View::Changes);
        } else if self.shown_question().is_some() {
            views.push(View::Question);
        } else if let Some(selection) = self.selection {
            let work = self.work();
            if work.is_some() {
                views.push(View::Output);
            }
            if work.is_some_and(crate::so_far::is_unfinished) {
                views.push(View::SoFar);
            }
            if work.is_some_and(|work| !work.progress.steps.is_empty()) {
                views.push(View::Progress);
            }
            if work.is_some_and(|work| work.approach.is_some()) {
                views.push(View::Approach);
            }
            if matches!(selection, Selection::Task(_)) {
                views.push(View::Instructions);
            }
            if work.is_some_and(|work| work.state == AssignmentState::InReview) {
                views.push(View::Review);
            }
        } else {
            views.push(View::Log);
        }
        if self.has_graph() {
            views.push(View::Graph);
        }
        views
    }

    /// What the middle pane shows.
    pub fn view(&self) -> View {
        if self.as_graph && self.has_graph() {
            return View::Graph;
        }
        if self.shown_proposal().is_some() {
            return View::Changes;
        }
        if self.shown_question().is_some() {
            return View::Question;
        }
        let Some(selection) = self.selection else {
            return View::Log;
        };
        let written = self.form.as_ref().map(|form| &form.purpose);
        if let (Some(Purpose::Answer { asked, .. }), Some(work)) = (written, self.work())
            && asked.work() == Some(work.id)
        {
            if matches!(asked, Asked::Approach(..)) {
                return View::Approach;
            }
            // The output ends with the question.
            return View::Output;
        }
        if let Some(chosen) = self.chosen.filter(|view| self.views().contains(view)) {
            return chosen;
        }
        let work = self.work();
        // While the worker waits for its turn, the approach is the newest there is.
        let is_about_approach = work.is_some_and(|work| {
            work.waiting_approach().is_some()
                || work.state == AssignmentState::Queued && work.approach.is_some()
        });
        if is_about_approach {
            return View::Approach;
        }
        match (selection, work.map(|work| work.state)) {
            (_, Some(AssignmentState::InReview)) => View::Review,
            // Nobody works on it, so there is nothing newer than the instructions.
            (
                Selection::Task(_),
                None | Some(AssignmentState::Queued | AssignmentState::Cancelled),
            ) => View::Instructions,
            _ => View::Output,
        }
    }

    /// A proposal that does not fit has no graph, only a problem.
    pub fn has_graph(&self) -> bool {
        let fits = self.shown_proposal().is_none_or(|p| p.result.is_ok());
        fits && !self.shown_graph().tasks.is_empty()
    }

    /// The plan, or what the shown proposal would make of it.
    pub fn shown_graph(&self) -> &Graph {
        match self.shown_proposal().map(|proposal| &proposal.result) {
            Some(Ok(graph)) => graph,
            _ => &self.plan.graph,
        }
    }

    /// The proposal that covers the selection until the user decides or puts it aside.
    pub fn shown_proposal(&self) -> Option<&Proposal> {
        let id = self.open_proposal?;
        self.plan
            .proposals
            .iter()
            .find(|proposal| proposal.id == id)
    }

    /// The question of the planner that covers the selection in the same way.
    pub fn shown_question(&self) -> Option<&Question> {
        let id = self.open_question?;
        self.chat
            .questions
            .iter()
            .find(|question| question.id == id)
    }

    /// The review that the middle pane shows.
    pub fn reviewing(&self) -> Option<&Reviewing> {
        let work = self.work().filter(|_| self.view() == View::Review)?;
        self.reviews.get(&work.id)
    }

    /// Whether the user has written comments that were not sent yet.
    pub fn has_comments(&self) -> bool {
        let mut reviews = self.reviews.values().chain(self.returned.values());
        reviews.any(|reviewing| !reviewing.comments.is_empty())
    }

    /// Whether something would be lost with the TUI.
    pub fn has_unsent(&self) -> bool {
        self.has_comments()
            || self.has_choices()
            || !self.drafts.is_empty()
            || !self.steering.is_empty()
            || self.talks().any(Conversation::has_unsent)
    }

    /// The work on the selected task, or the work that is selected itself.
    pub fn work(&self) -> Option<&Assignment> {
        self.work_of(self.selection?)
    }

    pub fn work_of(&self, selection: Selection) -> Option<&Assignment> {
        let id = match selection {
            Selection::Task(task) => return self.work_on(task),
            Selection::Work(id) => id,
        };
        self.assignments.iter().find(|a| a.id == id)
    }

    /// What the rules of the core need.
    pub fn known(&self) -> Known<'_> {
        Known {
            project: self.project.as_ref(),
            plan: &self.plan,
            assignments: &self.assignments,
        }
    }

    pub fn work_on(&self, task: TaskId) -> Option<&Assignment> {
        self.known().work_on(task)
    }

    pub fn task_of(&self, id: AssignmentId) -> Option<TaskId> {
        self.known().task_of(id)
    }

    pub fn selection_of(&self, id: AssignmentId) -> Selection {
        self.task_of(id)
            .map_or(Selection::Work(id), Selection::Task)
    }

    /// The selected task, if it is in the plan or in the proposal that is shown.
    pub fn selected_task(&self) -> Option<&Task> {
        self.shown_graph().task(self.selected_id()?)
    }

    pub fn selected_id(&self) -> Option<TaskId> {
        match self.selection? {
            Selection::Task(task) => Some(task),
            Selection::Work(_) => None,
        }
    }

    /// Work that belongs to no task of the plan, such as bringing in new commits.
    pub fn other_work(&self) -> impl Iterator<Item = &Assignment> {
        self.known().other_work()
    }

    /// Selects something in the list of tasks, and shows it next to the list.
    fn select_in_list(&mut self, selection: Selection) {
        self.uncover();
        self.tasks_stay.set(None);
        self.select(selection);
        if self.panes.columns.get() != Columns::One {
            self.panes.show(Pane::Details);
        }
    }

    fn select(&mut self, selection: Selection) {
        if self.selection != Some(selection) {
            self.selection = Some(selection);
            self.chosen = None;
        }
        self.finished.leave();
        self.open_finished(selection);
        self.reveal.set(true);
        self.graph_view.show_selected();
    }

    /// Follows the selection when the plan has changed.
    fn keep_selection(&mut self) {
        let is_known = match self.selection {
            None => return,
            Some(Selection::Task(task)) => self.shown_graph().task(task).is_some(),
            Some(Selection::Work(id)) => {
                if let Some(task) = self.task_of(id) {
                    self.selection = Some(Selection::Task(task));
                }
                self.work().is_some()
            }
        };
        if !is_known {
            self.selection = None;
            self.chosen = None;
        }
    }

    fn set_plan(&mut self, plan: Plan) {
        let first = |plan: &Plan| plan.proposals.first().map(|proposal| proposal.id);
        let is_new = first(&plan) != first(&self.plan);
        let plan = self.dragging.with_moves(plan);
        let before = std::mem::replace(&mut self.plan, plan);
        forget_replaced(&mut self.assignments, &before, &self.plan);
        if self.open_proposal.is_some() {
            // After a decision, the next one is only offered. A new version of the same follows.
            if self.shown_proposal().is_none() {
                let next = first(&self.plan);
                self.open_proposal = next.filter(|_| self.after.is_none());
            }
        } else if is_new && self.after.is_none() && self.view() == View::Log {
            // Nothing else is shown that it could cover.
            self.open_proposal = first(&self.plan);
        }
        self.as_graph &= self.has_graph();
        self.keep_selection();
        self.ideas.fit(&self.plan);
    }

    /// Forgets a review when a decision was made, here or in another client.
    fn check_reviews(&mut self) {
        let assignments = &self.assignments;
        let is_waiting = |id: AssignmentId| {
            let mut assignments = assignments.iter();
            assignments.any(|a| a.id == id && a.state == AssignmentState::InReview)
        };
        if self.requested.is_some_and(|id| !is_waiting(id)) {
            self.requested = None;
        }
        let gone = self.reviews.extract_if(.., |id, _| !is_waiting(*id));
        let gone: Vec<_> = gone.collect();
        for (id, reviewing) in gone {
            self.leave_review(id, reviewing);
        }
        // Without another review, nobody would see the comments again.
        let is_over = |id: AssignmentId| {
            let mut assignments = self.assignments.iter();
            let work = assignments.find(|a| a.id == id);
            work.is_none_or(|a| a.state == AssignmentState::Approved || a.state.is_finished())
        };
        let over = self.returned.extract_if(.., |id, _| is_over(*id));
        if let Some((_, reviewing)) = over.last() {
            let comments: Vec<_> = reviewing.comments.values().cloned().collect();
            self.notice = Some(format!("{DECIDED}. Dropped: {}", comments.join(", ")));
        }
    }

    /// Keeps the comments on work that went back to its worker without a decision.
    fn leave_review(&mut self, id: AssignmentId, mut reviewing: Reviewing) {
        let mut assignments = self.assignments.iter();
        let work = assignments.find(|work| work.id == id);
        let Some(Fit::Misfit(misfit)) = work.map(|work| &*work.fit) else {
            return;
        };
        let is_shown = self.work().is_some_and(|work| work.id == id);
        let mut notice = format!("{MISFIT}: {misfit}");
        for draft in std::mem::take(&mut self.drafts) {
            match draft.purpose {
                Purpose::Comment {
                    assignment, row, ..
                } if assignment == id => {
                    reviewing.comments.insert(row, draft.text());
                }
                _ => self.drafts.push(draft),
            }
        }
        if !reviewing.comments.is_empty() {
            notice += ". Your comments are kept for its next version";
            self.returned.insert(id, reviewing);
        } else if !is_shown {
            return;
        }
        self.notice = Some(notice);
    }

    fn submit(&mut self) -> Vec<Action> {
        // The form stays open when it cannot be sent, so that no text is lost.
        if self.connection != Connection::Connected {
            return self.send(|path| Command::Pause { path });
        }
        let Some(form) = self.form.take() else {
            return Vec::new();
        };
        if let Some(problem) = self.problem(&form) {
            self.notice = Some(problem);
            self.form = Some(form);
            return Vec::new();
        }
        let text = form.text().trim().to_owned();
        let purpose = form.purpose;
        if purpose == Purpose::Message
            && let Some(idea) = ideas::planned(&text)
        {
            return self.discuss(idea.to_owned(), form.images);
        }
        match purpose {
            Purpose::Title if text.is_empty() => Vec::new(),
            Purpose::Title => {
                self.form = Some(Form::new(Purpose::Description { title: text }, ""));
                Vec::new()
            }
            Purpose::Description { title } => self.send(|path| Command::AddTask {
                path,
                title,
                description: text,
            }),
            Purpose::Message | Purpose::Idea(_) if text.is_empty() && form.images.is_empty() => {
                Vec::new()
            }
            Purpose::Idea(idea) => self.tell_idea(idea, text, form.images),
            Purpose::Message => self.tell(text, form.images),
            Purpose::Comment {
                assignment, row, ..
            } => {
                let Some(reviewing) = self.reviews.get_mut(&assignment) else {
                    self.notice = Some(DECIDED.into());
                    return Vec::new();
                };
                if text.is_empty() {
                    reviewing.comments.remove(&row);
                } else {
                    reviewing.comments.insert(row, text);
                }
                Vec::new()
            }
            Purpose::Changes { assignment, commit } => {
                let Some(reviewing) = self.reviews.get(&assignment) else {
                    self.notice = Some(DECIDED.into());
                    return Vec::new();
                };
                let comment = reviewing.message(&text);
                if comment.is_empty() {
                    self.notice = Some("Say what has to change".into());
                    return Vec::new();
                }
                // The comments stay until the daemon confirms the new state.
                let sent = self.send(|_| Command::RequestChanges {
                    assignment,
                    commit,
                    comment,
                });
                self.decided(Decided::ChangesRequested, Target::Decide(assignment), sent)
            }
            Purpose::Rejection { proposal } => {
                let sent = self.send(|_| Command::Reject {
                    proposal,
                    comment: text,
                });
                self.decided(Decided::Rejected, Target::Proposal(proposal), sent)
            }
            Purpose::RejectWork { assignment } => self.send_rejection(assignment, text),
            Purpose::Hold { task } => self.send(|path| Command::HoldTask {
                path,
                task,
                reason: text,
            }),
            Purpose::Pause { assignment } => self.send(|_| Command::PauseWork {
                assignment,
                reason: text,
            }),
            Purpose::Worker { assignment } => self.message_worker(assignment, text),
            Purpose::Answer {
                asked,
                topic,
                writing,
            } => self.answer_written(asked, topic, writing, &text),
            Purpose::Approach {
                assignment,
                version,
            } => self.comment_approach(assignment, version, text),
        }
    }

    /// Why this text cannot be sent now. It stays where it is.
    fn problem(&mut self, form: &Form) -> Option<String> {
        if let Some(reason) = form.over {
            return Some(reason.into());
        }
        let work = match &form.purpose {
            Purpose::Approach {
                assignment,
                version,
            } => return self.comment_problem(*assignment, *version),
            Purpose::Worker { assignment } if !form.is_empty() => {
                return self.message_problem(*assignment);
            }
            Purpose::Message | Purpose::Idea(_) => {
                return self.architect_refuses(form).map(architect::capitalized);
            }
            Purpose::Comment { assignment, .. } | Purpose::Changes { assignment, .. } => assignment,
            _ => return None,
        };
        if !self.reviews.contains_key(work) {
            return Some("The changes are still being read. Try again in a moment".into());
        }
        if !matches!(form.purpose, Purpose::Changes { .. }) {
            return None;
        }
        // It would be lost, because the work goes on without it.
        let row = self
            .unsent_about(*work)
            .find_map(|draft| match draft.purpose {
                Purpose::Comment { row, .. } => Some(row),
                _ => None,
            })?;
        let reviewing = self.reviews.get_mut(work)?;
        reviewing.go_to(row);
        let place = reviewing.place(row);
        Some(format!("First finish your comment on {place}: esc, then c"))
    }

    /// Commands from `choreographer.toml` that need the user's consent.
    pub fn untrusted(&self) -> &[String] {
        let project = self.project.as_ref();
        project.map_or(&[], |project| &project.untrusted)
    }

    pub fn is_running(&self) -> bool {
        let state = self.project.as_ref().map(|project| project.state);
        !matches!(state, Some(ProjectState::Paused | ProjectState::Stopped))
    }

    fn send(&mut self, command: impl FnOnce(PathBuf) -> Command) -> Vec<Action> {
        if self.connection != Connection::Connected {
            self.notice = Some("Not connected to the daemon".into());
            return Vec::new();
        }
        vec![Action::Send(command(self.path.clone()))]
    }

    fn event(&mut self, event: Event) {
        self.dragging.forget_reach();
        match event {
            Event::ProjectChanged { project } => self.set_project(project),
            Event::Logged { entry } => {
                // An entry can arrive twice: as an event and in the history.
                if self.log.last().is_none_or(|last| last.id < entry.id) {
                    self.log.push(entry);
                }
                let excess = self.log.len().saturating_sub(LOG_LENGTH);
                self.log.drain(..excess);
            }
            Event::AssignmentChanged { assignment } => {
                let mut known = self.assignments.iter_mut();
                let known = known.find(|known| known.id == assignment.id);
                if known.as_deref().map_or(0, ended_runs) != ended_runs(&assignment) {
                    self.spent.changed();
                }
                match known {
                    Some(known) => *known = assignment,
                    None => self.assignments.push(assignment),
                }
                self.check_reviews();
                self.forget_ended();
            }
            Event::SoFar {
                assignment,
                changes,
            } => self.so_far.arrived(assignment, changes),
            Event::PlannerActivity { line } => self.planner_activity = Some(line),
            Event::PlannerNow { now } => self.chat.now = Some(now),
            Event::PlannerText { from, text } => self.chat.writing.get_mut().update(from, &text),
            Event::LimitsChanged { limits } => self.limits = limits,
            Event::SettingsChanged { settings } => self.apply(settings),
            Event::Activity { assignment, entry } => {
                let known = self.latest_entries.get(&assignment);
                if known.is_none_or(|known| *known <= entry.id) {
                    self.latest_entries.insert(assignment, entry.id);
                    self.latest.insert(assignment, entry.line());
                    self.forget_ended();
                }
                if self.followed == Some(assignment) {
                    self.output.add(*entry, (self.clock)());
                }
            }
            Event::PlanChanged { plan } => self.set_plan(plan),
            Event::Chat { message } => {
                let is_said = message.speaker == Speaker::Planner && !message.for_architect;
                if is_said && !self.chat.knows(message.id) {
                    self.planner_activity = Some(message.text.clone());
                }
                let renamed = self.chat.arrived(message);
                self.rename_selected(&renamed);
                let excess = self.chat.messages.len().saturating_sub(LOG_LENGTH);
                self.chat.messages.drain(..excess);
            }
            Event::PlannerRead { message } => {
                self.chat.read = self.chat.read.max(message);
            }
            Event::PlannerSaw { image } => self.planner_saw(image),
            Event::QuestionsChanged { questions } => self.chat.questions = questions,
            Event::IdeaChanged { idea } => self.ideas.changed(idea),
            Event::IdeaMessage { idea, message } => self.idea_message(idea, message),
            Event::IdeaNow { idea, now } => self.ideas.does(idea, now),
            Event::IdeaText { idea, from, text } => self.ideas.writes(idea, from, &text),
            Event::IdeaQuestionsChanged { idea, questions } => {
                self.ideas.questions_changed(idea, questions);
            }
            Event::IdeaDecisionsChanged { idea, decisions } => {
                self.ideas.decisions_changed(idea, decisions);
            }
            Event::IdeaDraftChanged { idea, draft } => {
                self.ideas.draft_changed(idea, draft.edits);
                self.ideas.fit(&self.plan);
            }
            Event::SettledChanged { unread } => self.settled_changed(unread),
            Event::ShuttingDown => self.connection = Connection::DaemonStopped,
        }
    }

    fn set_project(&mut self, project: Project) {
        if !project.planning {
            self.planner_activity = None;
            self.chat.stops();
            if self.project.as_ref().is_some_and(|before| before.planning) {
                self.spent.changed();
            }
        }
        self.set_themes(project.theme.clone(), self.themes.global().cloned());
        self.project = Some(project);
    }

    /// Drops the latest lines of work that is not running any more.
    fn forget_ended(&mut self) {
        let assignments = &self.assignments;
        self.latest.retain(|id, _| {
            let mut assignments = assignments.iter();
            assignments.any(|a| a.id == *id && is_running(a))
        });
    }

    fn response(&mut self, id: u64, result: Reply) -> Vec<Action> {
        let stopping = self
            .stop_request
            .take_if(|request| *request == id)
            .is_some();
        let problem = match &result {
            Reply::Error { message } => Some(message.as_str()),
            _ => None,
        };
        if self.open_failed(id, problem) {
            return Vec::new();
        }
        if self.move_answered(id, problem) || self.message_answered(id, problem) {
            return Vec::new();
        }
        if self.ideas.failed(id, problem) {
            // The view says it.
            return Vec::new();
        }
        let begins_idea = self.ideas.begins(id);
        let seen_in = self.seen.answered(id);
        let was_message = self.answered(id, problem);
        if self.spent.answered(id, problem) && problem.is_some() {
            // The view says it.
            return Vec::new();
        }
        if self.context_failed(id, problem) {
            return Vec::new();
        }
        let list = self.permission_list.as_mut();
        if list.is_some_and(|list| list.decisions.failed(id, problem)) {
            // The list says it.
            return Vec::new();
        }
        match result {
            Reply::Error { message } if was_message => {
                // The conversation can be hidden.
                self.notice = Some(format!("Your message was not sent: {message}"));
            }
            Reply::Error { message } => {
                self.notice = Some(message);
                self.refused();
            }
            Reply::Opened(opened) => {
                self.opening.failed = None;
                // Anything can have happened in the meantime.
                self.after = None;
                self.glides.stop();
                self.bars.stop();
                self.planner_activity = opened.planner_activity;
                let now = opened.planner_now;
                self.chat.starts(now, &opened.planner_text);
                self.set_project(opened.project);
                self.limits = opened.limits;
                self.apply(opened.settings);
                self.assignments = opened.assignments;
                self.find_lost_messages();
                // Other work may be ready now, so only comments are worth keeping.
                self.reviews.retain(|_, r| !r.comments.is_empty());
                for reviewing in self.reviews.values_mut() {
                    reviewing.has_asked = false;
                }
                self.requested = None;
                self.check_reviews();
                self.log = opened.history;
                self.chat.read_again(opened.chat);
                self.seen.ask_again();
                self.chat.read = opened.planner_read.unwrap_or(0);
                if let Some(find) = &mut self.find {
                    find.ask_again();
                }
                self.chat.questions = opened.questions;
                self.ideas.arrived(opened.ideas);
                self.settled_changed(opened.unread_settled);
                self.set_plan(opened.plan);
                self.followed = None;
                self.so_far.forget_request();
                self.spent.changed();
                self.latest.clear();
                self.latest_entries.clear();
                // What is selected is requested anyway.
                let selected = self.work().map(|work| work.id);
                let running = self.assignments.iter().filter(|a| is_running(a));
                let running = running.map(|a| a.id).filter(|id| Some(*id) != selected);
                let requests = running.map(|assignment| Command::Activity { assignment });
                return requests.map(Action::Send).collect();
            }
            Reply::Done if stopping => return vec![Action::Quit],
            Reply::Activity {
                assignment,
                entries,
                since,
            } => {
                // Something newer can have happened in the meantime. Without any output of the
                // current run, these entries are about the one before.
                let mut known = self.assignments.iter();
                let is_merge =
                    known.any(|a| a.id == assignment && a.state == AssignmentState::Approved);
                let last = entries.last().filter(|entry| match entry.what {
                    What::Ended { .. } => false,
                    What::Command { .. } => true,
                    _ => !is_merge,
                });
                if let Some(entry) = last
                    && !self.latest.contains_key(&assignment)
                {
                    self.latest.insert(assignment, entry.line());
                    self.latest_entries.insert(assignment, entry.id);
                    self.forget_ended();
                }
                // The selection may have moved on.
                if self.followed == Some(assignment) {
                    self.output.set(entries, since);
                }
            }
            Reply::Review(review) => {
                let id = review.assignment;
                let mut waiting = self.assignments.iter();
                let waiting = waiting.find(|a| a.id == id && a.state == AssignmentState::InReview);
                let has_comments = self
                    .reviews
                    .get(&id)
                    .is_some_and(|r| !r.comments.is_empty());
                if let Some(assignment) = waiting.filter(|_| !has_comments) {
                    let summary = assignment.summary.clone().unwrap_or_default();
                    let mut reviewing = Reviewing::new(
                        *review,
                        &summary,
                        &assignment.suggestions,
                        &assignment.messages,
                    );
                    if let Some(earlier) = self.returned.remove(&id) {
                        reviewing.take_comments(&earlier);
                        let text = "Your comments moved to this new version. Read them again.";
                        self.notice = Some(text.into());
                    }
                    self.reviews.insert(id, reviewing);
                }
            }
            Reply::Context { session } => self.context_arrived(id, session),
            Reply::Usage(spending) => self.spent.arrived(*spending, &self.zone),
            Reply::Versions(versions) => return self.files_read(*versions),
            Reply::Promoted { has_moved, text } => self.promoted(has_moved, text),
            Reply::Hits { text, hits } => self.texts_found(text, hits),
            Reply::Found(whole) => self.text_read(whole),
            Reply::Messages(around) => self.messages_read(around),
            Reply::Seen { images } => self.seen.arrived(seen_in, images),
            Reply::Settled(page) => self.decisions_arrived(id, *page),
            Reply::Idea(whole) => self.idea_read(*whole, begins_idea),
            // Only the web page asks for files and for what is new since the last review.
            Reply::Done
            | Reply::Projects { .. }
            | Reply::Plan(_)
            | Reply::Standing(_)
            | Reply::Since(_)
            | Reply::Files(_)
            | Reply::File(_)
            | Reply::Text { .. } => {}
        }
        Vec::new()
    }
}

/// Milliseconds since the Unix epoch.
fn now() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}

/// Why nobody can review this work now.
fn not_waiting(work: &Assignment) -> &'static str {
    match *work.fit {
        Fit::Misfit(_) => MISFIT,
        _ => DECIDED,
    }
}

/// Says which texts are lost, and why.
fn dropped(forms: &[Form]) -> Option<String> {
    let texts = forms.iter().filter(|form| !form.is_empty()).map(|form| {
        let text = form.text();
        format!("\"{}\"", text.trim().lines().next().unwrap_or_default())
    });
    let texts: Vec<_> = texts.collect();
    let reason = forms.iter().find_map(|form| form.over)?;
    (!texts.is_empty()).then(|| format!("{reason}. Dropped: {}", texts.join(", ")))
}

/// How far a page key scrolls.
fn page(key: KeyCode) -> isize {
    if key == KeyCode::PageDown {
        PAGE
    } else {
        -PAGE
    }
}

/// Whenever this changes, there are new numbers of tokens.
fn ended_runs(assignment: &Assignment) -> usize {
    let runs = assignment.runs.iter();
    runs.filter(|run| run.cost != Cost::Running).count()
}

/// Drawing limits the result to what exists.
fn scroll(position: &Cell<usize>, step: isize) {
    position.set(position.get().saturating_add_signed(step));
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::output::tests::{did, entry as entry_of};
    use crate::view::tests::sized;
    use choreographer_core::assignment::Misfit;
    use choreographer_core::assignment::Question;
    use choreographer_core::graph::{Author, Graph};
    use choreographer_core::permission::Permissions;
    use choreographer_core::project::ProjectId;
    use choreographer_core::protocol::{ClientSettings, Opened, Speaker, TaskState};
    use choreographer_core::question::{Answer, Part, QuestionId};
    use choreographer_core::seen::SeenIn;
    use choreographer_core::usage::{ProjectUsage, Usage};

    /// Tests that need animations turn them on.
    pub const STILL: ClientSettings = ClientSettings {
        notifications: true,
        animations: false,
        models: Vec::new(),
        approach_first: ApproachSetting::Marked,
        theme: None,
        focus_mode: false,
        has_architect: false,
    };

    pub fn project(state: ProjectState) -> Project {
        Project {
            id: ProjectId(1),
            path: "/work/demo".into(),
            state,
            clients: 1,
            runs: 0,
            max_workers: 3,
            all_busy: false,
            planning: false,
            architect_since: None,
            planner_model: None,
            planner_session: None,
            usage: ProjectUsage::default(),
            problem: None,
            held_by_limits: Vec::new(),
            mistakes: Vec::new(),
            untrusted: Vec::new(),
            ready_for_main: None,
            lacks_instructions: false,
            permissions: Permissions::default(),
            theme: None,
            has_architect: None,
        }
    }

    pub fn entry(id: i64, message: &str) -> LogEntry {
        LogEntry {
            id,
            project: ProjectId(1),
            at: 0,
            message: message.into(),
        }
    }

    /// The time in all tests.
    pub const NOW: i64 = 1_800_000_000_000;

    pub fn opened(state: ProjectState, untrusted: &[&str]) -> App {
        let mut app = App::new("/work/demo".into());
        // Tests click faster than anybody.
        app.caution = Duration::ZERO;
        // Tests can be slow when the computer is busy.
        app.selecting.get_mut().again = Duration::from_secs(3600);
        app.clock = || NOW;
        app.zone = TimeZone::UTC;
        app.update(Message::Connected);
        let mut project = project(state);
        project.untrusted = untrusted.iter().map(|c| (*c).to_owned()).collect();
        let reply = Reply::Opened(Box::new(nothing_yet(project)));
        respond(&mut app, 1, reply);
        app
    }

    /// What the daemon says about a new project.
    pub fn nothing_yet(project: Project) -> Opened {
        Opened {
            project,
            assignments: Vec::new(),
            history: vec![entry(1, "Added /work/demo")],
            plan: Plan::default(),
            chat: Vec::new(),
            planner_read: None,
            questions: Vec::new(),
            ideas: Vec::new(),
            unread_settled: 0,
            planner_activity: None,
            planner_now: None,
            planner_text: String::new(),
            limits: Limits::default(),
            settings: STILL,
        }
    }

    pub fn respond(app: &mut App, id: u64, result: Reply) -> Vec<Action> {
        app.update(Message::Server(ServerMessage::Response { id, result }))
    }

    pub fn event(app: &mut App, event: Event) {
        app.update(Message::Server(ServerMessage::Event(Box::new(event))));
    }

    pub fn press(app: &mut App, key: char) -> Vec<Action> {
        app.update(Message::Key(KeyCode::Char(key).into()))
    }

    fn sent(command: fn(PathBuf) -> Command) -> Action {
        Action::Send(command("/work/demo".into()))
    }

    #[test]
    fn p_switches_between_pause_and_resume() {
        let mut app = opened(ProjectState::Active, &[]);
        assert_eq!(press(&mut app, 'p'), [sent(|path| Command::Pause { path })]);
        let project = project(ProjectState::Paused);
        event(&mut app, Event::ProjectChanged { project });
        assert_eq!(
            press(&mut app, 'p'),
            [sent(|path| Command::Resume { path })]
        );
    }

    #[test]
    fn leaving_does_not_stop_the_project() {
        let mut app = opened(ProjectState::Active, &[]);
        assert_eq!(press(&mut app, 'q'), [Action::Quit]);
    }

    #[test]
    fn stopping_needs_confirmation_and_closes_when_it_is_done() {
        let mut app = opened(ProjectState::Active, &[]);
        assert_eq!(press(&mut app, 'S'), []);
        assert_eq!(press(&mut app, 'n'), []);
        press(&mut app, 'S');
        assert_eq!(press(&mut app, 'y'), [sent(|path| Command::Stop { path })]);
        app.stop_request = Some(7);
        assert_eq!(respond(&mut app, 6, Reply::Done), []);
        assert_eq!(respond(&mut app, 7, Reply::Done), [Action::Quit]);
    }

    #[test]
    fn a_failed_stop_keeps_the_tui_open_and_says_why() {
        let mut app = opened(ProjectState::Active, &[]);
        app.stop_request = Some(7);
        let message = "disk full".to_owned();
        assert_eq!(respond(&mut app, 7, Reply::Error { message }), []);
        assert_eq!(app.notice.as_deref(), Some("disk full"));
    }

    #[test]
    fn a_crashed_daemon_is_started_again_but_a_stopped_one_is_not() {
        let mut app = opened(ProjectState::Active, &[]);
        let reconnect = app.update(Message::Disconnected);
        assert_eq!(reconnect, [Action::Reconnect { start: true }]);

        let mut app = opened(ProjectState::Active, &[]);
        event(&mut app, Event::ShuttingDown);
        let reconnect = app.update(Message::Disconnected);
        assert_eq!(reconnect, [Action::Reconnect { start: false }]);
        assert_eq!(press(&mut app, 'r'), [Action::Reconnect { start: true }]);
    }

    #[test]
    fn keys_do_nothing_without_a_connection() {
        let mut app = opened(ProjectState::Active, &[]);
        app.update(Message::Disconnected);
        assert_eq!(press(&mut app, 'p'), []);
        assert!(app.notice.is_some());
    }

    #[test]
    fn log_entries_are_shown_once() {
        let mut app = opened(ProjectState::Active, &[]);
        for id in [1, 2, 2] {
            let entry = entry(id, "x");
            event(&mut app, Event::Logged { entry });
        }
        let ids: Vec<_> = app.log.iter().map(|entry| entry.id).collect();
        assert_eq!(ids, [1, 2]);
    }

    pub fn assignment(id: i64, state: AssignmentState) -> Assignment {
        Assignment {
            group: Vec::new(),
            id: AssignmentId(id),
            title: format!("Task {id}"),
            state,
            state_since: None,
            outcome: None,
            summary: None,
            decision: None,
            suggestions: Vec::new(),
            problem: None,
            question: (state == AssignmentState::NeedsInput).then(|| question(id, "Why?", &[])),
            usage: Usage::default(),
            runs: Vec::new(),
            progress: Box::default(),
            fit: Box::default(),
            approach_first: false,
            approach: None,
            pause: None,
            answered: Vec::new(),
            work_advice: Vec::new(),
            work_decisions: Vec::new(),
            messages: Vec::new(),
        }
    }

    /// An app with these assignments, of which the last one is selected.
    pub fn working(assignments: Vec<Assignment>) -> App {
        let mut app = opened(ProjectState::Active, &[]);
        for assignment in assignments {
            event(&mut app, Event::AssignmentChanged { assignment });
        }
        if let Some(last) = app.assignments.last() {
            let id = last.id;
            choose(&mut app, id);
        }
        app
    }

    /// Selects work like a click in the list of tasks.
    pub fn choose(app: &mut App, id: AssignmentId) -> Vec<Action> {
        app.select_in_list(app.selection_of(id));
        app.settle()
    }

    /// An app with a plan in which the tasks 1, 2, ... belong to the assignments 11, 12, ...
    pub fn planned_work(states: &[AssignmentState]) -> App {
        let mut app = opened(ProjectState::Active, &[]);
        let titles: Vec<_> = states.iter().map(|state| format!("{state:?}")).collect();
        let titles: Vec<_> = titles.iter().map(String::as_str).collect();
        let graph = graph(&titles);
        for (task, state) in graph.tasks.iter().zip(states) {
            let mut assignment = assignment(task.id.0 + 10, *state);
            assignment.title.clone_from(&task.title);
            event(&mut app, Event::AssignmentChanged { assignment });
        }
        let task_state = |task: &Task| TaskState {
            task: task.id,
            progress: Progress::Assigned,
            readiness: Readiness::Ready,
            held_back_by: None,
            assignment: Some(AssignmentId(task.id.0 + 10)),
        };
        let plan = Plan {
            revision: 4,
            states: graph.tasks.iter().map(task_state).collect(),
            graph,
            proposals: Vec::new(),
            handed_over: Vec::new(),
        };
        event(&mut app, Event::PlanChanged { plan });
        app
    }

    /// Adds this proposal to the plan.
    pub fn propose(app: &mut App, proposal: i64) {
        let mut next = app.plan.clone();
        next.proposals = plan(proposal).proposals;
        event(app, Event::PlanChanged { plan: next });
    }

    fn enter(app: &mut App, text: &str) -> Vec<Action> {
        app.update(Message::Paste(text.into()));
        app.update(Message::Key(KeyCode::Enter.into()))
    }

    #[test]
    fn a_new_task_asks_for_a_title_and_a_description() {
        let mut app = opened(ProjectState::Active, &[]);
        press(&mut app, 'n');
        // Keys that are commands elsewhere are text here.
        press(&mut app, 'q');
        assert_eq!(enter(&mut app, "uit"), []);
        let expected = Command::AddTask {
            path: "/work/demo".into(),
            title: "quit".into(),
            description: "line 1\nline 2".into(),
        };
        assert_eq!(enter(&mut app, "line 1\nline 2"), [Action::Send(expected)]);
        assert_eq!(app.form, None);
    }

    #[test]
    fn text_is_not_lost_without_a_connection() {
        let mut app = opened(ProjectState::Active, &[]);
        press(&mut app, 'n');
        app.update(Message::Disconnected);
        assert_eq!(enter(&mut app, "Title"), []);
        assert_eq!(app.form.unwrap().text(), "Title");
    }

    fn key(app: &mut App, code: KeyCode) -> Vec<Action> {
        app.update(Message::Key(code.into()))
    }

    fn paste(app: &mut App, text: &str) {
        app.update(Message::Paste(text.into()));
    }

    #[test]
    fn a_message_waits_until_there_is_a_connection() {
        let mut app = opened(ProjectState::Active, &[]);
        press(&mut app, 'm');
        app.update(Message::Disconnected);
        assert_eq!(enter(&mut app, "Hi"), []);
        assert!(app.notice.is_some());
        app.update(Message::Connected);
        let tell = Command::Tell {
            path: "/work/demo".into(),
            text: "Hi".into(),
            images: Vec::new(),
        };
        assert_eq!(key(&mut app, KeyCode::Enter), [Action::Send(tell)]);
        assert!(!app.has_unsent());
    }

    #[test]
    fn leaving_asks_first_if_text_would_be_lost() {
        let mut app = opened(ProjectState::Active, &[]);
        press(&mut app, 'm');
        press(&mut app, 'q');
        assert_eq!(key(&mut app, KeyCode::Esc), []);
        assert_eq!(press(&mut app, 'q'), []);
        assert_eq!(app.confirming, Some(Confirm::Quit));
        press(&mut app, 'n');
        assert_eq!(app.draft(&Purpose::Message).unwrap().text(), "q");
        press(&mut app, 'q');
        assert_eq!(press(&mut app, 'y'), [Action::Quit]);
        // An empty box is no draft.
        press(&mut app, 'm');
        let control = |key| KeyEvent::new(KeyCode::Char(key), KeyModifiers::CONTROL);
        app.update(Message::Key(control('u')));
        key(&mut app, KeyCode::Esc);
        assert_eq!(press(&mut app, 'q'), [Action::Quit]);
        press(&mut app, 'm');
        assert_eq!(app.update(Message::Key(control('c'))), [Action::Quit]);
    }

    #[test]
    fn a_new_task_is_one_draft_with_its_title() {
        let mut app = opened(ProjectState::Active, &[]);
        press(&mut app, 'n');
        enter(&mut app, "Title");
        paste(&mut app, "Text");
        key(&mut app, KeyCode::Esc);
        press(&mut app, 'n');
        let title = "Title".to_owned();
        let form = app.form.as_mut().unwrap();
        assert_eq!(form.purpose, Purpose::Description { title });
        assert_eq!(form.text(), "Text");
        form.key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
        key(&mut app, KeyCode::Esc);
        press(&mut app, 'n');
        let form = app.form.as_ref().unwrap();
        assert_eq!(
            (&form.purpose, form.text()),
            (&Purpose::Title, "Title".into())
        );
        key(&mut app, KeyCode::Esc);
        assert_eq!(app.drafts.len(), 1);
    }

    fn asking(id: i64, question: &str) -> Assignment {
        let mut asking = assignment(id, AssignmentState::NeedsInput);
        // Another text is another question.
        let number = id * 100 + question.len() as i64;
        asking.question = Some(self::question(number, question, &[]));
        asking
    }

    /// A question with plain options that waits for the user.
    pub fn question(id: i64, text: &str, options: &[&str]) -> Question {
        Question::new(QuestionId(id), vec![Part::new(text, options)])
    }

    #[test]
    fn an_answer_is_only_sent_to_its_question() {
        let mut app = working(vec![asking(1, "One?"), asking(2, "Two?")]);
        press(&mut app, 'a');
        paste(&mut app, "about two");
        key(&mut app, KeyCode::Esc);
        choose(&mut app, AssignmentId(1));
        press(&mut app, 'a');
        assert_eq!(
            app.form.as_ref().unwrap().text(),
            "",
            "it is another question"
        );
        key(&mut app, KeyCode::Esc);
        // A recommendation does not change what is asked.
        let mut same = asking(2, "Two?");
        same.question.as_mut().unwrap().recommendation = Some("left".into());
        event(&mut app, Event::AssignmentChanged { assignment: same });
        assert_eq!(app.drafts.len(), 1);

        // The same work asks something else.
        let assignment = asking(2, "Three?");
        event(&mut app, Event::AssignmentChanged { assignment });
        assert!(app.drafts.is_empty());
        let notice = app.notice.clone().unwrap();
        assert!(notice.contains("\"about two\""), "{notice}");
        // The notice can be read while the user writes something else.
        press(&mut app, 'm');
        choose(&mut app, AssignmentId(2));
        press(&mut app, 'x');
        key(&mut app, KeyCode::Esc);
        press(&mut app, 'a');
        assert_eq!(app.form.as_ref().unwrap().text(), "");
    }

    #[test]
    fn a_box_whose_question_is_gone_still_takes_the_keys_but_sends_nothing() {
        let mut app = working(vec![asking(1, "One?")]);
        press(&mut app, 'a');
        paste(&mut app, "right");
        let answered = assignment(1, AssignmentState::Running);
        event(
            &mut app,
            Event::AssignmentChanged {
                assignment: answered,
            },
        );
        assert!(app.notice.is_some());
        press(&mut app, 'S');
        press(&mut app, 'y');
        assert_eq!(app.confirming, None);
        assert_eq!(key(&mut app, KeyCode::Enter), []);
        assert_eq!(app.form.as_ref().unwrap().text(), "rightSy");
        // Not even if the work asks again.
        let assignment = asking(1, "One?");
        event(&mut app, Event::AssignmentChanged { assignment });
        assert_eq!(key(&mut app, KeyCode::Enter), []);
        key(&mut app, KeyCode::Esc);
        assert!(app.notice.clone().unwrap().contains("rightSy"));
        assert!(app.form.is_none() && app.drafts.is_empty());
    }

    #[test]
    fn text_about_a_review_is_only_for_the_version_that_was_shown() {
        for start in ['c', 'r'] {
            let mut app = reviewing();
            press(&mut app, ']');
            press(&mut app, start);
            paste(&mut app, "Split this");
            key(&mut app, KeyCode::Esc);
            // The connection was lost, and the same version is read again.
            let same = crate::review::tests::review();
            respond(&mut app, 9, Reply::Review(Box::new(same)));
            assert_eq!(app.drafts.len(), 1);
            let mut newer = crate::review::tests::review();
            if start == 'c' {
                // The same commit, but there is nothing at this row any more.
                newer.diff.clear();
            } else {
                newer.commit = "def".into();
            }
            respond(&mut app, 9, Reply::Review(Box::new(newer)));
            sized(&app, 120, 40);
            assert!(app.drafts.is_empty() && app.notice.is_some());
        }
    }

    #[test]
    fn unfinished_text_about_a_review_prevents_an_approval() {
        let mut app = reviewing();
        press(&mut app, ']');
        press(&mut app, 'c');
        paste(&mut app, "Split this");
        // It only leaves the box.
        key(&mut app, KeyCode::Esc);
        assert_eq!((&app.confirming, app.view()), (&None, View::Review));
        press(&mut app, 'a');
        assert_eq!(app.confirming, None);
        // The worker would never get the comment.
        press(&mut app, 'r');
        assert_eq!(enter(&mut app, "Almost"), []);
        assert_eq!(app.form.as_ref().unwrap().text(), "Almost");
        key(&mut app, KeyCode::Esc);
        press(&mut app, 'c');
        key(&mut app, KeyCode::Enter);
        press(&mut app, 'r');
        let sent = key(&mut app, KeyCode::Enter);
        let [Action::Send(Command::RequestChanges { comment, .. })] = &sent[..] else {
            panic!("{sent:?}");
        };
        assert_eq!(comment, "Almost\n\nsrc/a.rs:\nSplit this");
    }

    #[test]
    fn an_earlier_comment_can_be_changed_and_removed() {
        let mut app = reviewing();
        press(&mut app, ']');
        press(&mut app, 'c');
        enter(&mut app, "Split this");
        press(&mut app, 'c');
        assert_eq!(app.form.as_ref().unwrap().text(), "Split this");
        key(&mut app, KeyCode::Esc);
        assert!(app.drafts.is_empty(), "nothing was changed");
        press(&mut app, 'c');
        paste(&mut app, "!");
        key(&mut app, KeyCode::Esc);
        let comments = |app: &App| {
            let comments = app.reviewing().unwrap().comments.values();
            comments.cloned().collect::<Vec<_>>()
        };
        assert_eq!(comments(&app), ["Split this"]);
        press(&mut app, 'c');
        let empty = KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL);
        app.update(Message::Key(empty));
        key(&mut app, KeyCode::Enter);
        assert!(!app.has_unsent());
    }

    #[test]
    fn a_reason_is_only_sent_to_its_proposal() {
        let mut app = proposing();
        press(&mut app, 'x');
        paste(&mut app, "Too much");
        key(&mut app, KeyCode::Esc);
        assert!(app.shown_proposal().is_some(), "esc only leaves the box");
        event(&mut app, Event::PlanChanged { plan: plan(8) });
        assert!(app.notice.clone().unwrap().contains("Too much"));
        press(&mut app, 'x');
        assert_eq!(app.form.unwrap().text(), "");
    }

    #[test]
    fn text_goes_nowhere_without_a_box() {
        let mut app = opened(ProjectState::Active, &[]);
        press(&mut app, 'm');
        paste(&mut app, "Hi");
        key(&mut app, KeyCode::Esc);
        paste(&mut app, "lost");
        press(&mut app, 'g');
        assert_eq!(app.drafts[0].text(), "Hi");
    }

    #[test]
    fn a_number_answers_with_that_option() {
        let mut asking = assignment(7, AssignmentState::NeedsInput);
        asking.question = Some(question(3, "Which one?", &["left", "right"]));
        let mut app = working(vec![asking]);
        press(&mut app, 'a');
        assert_eq!(press(&mut app, '2'), []);
        let command = Command::Answer {
            assignment: AssignmentId(7),
            question: QuestionId(3),
            answers: vec![Answer::option(2)],
        };
        assert_eq!(key(&mut app, KeyCode::Enter), [Action::Send(command)]);
    }

    #[test]
    fn only_the_selected_worker_is_followed() {
        let running = |id| assignment(id, AssignmentState::Running);
        let mut app = working(vec![running(1), running(2)]);
        event(&mut app, activity(1, "one"));
        event(&mut app, activity(2, "two"));
        assert_eq!(app.output.lines(), ["two"]);

        let request = Command::Activity {
            assignment: AssignmentId(1),
        };
        assert_eq!(press(&mut app, 'k'), [Action::Send(request)]);
        respond(&mut app, 9, all_activity(2, &["two"]));
        assert!(app.output.lines().is_empty());
    }

    /// A new entry with this short text.
    pub fn activity(id: i64, line: &str) -> Event {
        use std::sync::atomic::{AtomicU32, Ordering};
        // After those that the tests set without an event.
        static NEXT: AtomicU32 = AtomicU32::new(1000);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        Event::Activity {
            assignment: AssignmentId(id),
            entry: Box::new(entry_of(number, did(line))),
        }
    }

    fn all_activity(id: i64, lines: &[&str]) -> Reply {
        let entries = (0..).zip(lines);
        Reply::Activity {
            assignment: AssignmentId(id),
            entries: entries.map(|(n, line)| entry_of(n, did(line))).collect(),
            since: None,
        }
    }

    #[test]
    fn a_late_result_is_not_what_happens_now() {
        let mut app = working(vec![assignment(1, AssignmentState::Running)]);
        for (number, line) in [(0, "> Bash: one"), (1, "> Bash: two"), (0, "> Bash: one")] {
            let entry = Box::new(entry_of(number, did(line)));
            let assignment = AssignmentId(1);
            event(&mut app, Event::Activity { assignment, entry });
        }
        assert_eq!(app.latest[&AssignmentId(1)], "> Bash: two");
        assert_eq!(app.output.lines(), ["> Bash: one", "> Bash: two"]);
    }

    #[test]
    fn the_latest_line_of_every_running_work_is_known() {
        let running = |id| assignment(id, AssignmentState::Running);
        let mut app = working(vec![running(1), running(2), running(3)]);
        for (id, line) in [(1, "one"), (2, "two"), (1, "> Bash: ls"), (9, "unknown")] {
            event(&mut app, activity(id, line));
        }
        let latest = |app: &App| {
            let latest = app.latest.iter();
            let latest = latest.map(|(id, line)| (id.0, line.clone()));
            latest.collect::<Vec<_>>()
        };
        assert_eq!(latest(&app), [(1, "> Bash: ls".into()), (2, "two".into())]);

        // When it goes on after an answer, the old line is not what happens now.
        for state in [AssignmentState::NeedsInput, AssignmentState::Running] {
            let assignment = assignment(1, state);
            event(&mut app, Event::AssignmentChanged { assignment });
        }
        assert_eq!(latest(&app), [(2, "two".into())]);
    }

    #[test]
    fn running_work_is_asked_for_its_activity_after_a_reconnect() {
        use choreographer_core::usage::{RunKind, RunUsage};
        let mut merging = assignment(4, AssignmentState::Approved);
        merging.runs = vec![RunUsage {
            kind: RunKind::Merge,
            cost: Cost::Running,
            model: None,
            started_at: None,
            ended_at: None,
        }];
        let mut app = working(vec![
            merging,
            assignment(3, AssignmentState::Done),
            assignment(1, AssignmentState::Running),
            assignment(2, AssignmentState::Running),
        ]);
        event(&mut app, activity(1, "old"));
        app.update(Message::Disconnected);
        app.update(Message::Connected);
        let mut planning = project(ProjectState::Active);
        planning.planning = true;
        let opened = Opened {
            project: planning,
            assignments: app.assignments.clone(),
            history: Vec::new(),
            plan: Plan::default(),
            chat: Vec::new(),
            planner_read: None,
            questions: Vec::new(),
            ideas: Vec::new(),
            unread_settled: 0,
            planner_activity: Some("> read_plan".into()),
            planner_now: None,
            planner_text: String::new(),
            limits: Limits::default(),
            settings: STILL,
        };
        let requests = respond(&mut app, 1, Reply::Opened(Box::new(opened)));
        // The last one is selected. Each is asked for once.
        let requests: Vec<_> = requests
            .iter()
            .map(|request| match request {
                Action::Send(Command::Activity { assignment }) => assignment.0,
                // The images of the planner.
                Action::Send(Command::ListSeen { .. }) => 0,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(requests, [4, 1, 2, 0]);
        assert_eq!(app.planner_activity.as_deref(), Some("> read_plan"));
        assert!(app.latest.is_empty());

        event(&mut app, activity(2, "newer"));
        for (id, last) in [(1, "one"), (2, "two"), (4, "the work before the merge")] {
            respond(&mut app, 9, all_activity(id, &["first", last]));
        }
        assert_eq!(app.latest[&AssignmentId(1)], "one");
        assert_eq!(app.latest[&AssignmentId(2)], "newer");
        assert_eq!(app.latest.len(), 2);
    }

    #[test]
    fn the_activity_of_the_planner_is_no_message() {
        let mut app = opened(ProjectState::Active, &[]);
        let mut now = project(ProjectState::Active);
        now.planning = true;
        event(&mut app, Event::ProjectChanged { project: now });
        let line = "> read_plan".to_owned();
        event(&mut app, Event::PlannerActivity { line: line.clone() });
        assert_eq!(app.planner_activity, Some(line));
        assert!(app.chat.messages.is_empty());
        let project = project(ProjectState::Active);
        event(&mut app, Event::ProjectChanged { project });
        assert_eq!(app.planner_activity, None, "its turn is over");
    }

    #[test]
    fn every_proposal_can_be_opened_and_stays_until_it_is_decided() {
        let mut app = planned_work(&[AssignmentState::Failed]);
        let mut next = app.plan.clone();
        next.proposals = [7, 8].map(|id| plan(id).proposals.remove(0)).to_vec();
        event(&mut app, Event::PlanChanged { plan: next.clone() });
        let kinds: Vec<_> = app.decisions().iter().map(|d| d.kind).collect();
        assert_eq!(kinds, [Kind::Proposal, Kind::Proposal, Kind::Failure]);
        assert!(app.decisions()[0].is_open, "nothing else was shown");

        press(&mut app, 'o');
        assert_eq!(app.shown_proposal().unwrap().id, ProposalId(8));
        press(&mut app, 'a');
        let accept = Command::Accept {
            proposal: ProposalId(8),
            revision: 4,
        };
        assert_eq!(press(&mut app, 'y'), [Action::Send(accept)]);
        next.proposals.truncate(1);
        event(&mut app, Event::PlanChanged { plan: next.clone() });
        assert!(app.shown_proposal().is_none(), "it does not jump to it");
        press(&mut app, 'o');
        assert_eq!(app.shown_proposal().unwrap().id, ProposalId(7));
        next.proposals.clear();
        event(&mut app, Event::PlanChanged { plan: next });
        press(&mut app, 'o');
        assert_eq!(app.selection, Some(Selection::Task(TaskId(1))));
        assert!(app.decisions()[0].is_open);
    }

    #[test]
    fn cancelling_needs_a_confirmation_and_finished_work_cannot_be_cancelled() {
        let mut app = working(vec![assignment(1, AssignmentState::Running)]);
        assert_eq!(press(&mut app, 'c'), []);
        let cancel = Command::Cancel {
            assignment: AssignmentId(1),
        };
        assert_eq!(press(&mut app, 'y'), [Action::Send(cancel)]);
        press(&mut app, 'c');
        assert_eq!(press(&mut app, 'n'), []);
        assert_eq!(app.form, None, "the key only answered the question");

        let mut app = working(vec![assignment(1, AssignmentState::Done)]);
        press(&mut app, 'c');
        assert_eq!(app.confirming, None);
    }

    #[test]
    fn failed_work_can_be_retried() {
        let mut app = working(vec![assignment(1, AssignmentState::Failed)]);
        let retry = Command::Retry {
            assignment: AssignmentId(1),
        };
        assert_eq!(press(&mut app, 'r'), [Action::Send(retry)]);
    }

    pub fn graph(titles: &[&str]) -> Graph {
        let task = |(index, title): (usize, &&str)| Task {
            id: TaskId(index as i64 + 1),
            milestone: None,
            title: (*title).into(),
            description: format!("About {title}"),
            specification: None,
            paths: Default::default(),
            agent_review: false,
            model: None,
            approach_first: None,
            depends_on: Default::default(),
            images: Vec::new(),
            idea: None,
            on_hold: None,
        };
        Graph {
            milestones: Vec::new(),
            tasks: titles.iter().enumerate().map(task).collect(),
            groups: Vec::new(),
        }
    }

    /// A graph with the tasks 1, 2 and so on, and what each of them depends on.
    pub fn connected(needs: &[&[i64]]) -> Graph {
        let titles: Vec<_> = (1..=needs.len()).map(|id| format!("Task {id}")).collect();
        let mut graph = graph(&titles.iter().map(String::as_str).collect::<Vec<_>>());
        for (task, needs) in graph.tasks.iter_mut().zip(needs) {
            task.description.clear();
            task.depends_on = needs.iter().copied().map(TaskId).collect();
        }
        graph
    }

    /// A plan with one task, and a proposal to add a second one.
    pub fn plan(proposal: i64) -> Plan {
        let graph_now = graph(&["Base"]);
        let state = |task: &Task| TaskState {
            task: task.id,
            progress: Progress::Open,
            readiness: Readiness::NeedsSpecification,
            held_back_by: None,
            assignment: None,
        };
        Plan {
            revision: 4,
            states: graph_now.tasks.iter().map(state).collect(),
            graph: graph_now,
            proposals: vec![Proposal {
                id: ProposalId(proposal),
                author: Author::Planner,
                reason: "It is needed".into(),
                causes: Vec::new(),
                created_at: None,
                edits: Vec::new(),
                revision: 4,
                result: Ok(graph(&["Base", "Extra"])),
            }],
            handed_over: Vec::new(),
        }
    }

    pub fn proposing() -> App {
        let mut app = opened(ProjectState::Active, &[]);
        event(&mut app, Event::PlanChanged { plan: plan(7) });
        app
    }

    pub fn says(app: &mut App, id: i64, speaker: Speaker, text: &str) {
        let text = text.into();
        let message = choreographer_core::protocol::ChatMessage {
            id,
            speaker,
            text,
            at: NOW,
            asks: Vec::new(),
            closes: None,
            settled_by: None,
            agent: None,
            revision: None,
            images: Vec::new(),
            is_unfinished: false,
            for_architect: false,
        };
        event(app, Event::Chat { message });
    }

    #[test]
    fn accepting_confirms_exactly_what_was_shown() {
        let mut app = proposing();
        press(&mut app, 'o');
        press(&mut app, 'a');
        // Another proposal arrives before the user confirms.
        event(&mut app, Event::PlanChanged { plan: plan(8) });
        let accept = Command::Accept {
            proposal: ProposalId(7),
            revision: 4,
        };
        assert_eq!(press(&mut app, 'y'), [Action::Send(accept)]);
    }

    #[test]
    fn a_proposal_can_be_rejected_with_a_comment_or_put_aside() {
        let mut app = proposing();
        press(&mut app, 'o');
        press(&mut app, 'x');
        let reject = Command::Reject {
            proposal: ProposalId(7),
            comment: "No".into(),
        };
        assert_eq!(enter(&mut app, "No"), [Action::Send(reject)]);

        app.update(Message::Key(KeyCode::Esc.into()));
        assert!(app.shown_proposal().is_none());
        event(&mut app, Event::PlanChanged { plan: plan(7) });
        assert!(app.shown_proposal().is_none(), "it stays aside");
        event(&mut app, Event::PlanChanged { plan: plan(8) });
        assert!(app.shown_proposal().is_some(), "a new one is shown");
    }

    #[test]
    fn m_writes_to_the_planner_from_anywhere() {
        let mut app = opened(ProjectState::Active, &[]);
        press(&mut app, 'm');
        assert_eq!(app.panes.focused(), Pane::Planner);
        let tell = Command::Tell {
            path: "/work/demo".into(),
            text: "Hi".into(),
            images: Vec::new(),
        };
        assert_eq!(enter(&mut app, "Hi"), [Action::Send(tell)]);
    }

    #[test]
    fn keys_never_decide_about_something_that_is_hidden() {
        use AssignmentState::{Failed, InReview, NeedsInput, Running};
        let keys = ['a', 'x', 'r', 'c', '\n'];
        let hide: [fn(&mut App); 4] = [
            |app| {
                app.panes.columns.set(Columns::Two);
                press(app, '3');
                press(app, '1');
            },
            |app| {
                app.panes.columns.set(Columns::One);
                press(app, '1');
            },
            |app| {
                press(app, 'g');
                press(app, '1');
            },
            |app| app.help = Help::Complete,
        ];
        for (index, hide) in hide.into_iter().enumerate() {
            for key in keys {
                for state in [Failed, InReview, NeedsInput, Running] {
                    let mut app = reviewed(planned_work(&[state]), 11);
                    hide(&mut app);
                    let code = match key {
                        '\n' => KeyCode::Enter,
                        key => KeyCode::Char(key),
                    };
                    let actions = app.update(Message::Key(code.into()));
                    assert_eq!(actions, [], "{key:?} with {state:?} in case {index}");
                    assert_eq!((&app.form, &app.confirming), (&None, &None));
                }
                if index != 2 {
                    let mut app = proposing();
                    hide(&mut app);
                    press(&mut app, key);
                    assert_eq!((&app.form, &app.confirming), (&None, &None));
                }
            }
        }
    }

    /// Selects this work, and answers the request for its review.
    pub fn reviewed(mut app: App, id: i64) -> App {
        choose(&mut app, AssignmentId(id));
        let mut review = crate::review::tests::review();
        review.assignment = AssignmentId(id);
        respond(&mut app, 9, Reply::Review(Box::new(review)));
        app
    }

    pub fn reviewing() -> App {
        let mut app = reviewed(working(vec![assignment(1, AssignmentState::InReview)]), 1);
        press(&mut app, '2');
        app
    }

    #[test]
    fn finished_work_is_opened_and_approved() {
        let mut app = working(vec![assignment(1, AssignmentState::InReview)]);
        app.update(Message::Key(KeyCode::Esc.into()));
        app.update(Message::Key(KeyCode::Esc.into()));
        assert_eq!(app.view(), View::Log);
        let id = AssignmentId(1);
        let requests = [
            Action::Send(Command::Activity { assignment: id }),
            Action::Send(Command::ListSeen {
                path: "/work/demo".into(),
                of: SeenIn::Work { assignment: id },
            }),
            Action::Send(Command::ReadReview { assignment: id }),
        ];
        assert_eq!(press(&mut app, 'j'), requests);
        let message = "disk full".into();
        assert_eq!(respond(&mut app, 9, Reply::Error { message }), []);
        // The request can be repeated.
        assert_eq!(
            app.update(Message::Key(KeyCode::Enter.into())),
            requests[1..]
        );

        let mut app = reviewing();
        press(&mut app, 'a');
        let commit = "abc".to_owned();
        let approve = Command::Approve {
            assignment: id,
            commit,
        };
        assert_eq!(press(&mut app, 'y'), [Action::Send(approve)]);
        let assignment = assignment(1, AssignmentState::Approved);
        event(&mut app, Event::AssignmentChanged { assignment });
        assert!(app.reviews.is_empty());
        assert_eq!(app.view(), View::Output);
    }

    #[test]
    fn comments_are_sent_together_and_never_lost_by_accident() {
        let mut app = reviewing();
        press(&mut app, 'c');
        assert!(app.form.is_none(), "the summary has no place for a comment");
        press(&mut app, ']');
        press(&mut app, 'c');
        enter(&mut app, "Split this");
        press(&mut app, 'a');
        assert_eq!(app.confirming, None);
        assert_eq!(press(&mut app, 'q'), []);
        assert_eq!(app.confirming, Some(Confirm::Quit));
        press(&mut app, 'n');
        app.update(Message::Key(KeyCode::Esc.into()));
        let leave = Confirm::LeaveReview(AssignmentId(1));
        assert_eq!(app.confirming, Some(leave));
        press(&mut app, 'n');

        press(&mut app, 'r');
        let request = Command::RequestChanges {
            assignment: AssignmentId(1),
            commit: "abc".into(),
            comment: "Almost\n\nsrc/a.rs:\nSplit this".into(),
        };
        assert_eq!(enter(&mut app, "Almost"), [Action::Send(request)]);
        assert!(app.reviewing().is_some(), "the daemon may refuse it");

        app.update(Message::Key(KeyCode::Esc.into()));
        press(&mut app, 'y');
        assert!(!app.has_comments());
        assert_eq!(app.view(), View::Output);
    }

    #[test]
    fn comments_stay_while_the_user_looks_at_something_else() {
        let states = [AssignmentState::InReview, AssignmentState::Running];
        let mut app = reviewed(planned_work(&states), 11);
        press(&mut app, ']');
        press(&mut app, 'c');
        enter(&mut app, "Split this");
        press(&mut app, 'j');
        assert_eq!(app.selection, Some(Selection::Task(TaskId(2))));
        propose(&mut app, 7);
        press(&mut app, 'o');
        press(&mut app, 'g');
        press(&mut app, 'o');
        press(&mut app, '1');
        let first = Selection::Task(TaskId(1));
        app.activate(Target::Select(first));
        // An answer that comes late does not replace them either.
        let mut app = reviewed(app, 11);
        assert_eq!(app.reviewing().unwrap().comments.len(), 1);

        app.update(Message::Disconnected);
        app.update(Message::Connected);
        assert!(app.has_comments());
    }

    #[test]
    fn comments_on_work_that_does_not_fit_any_more_move_to_its_next_version() {
        let returned = || {
            let mut app = reviewing();
            press(&mut app, ']');
            press(&mut app, 'c');
            enter(&mut app, "Split this");
            press(&mut app, ']');
            press(&mut app, 'c');
            paste(&mut app, "Too large");
            key(&mut app, KeyCode::Esc);
            let mut assignment = assignment(1, AssignmentState::Queued);
            *assignment.fit = Fit::Misfit(Misfit::Conflicts(vec!["src/a.rs".into()]));
            event(&mut app, Event::AssignmentChanged { assignment });
            let notice = app.notice.take().unwrap();
            assert!(notice.contains("conflicts in src/a.rs") && notice.contains("kept"));
            assert!(app.has_comments() && app.drafts.is_empty() && app.reviews.is_empty());
            app
        };
        let mut app = returned();
        let work = assignment(1, AssignmentState::InReview);
        event(&mut app, Event::AssignmentChanged { assignment: work });
        let mut newer = crate::review::tests::review();
        newer.commit = "def".into();
        respond(&mut app, 9, Reply::Review(Box::new(newer)));
        press(&mut app, 'r');
        let sent = key(&mut app, KeyCode::Enter);
        let [
            Action::Send(Command::RequestChanges {
                commit, comment, ..
            }),
        ] = &sent[..]
        else {
            panic!("{sent:?}");
        };
        assert_eq!(commit, "def");
        assert!(comment.contains("Split this") && comment.contains("Too large"));

        // An agent can approve the next version.
        let mut app = returned();
        let work = assignment(1, AssignmentState::Approved);
        event(&mut app, Event::AssignmentChanged { assignment: work });
        let notice = app.notice.clone().unwrap();
        assert!(
            notice.contains("Dropped: Split this, Too large"),
            "{notice}"
        );
        assert!(!app.has_comments());
    }

    #[test]
    fn the_user_hears_why_a_review_that_is_open_goes_away() {
        let mut app = reviewing();
        let mut work = assignment(1, AssignmentState::Queued);
        *work.fit = Fit::Misfit(Misfit::Conflicts(vec!["src/a.rs".into()]));
        event(&mut app, Event::AssignmentChanged { assignment: work });
        assert!(
            app.notice
                .clone()
                .unwrap()
                .contains("conflicts in src/a.rs")
        );
        assert!(sized(&app, 120, 40).contains("Its worker adapts it"));
    }

    #[test]
    fn a_form_about_work_that_was_decided_elsewhere_changes_nothing() {
        for key in ['c', 'r'] {
            let mut app = reviewing();
            press(&mut app, ']');
            press(&mut app, key);
            let assignment = assignment(1, AssignmentState::Approved);
            event(&mut app, Event::AssignmentChanged { assignment });
            assert_eq!(enter(&mut app, "Wrong"), []);
            assert_eq!(app.notice.as_deref(), Some(DECIDED));
        }
    }

    #[test]
    fn an_approval_is_for_the_commit_that_was_shown() {
        let mut app = reviewing();
        press(&mut app, 'a');
        let mut newer = crate::review::tests::review();
        newer.commit = "def".into();
        respond(&mut app, 10, Reply::Review(Box::new(newer)));
        let approve = Command::Approve {
            assignment: AssignmentId(1),
            commit: "abc".into(),
        };
        assert_eq!(press(&mut app, 'y'), [Action::Send(approve)]);
    }

    #[test]
    fn a_task_and_its_work_are_one_selection() {
        use AssignmentState::{Done, Failed, InReview, NeedsInput, Queued, Running};
        let states = [Queued, Running, NeedsInput, InReview, Failed, Done];
        let mut app = planned_work(&states);
        let views = [
            View::Instructions,
            View::Output,
            View::Output,
            View::Review,
            View::Output,
            View::Output,
        ];
        for (index, view) in (1..).zip(views) {
            let assignment = AssignmentId(index + 10);
            let follow = Action::Send(Command::Activity { assignment });
            assert_eq!(press(&mut app, 'j')[0], follow);
            assert_eq!(app.selection, Some(Selection::Task(TaskId(index))));
            assert_eq!(app.view(), view);
        }
        assert_eq!(app.other_work().count(), 0);

        // A view that the user chose stays until something else is selected.
        press(&mut app, 'v');
        assert_eq!(app.view(), View::Instructions);
        press(&mut app, 'k');
        press(&mut app, 'j');
        assert_eq!(app.view(), View::Output);
    }

    #[test]
    fn other_work_is_selected_after_the_tasks_and_can_be_decided() {
        let mut app = planned_work(&[AssignmentState::Running]);
        let mut other = assignment(5, AssignmentState::NeedsInput);
        event(
            &mut app,
            Event::AssignmentChanged {
                assignment: other.clone(),
            },
        );
        press(&mut app, 'j');
        press(&mut app, 'j');
        assert_eq!(app.selection, Some(Selection::Work(AssignmentId(5))));
        press(&mut app, 'a');
        let answer = Command::Answer {
            assignment: AssignmentId(5),
            question: QuestionId(5),
            answers: vec![Answer::own("yes")],
        };
        assert_eq!(enter(&mut app, "yes"), [Action::Send(answer)]);
        press(&mut app, 'c');
        let cancel = Command::Cancel {
            assignment: AssignmentId(5),
        };
        assert_eq!(press(&mut app, 'y'), [Action::Send(cancel)]);
        other.state = AssignmentState::InReview;
        event(&mut app, Event::AssignmentChanged { assignment: other });
        let mut app = reviewed(app, 5);
        press(&mut app, 'a');
        assert!(matches!(
            app.confirming,
            Some(Confirm::Approve(AssignmentId(5), _))
        ));
    }

    #[test]
    fn the_selection_follows_the_plan() {
        // New work is known before the plan says which task it belongs to.
        let mut app = working(vec![assignment(11, AssignmentState::Running)]);
        assert_eq!(app.selection, Some(Selection::Work(AssignmentId(11))));
        let plan = planned_work(&[AssignmentState::Running]).plan;
        event(&mut app, Event::PlanChanged { plan: plan.clone() });
        assert_eq!(app.selection, Some(Selection::Task(TaskId(1))));

        // The task gets new work after the old one was cancelled.
        let mut again = plan;
        again.states[0].assignment = Some(AssignmentId(12));
        let assignment = assignment(12, AssignmentState::Running);
        event(&mut app, Event::AssignmentChanged { assignment });
        event(&mut app, Event::PlanChanged { plan: again });
        assert_eq!(app.work().map(|work| work.id), Some(AssignmentId(12)));
        assert_eq!(app.other_work().count(), 0);

        event(
            &mut app,
            Event::PlanChanged {
                plan: Plan::default(),
            },
        );
        assert_eq!(app.selection, None);
    }

    #[test]
    fn a_proposal_does_not_cover_what_the_user_reads() {
        let mut app = planned_work(&[AssignmentState::NeedsInput]);
        press(&mut app, 'j');
        press(&mut app, 'v');
        assert_eq!(app.view(), View::SoFar);
        press(&mut app, 'v');
        propose(&mut app, 7);
        assert_eq!(app.view(), View::Instructions);
        assert_eq!(app.decisions()[0].target, Target::Proposal(ProposalId(7)));
        press(&mut app, 'a');
        assert_eq!(app.confirming, None, "the key was for the question");
        app.update(Message::Key(KeyCode::Esc.into()));

        press(&mut app, 'o');
        assert_eq!(app.view(), View::Changes);
        app.update(Message::Key(KeyCode::Esc.into()));
        assert_eq!(app.view(), View::Instructions);
        // Selecting a task puts it aside, too.
        press(&mut app, 'o');
        press(&mut app, '1');
        press(&mut app, 'j');
        assert_eq!(app.view(), View::Instructions);
        assert_eq!(app.decisions()[0].target, Target::Proposal(ProposalId(7)));
    }
}
