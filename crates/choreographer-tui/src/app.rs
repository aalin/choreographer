//! What the TUI knows and how it reacts. Nothing here touches the terminal or the network.

use crate::form::{Form, Outcome, Purpose};
use crate::graph::{Direction, Layout};
use crate::mouse::{Hits, Pane, Target};
use crate::review::Reviewing;
use choreographer_core::assignment::{Assignment, AssignmentId, AssignmentState, Respondent};
use choreographer_core::graph::{Graph, Proposal, ProposalId, Task, TaskId};
use choreographer_core::project::{Project, ProjectState};
use choreographer_core::protocol::{
    ChatMessage, Command, Event, LogEntry, Plan, Reply, ServerMessage,
};
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Position;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;

/// Older lines are dropped, so that a long session does not use more and more memory.
const LOG_LENGTH: usize = 1000;
/// How many lines a page key moves.
const PAGE: usize = 10;
/// How many lines one step of the mouse wheel moves.
const WHEEL: usize = 3;

#[derive(Debug)]
pub enum Message {
    Key(KeyEvent),
    Mouse(MouseEvent),
    Paste(String),
    Server(ServerMessage),
    Connected,
    Disconnected,
    ConnectFailed(String),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Send(Command),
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirm {
    Stop,
    Cancel(AssignmentId),
    /// Accept what the user saw, even if something newer has arrived since.
    Accept(ProposalId, i64),
    /// Approve the work that is shown.
    Approve,
    /// Leave the review and lose the comments.
    LeaveReview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Work,
    Plan,
    Planner,
}

impl Screen {
    pub const ALL: [Self; 3] = [Self::Work, Self::Plan, Self::Planner];

    fn next(self, step: usize) -> Self {
        let index = Self::ALL.iter().position(|screen| *screen == self);
        Self::ALL[(index.unwrap_or(0) + step) % Self::ALL.len()]
    }
}

pub struct App {
    path: PathBuf,
    pub connection: Connection,
    pub project: Option<Project>,
    pub log: Vec<LogEntry>,
    pub assignments: Vec<Assignment>,
    /// The assignment whose details are shown. Without one, the project's log is shown.
    pub selected: Option<AssignmentId>,
    /// What the worker of the selected assignment did.
    pub activity: Vec<String>,
    pub form: Option<Form>,
    pub screen: Screen,
    pub plan: Plan,
    /// The task whose details are shown on the plan screen.
    pub task: Option<TaskId>,
    /// The user wants to see the plan although a proposal waits.
    proposal_hidden: bool,
    pub chat: Vec<ChatMessage>,
    /// How many lines the user scrolled away from the start of a text, or from the newest line
    /// of a list that grows. Drawing limits it to what exists.
    pub scroll: Cell<usize>,
    /// The first visible line of the list of work, and of the list of tasks.
    pub work_top: Cell<usize>,
    pub tasks_top: Cell<usize>,
    /// The plan is drawn as a graph instead of a list.
    pub as_graph: bool,
    /// The column and row of the graph in the upper left corner. Drawing limits it.
    pub pan: Cell<(usize, usize)>,
    /// The selected task has to be moved into view with the next drawing.
    pub reveal: Cell<bool>,
    /// The help covers the screen.
    pub help: bool,
    /// What the last drawing showed where.
    pub hits: RefCell<Hits>,
    /// Where the mouse was when it last moved with a pressed button.
    dragged: Position,
    /// The finished work that the user reads.
    pub reviewing: Option<Reviewing>,
    /// Something went wrong with the last action.
    pub notice: Option<String>,
    pub confirming: Option<Confirm>,
    /// The request that stops the project before the TUI closes.
    pub stop_request: Option<u64>,
}

impl App {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            connection: Connection::Reconnecting,
            project: None,
            log: Vec::new(),
            assignments: Vec::new(),
            selected: None,
            activity: Vec::new(),
            form: None,
            screen: Screen::Work,
            plan: Plan::default(),
            task: None,
            proposal_hidden: false,
            chat: Vec::new(),
            scroll: Cell::new(0),
            work_top: Cell::new(0),
            tasks_top: Cell::new(0),
            as_graph: false,
            pan: Cell::new((0, 0)),
            reveal: Cell::new(false),
            help: false,
            hits: RefCell::default(),
            dragged: Position::ORIGIN,
            reviewing: None,
            notice: None,
            confirming: None,
            stop_request: None,
        }
    }

    pub fn update(&mut self, message: Message) -> Vec<Action> {
        match message {
            Message::Key(key) => self.key(key),
            Message::Mouse(mouse) => self.mouse(mouse),
            Message::Paste(text) => {
                if let Some(form) = &mut self.form {
                    form.insert(&text);
                }
                Vec::new()
            }
            Message::Server(ServerMessage::Event(event)) => {
                self.event(event);
                Vec::new()
            }
            Message::Server(ServerMessage::Response { id, result }) => self.response(id, result),
            Message::Connected => {
                self.connection = Connection::Connected;
                self.notice = None;
                vec![Action::Send(Command::Open {
                    path: self.path.clone(),
                })]
            }
            Message::Disconnected => {
                self.stop_request = None;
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
        }
    }

    fn key(&mut self, key: KeyEvent) -> Vec<Action> {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return vec![Action::Quit];
        }
        self.notice = None;
        if let Some(confirm) = self.confirming.take() {
            return match (key.code, confirm) {
                (KeyCode::Char('y'), Confirm::Stop) => self.send(|path| Command::Stop { path }),
                (KeyCode::Char('y'), Confirm::Cancel(assignment)) => {
                    self.send(|_| Command::Cancel { assignment })
                }
                (KeyCode::Char('y'), Confirm::Accept(proposal, revision)) => {
                    self.send(|_| Command::Accept { proposal, revision })
                }
                (KeyCode::Char('y'), Confirm::Approve) => {
                    let Some(reviewing) = &self.reviewing else {
                        return Vec::new();
                    };
                    let assignment = reviewing.review.assignment;
                    let commit = reviewing.review.commit.clone();
                    self.send(|_| Command::Approve { assignment, commit })
                }
                (KeyCode::Char('y'), Confirm::LeaveReview) => {
                    self.reviewing = None;
                    Vec::new()
                }
                _ => Vec::new(),
            };
        }
        if let Some(form) = &mut self.form {
            return match form.key(key) {
                Outcome::Editing => Vec::new(),
                Outcome::Closed => {
                    self.form = None;
                    Vec::new()
                }
                Outcome::Submitted => self.submit(),
            };
        }
        if self.help {
            match key.code {
                KeyCode::Down | KeyCode::Char('j') => self.scroll_by(Pane::Text, 1),
                KeyCode::Up | KeyCode::Char('k') => self.scroll_by(Pane::Text, -1),
                KeyCode::PageDown => self.scroll_by(Pane::Text, PAGE as isize),
                KeyCode::PageUp => self.scroll_by(Pane::Text, -(PAGE as isize)),
                _ => self.show_help(false),
            }
            return Vec::new();
        }
        if key.code == KeyCode::Char('?') {
            self.show_help(true);
            return Vec::new();
        }
        if self.screen == Screen::Plan
            && let Some(proposal) = self.shown_proposal()
        {
            let (id, revision, fits) = (proposal.id, proposal.revision, proposal.result.is_ok());
            match key.code {
                KeyCode::Char('a') if fits => {
                    self.confirming = Some(Confirm::Accept(id, revision));
                    return Vec::new();
                }
                KeyCode::Char('x') => {
                    self.form = Some(Form::new(Purpose::Rejection { proposal: id }));
                    return Vec::new();
                }
                KeyCode::Esc => {
                    self.proposal_hidden = true;
                    self.scroll.set(0);
                    self.reveal.set(true);
                    return Vec::new();
                }
                // The differences are a text without a selection.
                KeyCode::Down | KeyCode::Char('j') if !self.as_graph => {
                    self.scroll_by(Pane::Text, 1);
                    return Vec::new();
                }
                KeyCode::Up | KeyCode::Char('k') if !self.as_graph => {
                    self.scroll_by(Pane::Text, -1);
                    return Vec::new();
                }
                _ => {}
            }
        }
        if self.screen == Screen::Work
            && self.reviewing.is_some()
            && !matches!(
                key.code,
                KeyCode::Tab | KeyCode::BackTab | KeyCode::Char('1'..='3' | 'o')
            )
        {
            self.review_key(key.code);
            return Vec::new();
        }
        // Keys for an assignment only work where it can be seen.
        let selected = self.selected().filter(|_| self.screen == Screen::Work);
        let state = selected.map(|assignment| assignment.state);
        match key.code {
            KeyCode::Char('q') => vec![Action::Quit],
            KeyCode::Char('S') => {
                self.confirming = Some(Confirm::Stop);
                Vec::new()
            }
            KeyCode::Tab => self.show(self.screen.next(1)),
            KeyCode::BackTab => self.show(self.screen.next(Screen::ALL.len() - 1)),
            KeyCode::Char('1') => self.show(Screen::Work),
            KeyCode::Char('2') => self.show(Screen::Plan),
            KeyCode::Char('3') => self.show(Screen::Planner),
            KeyCode::Char('o') => match self.decisions().first() {
                Some((_, target)) => self.activate(*target),
                None => Vec::new(),
            },
            KeyCode::Char('g') if self.screen == Screen::Plan => {
                self.as_graph = !self.as_graph;
                self.scroll.set(0);
                self.reveal.set(true);
                Vec::new()
            }
            KeyCode::Enter if self.screen == Screen::Plan => {
                let work = self.task.and_then(|task| self.work_on(task));
                work.map_or(Vec::new(), |id| self.go_to_work(id))
            }
            KeyCode::Enter if self.screen == Screen::Planner => self.write_message(),
            KeyCode::Char('m') => self.write_message(),
            KeyCode::PageUp | KeyCode::PageDown => {
                let pane = match self.screen {
                    Screen::Plan => Pane::Text,
                    Screen::Work | Screen::Planner => Pane::Newest,
                };
                let is_down = key.code == KeyCode::PageDown;
                let step = PAGE as isize;
                self.scroll_by(pane, if is_down { step } else { -step });
                Vec::new()
            }
            KeyCode::Down | KeyCode::Char('j') if self.shows_graph() => {
                self.select_neighbor(Direction::Down)
            }
            KeyCode::Up | KeyCode::Char('k') if self.shows_graph() => {
                self.select_neighbor(Direction::Up)
            }
            KeyCode::Left | KeyCode::Char('h') if self.shows_graph() => {
                self.select_neighbor(Direction::Left)
            }
            KeyCode::Right | KeyCode::Char('l') if self.shows_graph() => {
                self.select_neighbor(Direction::Right)
            }
            KeyCode::Char('n') => {
                self.form = Some(Form::new(Purpose::Title));
                Vec::new()
            }
            KeyCode::Down | KeyCode::Char('j') => self.select(1),
            KeyCode::Up | KeyCode::Char('k') => self.select(-1),
            KeyCode::Esc => {
                self.scroll.set(0);
                if self.screen == Screen::Plan {
                    self.task = None;
                } else {
                    self.selected = None;
                }
                Vec::new()
            }
            KeyCode::Char('a') if state == Some(AssignmentState::NeedsInput) => {
                let assignment = self.selected.expect("a state means there is a selection");
                self.form = Some(Form::new(Purpose::Answer { assignment }));
                Vec::new()
            }
            KeyCode::Enter if state.is_some() => {
                let assignment = self.selected.expect("a state means there is a selection");
                self.open(assignment)
            }
            KeyCode::Char('c') if state.is_some_and(|state| !state.is_finished()) => {
                self.confirming = self.selected.map(Confirm::Cancel);
                Vec::new()
            }
            KeyCode::Char('r') if state == Some(AssignmentState::Failed) => {
                let assignment = self.selected.expect("a state means there is a selection");
                self.send(|_| Command::Retry { assignment })
            }
            KeyCode::Char('p') if self.is_running() => self.send(|path| Command::Pause { path }),
            KeyCode::Char('p') => self.send(|path| Command::Resume { path }),
            KeyCode::Char('t') if !self.untrusted().is_empty() => {
                let commands = self.untrusted().to_vec();
                self.send(|path| Command::Trust { path, commands })
            }
            KeyCode::Char('r') if self.connection == Connection::DaemonStopped => {
                self.connection = Connection::Reconnecting;
                vec![Action::Reconnect { start: true }]
            }
            _ => Vec::new(),
        }
    }

    fn write_message(&mut self) -> Vec<Action> {
        self.show(Screen::Planner);
        self.form = Some(Form::new(Purpose::Message));
        Vec::new()
    }

    fn show_help(&mut self, help: bool) {
        self.help = help;
        self.scroll.set(0);
    }

    /// Scrolls a text. A positive step shows what is further down.
    fn scroll_by(&mut self, pane: Pane, step: isize) {
        // Texts are read from the start, and lists that grow from the end.
        let step = if pane == Pane::Newest { -step } else { step };
        self.scroll
            .set(self.scroll.get().saturating_add_signed(step));
    }

    fn mouse(&mut self, mouse: MouseEvent) -> Vec<Action> {
        let position = Position::new(mouse.column, mouse.row);
        let pane = self.hits.borrow().pane(position);
        let step = WHEEL as isize;
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.dragged = position;
                let target = self.hits.borrow().target(position);
                return self.click(target);
            }
            MouseEventKind::Drag(MouseButton::Left) => {
                let from = std::mem::replace(&mut self.dragged, position);
                if pane == Some(Pane::Graph) {
                    let moved = |from: u16, to: u16| from as isize - to as isize;
                    self.pan_by(moved(from.x, position.x), moved(from.y, position.y));
                }
            }
            // Terminals without a horizontal wheel can use shift.
            MouseEventKind::ScrollDown if mouse.modifiers.contains(KeyModifiers::SHIFT) => {
                return self.wheel(pane, step, 0);
            }
            MouseEventKind::ScrollUp if mouse.modifiers.contains(KeyModifiers::SHIFT) => {
                return self.wheel(pane, -step, 0);
            }
            MouseEventKind::ScrollDown => return self.wheel(pane, 0, step),
            MouseEventKind::ScrollUp => return self.wheel(pane, 0, -step),
            MouseEventKind::ScrollRight => return self.wheel(pane, step, 0),
            MouseEventKind::ScrollLeft => return self.wheel(pane, -step, 0),
            _ => {}
        }
        Vec::new()
    }

    fn click(&mut self, target: Option<Target>) -> Vec<Action> {
        if self.confirming.is_some() {
            // Like a key, a click on anything else means no.
            if let Some(Target::Key(key)) = target {
                return self.key(key);
            }
            self.confirming = None;
            return Vec::new();
        }
        if self.form.is_some() {
            // Other keys would be typed into the form, and leaving it would lose the text.
            return match target {
                Some(Target::Key(key)) if matches!(key.code, KeyCode::Enter | KeyCode::Esc) => {
                    self.key(key)
                }
                _ => Vec::new(),
            };
        }
        self.notice = None;
        target.map_or(Vec::new(), |target| self.activate(target))
    }

    fn activate(&mut self, target: Target) -> Vec<Action> {
        match target {
            Target::Key(key) => self.key(key),
            Target::Screen(screen) => {
                self.help = false;
                self.show(screen)
            }
            Target::Work(id) if self.selected == Some(id) => self.open(id),
            Target::Work(id) => self.select_assignment(id),
            Target::Decide(id) => {
                let mut actions = self.go_to_work(id);
                if self.reviewing.is_none() {
                    actions.extend(self.open(id));
                }
                actions
            }
            Target::Task(id) if self.task == Some(id) => self
                .work_on(id)
                .map_or(Vec::new(), |id| self.go_to_work(id)),
            Target::Task(id) => {
                self.task = Some(id);
                self.scroll.set(0);
                self.reveal.set(true);
                Vec::new()
            }
            Target::Row(row) => {
                match &mut self.reviewing {
                    Some(reviewing) if reviewing.cursor != row => reviewing.cursor = row,
                    _ => self.review_key(KeyCode::Char('c')),
                }
                Vec::new()
            }
        }
    }

    fn wheel(&mut self, pane: Option<Pane>, x: isize, y: isize) -> Vec<Action> {
        if self.confirming.is_some() {
            return Vec::new();
        }
        match pane {
            Some(pane @ (Pane::Text | Pane::Newest)) => self.scroll_by(pane, y),
            Some(Pane::List) if y != 0 && self.form.is_none() => return self.select(y.signum()),
            Some(Pane::Graph) => self.pan_by(x * 2, y),
            Some(Pane::Review) => {
                if let Some(reviewing) = &mut self.reviewing {
                    reviewing.scroll_by(y);
                }
            }
            Some(Pane::List) | None => {}
        }
        Vec::new()
    }

    fn pan_by(&mut self, x: isize, y: isize) {
        let (column, row) = self.pan.get();
        self.pan.set((
            column.saturating_add_signed(x),
            row.saturating_add_signed(y),
        ));
    }

    /// What waits for the user, most important first, and how to get there.
    pub fn decisions(&self) -> Vec<(String, Target)> {
        let mut decisions = Vec::new();
        let is_shown = self.screen == Screen::Plan && self.shown_proposal().is_some();
        if let Some(proposal) = self.plan.proposals.first().filter(|_| !is_shown) {
            let reason = proposal.reason.lines().next().unwrap_or_default();
            let text = format!("decide about a change of the plan: {reason}");
            decisions.push((text, Target::Screen(Screen::Plan)));
        }
        let is_reading = self.reviewing.is_some();
        let mut add = |text: &str, state| {
            let waiting = self.assignments.iter();
            let waiting = waiting.filter(|a| a.state == state && !is_with_planner(a));
            let waiting: Vec<_> = waiting.map(|a| a.id).collect();
            if let Some(first) = waiting.first() {
                let ids: Vec<_> = waiting.iter().map(|id| format!("#{}", id.0)).collect();
                let text = format!("{text}: {}", ids.join(", "));
                decisions.push((text, Target::Decide(*first)));
            }
        };
        if !is_reading || self.screen != Screen::Work {
            add("answer a worker's question", AssignmentState::NeedsInput);
        }
        if !is_reading {
            add("review finished work", AssignmentState::InReview);
        }
        decisions
    }

    /// Asks for the decision that work needs, if any.
    fn open(&mut self, id: AssignmentId) -> Vec<Action> {
        let mut assignments = self.assignments.iter();
        match assignments.find(|a| a.id == id).map(|a| a.state) {
            Some(AssignmentState::NeedsInput) => {
                self.form = Some(Form::new(Purpose::Answer { assignment: id }));
                Vec::new()
            }
            Some(AssignmentState::InReview) => {
                self.send(|_| Command::ReadReview { assignment: id })
            }
            _ => Vec::new(),
        }
    }

    /// Shows work, unless that would lose comments on other work.
    fn go_to_work(&mut self, id: AssignmentId) -> Vec<Action> {
        self.show(Screen::Work);
        if let Some(reviewing) = &self.reviewing {
            if reviewing.review.assignment == id {
                return Vec::new();
            }
            if !reviewing.comments.is_empty() {
                self.notice = Some("Finish this review first, or leave it with esc".into());
                return Vec::new();
            }
            self.reviewing = None;
        }
        self.select_assignment(id)
    }

    /// The work on a task, if it has started.
    pub fn work_on(&self, task: TaskId) -> Option<AssignmentId> {
        let state = self.plan.states.iter().find(|state| state.task == task)?;
        let id = state.assignment?;
        let mut assignments = self.assignments.iter();
        assignments.any(|a| a.id == id).then_some(id)
    }

    fn shows_graph(&self) -> bool {
        self.screen == Screen::Plan && self.as_graph
    }

    /// The graph on the plan screen: the plan, or what a proposal would make of it.
    pub fn shown_graph(&self) -> &Graph {
        match self.shown_proposal().map(|proposal| &proposal.result) {
            Some(Ok(graph)) => graph,
            _ => &self.plan.graph,
        }
    }

    fn select_neighbor(&mut self, direction: Direction) -> Vec<Action> {
        let next = Layout::new(self.shown_graph()).next(self.task, direction);
        if next.is_some() {
            self.task = next;
            self.scroll.set(0);
        }
        self.reveal.set(true);
        Vec::new()
    }

    fn review_key(&mut self, key: KeyCode) {
        let Some(reviewing) = &mut self.reviewing else {
            return;
        };
        match key {
            KeyCode::Down | KeyCode::Char('j') => reviewing.move_by(1),
            KeyCode::Up | KeyCode::Char('k') => reviewing.move_by(-1),
            KeyCode::PageDown => reviewing.move_by(PAGE as isize),
            KeyCode::PageUp => reviewing.move_by(-(PAGE as isize)),
            KeyCode::Right | KeyCode::Char(']') => reviewing.move_to_file(true),
            KeyCode::Left | KeyCode::Char('[') => reviewing.move_to_file(false),
            KeyCode::Char('c') => {
                let row = reviewing.cursor;
                if reviewing.file(row).is_none() {
                    self.notice = Some("Move to a line of a file to comment on it".into());
                    return;
                }
                let mut form = Form::new(Purpose::Comment { row });
                form.text = reviewing.comments.get(&row).cloned().unwrap_or_default();
                self.form = Some(form);
            }
            KeyCode::Char('r') => self.form = Some(Form::new(Purpose::Changes)),
            // An approval would drop the comments.
            KeyCode::Char('a') if !reviewing.comments.is_empty() => {
                self.notice = Some("Send your comments with r, or leave to drop them".into());
            }
            KeyCode::Char('a') => self.confirming = Some(Confirm::Approve),
            KeyCode::Esc | KeyCode::Char('q') if reviewing.comments.is_empty() => {
                self.reviewing = None;
            }
            KeyCode::Esc | KeyCode::Char('q') => self.confirming = Some(Confirm::LeaveReview),
            _ => {}
        }
    }

    /// Closes the review when a decision was made, here or in another client.
    fn check_review(&mut self) {
        let waiting = |id| {
            let mut assignments = self.assignments.iter();
            assignments.any(|a| a.id == id && a.state == AssignmentState::InReview)
        };
        let shown = self.reviewing.as_ref().map(|r| r.review.assignment);
        if shown.is_some_and(|id| !waiting(id)) {
            self.reviewing = None;
        }
    }

    pub fn selected(&self) -> Option<&Assignment> {
        let selected = self.selected?;
        self.assignments.iter().find(|a| a.id == selected)
    }

    fn show(&mut self, screen: Screen) -> Vec<Action> {
        self.screen = screen;
        self.proposal_hidden = false;
        self.reveal.set(true);
        self.scroll.set(0);
        Vec::new()
    }

    /// The proposal that covers the plan until the user decides or puts it aside.
    pub fn shown_proposal(&self) -> Option<&Proposal> {
        self.plan
            .proposals
            .first()
            .filter(|_| !self.proposal_hidden)
    }

    pub fn selected_task(&self) -> Option<&Task> {
        self.shown_graph().task(self.task?)
    }

    /// Moves through the tasks in the order in which they are shown: by milestone.
    fn select_task(&mut self, step: isize) {
        let graph = &self.plan.graph;
        let milestones = graph.milestones.iter().map(|milestone| Some(milestone.id));
        let mut shown = Vec::new();
        for milestone in milestones.chain([None]) {
            let tasks = graph
                .tasks
                .iter()
                .filter(|task| task.milestone == milestone);
            shown.extend(tasks.map(|task| task.id));
        }
        let Some(last) = shown.len().checked_sub(1) else {
            return;
        };
        let current = shown.iter().position(|id| Some(*id) == self.task);
        let next = current.map_or(0, |index| index.saturating_add_signed(step).min(last));
        self.task = Some(shown[next]);
    }

    /// Moves the selection. The first press selects the newest assignment.
    fn select(&mut self, step: isize) -> Vec<Action> {
        self.scroll.set(0);
        match self.screen {
            Screen::Work => {}
            Screen::Plan => {
                self.select_task(step);
                return Vec::new();
            }
            Screen::Planner => return Vec::new(),
        }
        let Some(last) = self.assignments.len().checked_sub(1) else {
            return Vec::new();
        };
        let current = self
            .assignments
            .iter()
            .position(|a| Some(a.id) == self.selected);
        let next = current.map_or(last, |index| index.saturating_add_signed(step).min(last));
        self.select_assignment(self.assignments[next].id)
    }

    fn select_assignment(&mut self, id: AssignmentId) -> Vec<Action> {
        if self.selected == Some(id) {
            return Vec::new();
        }
        self.scroll.set(0);
        self.selected = Some(id);
        self.activity.clear();
        self.follow()
    }

    /// Asks what the selected worker did so far. Events report what follows.
    fn follow(&mut self) -> Vec<Action> {
        match self.selected {
            Some(assignment) => self.send(|_| Command::Activity { assignment }),
            None => Vec::new(),
        }
    }

    fn submit(&mut self) -> Vec<Action> {
        // The form stays open when it cannot be sent, so that no text is lost.
        if self.connection != Connection::Connected {
            return self.send(|path| Command::Pause { path });
        }
        let Some(Form { purpose, text }) = self.form.take() else {
            return Vec::new();
        };
        let text = text.trim().to_owned();
        match purpose {
            Purpose::Title if text.is_empty() => Vec::new(),
            Purpose::Title => {
                self.form = Some(Form::new(Purpose::Description { title: text }));
                Vec::new()
            }
            Purpose::Description { title } => self.send(|path| Command::AddTask {
                path,
                title,
                description: text,
            }),
            Purpose::Answer { .. } | Purpose::Message if text.is_empty() => Vec::new(),
            Purpose::Message => {
                self.scroll.set(0);
                self.send(|path| Command::Tell { path, text })
            }
            Purpose::Comment { row } => {
                if let Some(reviewing) = &mut self.reviewing {
                    if text.is_empty() {
                        reviewing.comments.remove(&row);
                    } else {
                        reviewing.comments.insert(row, text);
                    }
                }
                Vec::new()
            }
            Purpose::Changes => {
                let Some(reviewing) = &self.reviewing else {
                    return Vec::new();
                };
                let comment = reviewing.message(&text);
                if comment.is_empty() {
                    self.notice = Some("Say what has to change".into());
                    return Vec::new();
                }
                let assignment = reviewing.review.assignment;
                let commit = reviewing.review.commit.clone();
                // The comments stay until the daemon confirms the new state.
                self.send(|_| Command::RequestChanges {
                    assignment,
                    commit,
                    comment,
                })
            }
            Purpose::Rejection { proposal } => self.send(|_| Command::Reject {
                proposal,
                comment: text,
            }),
            Purpose::Answer { assignment } => {
                let answer = self.option(assignment, &text).unwrap_or(text);
                self.send(|_| Command::Answer { assignment, answer })
            }
        }
    }

    /// The option that a number stands for.
    fn option(&self, assignment: AssignmentId, text: &str) -> Option<String> {
        let assignment = self.assignments.iter().find(|a| a.id == assignment)?;
        let options = &assignment.question.as_ref()?.options;
        let number: usize = text.parse().ok()?;
        options.get(number.checked_sub(1)?).cloned()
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
        match event {
            Event::ProjectChanged { project } => self.project = Some(project),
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
                match known.find(|known| known.id == assignment.id) {
                    Some(known) => *known = assignment,
                    None => self.assignments.push(assignment),
                }
                self.check_review();
            }
            Event::Activity { assignment, line } => {
                if self.selected == Some(assignment) {
                    self.activity.push(line);
                    let excess = self.activity.len().saturating_sub(LOG_LENGTH);
                    self.activity.drain(..excess);
                }
            }
            Event::PlanChanged { plan } => {
                let shown = |plan: &Plan| plan.proposals.first().map(|proposal| proposal.id);
                if shown(&plan) != shown(&self.plan) {
                    self.proposal_hidden = false;
                    self.scroll.set(0);
                }
                self.plan = plan;
            }
            Event::Chat { message } => {
                if self.chat.last().is_none_or(|last| last.id < message.id) {
                    self.chat.push(message);
                }
                let excess = self.chat.len().saturating_sub(LOG_LENGTH);
                self.chat.drain(..excess);
            }
            Event::ShuttingDown => self.connection = Connection::DaemonStopped,
        }
    }

    fn response(&mut self, id: u64, result: Reply) -> Vec<Action> {
        let stopping = self
            .stop_request
            .take_if(|request| *request == id)
            .is_some();
        match result {
            Reply::Error { message } => self.notice = Some(message),
            Reply::Opened(opened) => {
                self.project = Some(opened.project);
                self.assignments = opened.assignments;
                self.check_review();
                self.log = opened.history;
                self.plan = opened.plan;
                self.chat = opened.chat;
                return self.follow();
            }
            Reply::Done if stopping => return vec![Action::Quit],
            Reply::Activity { assignment, lines } => {
                // The selection may have moved on.
                if self.selected == Some(assignment) {
                    self.activity = lines;
                }
            }
            Reply::Review(review) => {
                let found = self.selected().filter(|a| a.id == review.assignment);
                if let Some(assignment) = found {
                    let summary = assignment.summary.clone().unwrap_or_default();
                    self.reviewing = Some(Reviewing::new(*review, &summary));
                }
            }
            Reply::Done | Reply::Projects { .. } | Reply::Plan(_) | Reply::Text { .. } => {}
        }
        Vec::new()
    }
}

/// Whether the planner still looks at the question of this work. The user can answer it, but does
/// not have to.
pub fn is_with_planner(assignment: &Assignment) -> bool {
    let question = assignment.question.as_ref();
    question.is_some_and(|question| question.waits_for == Respondent::Planner)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use choreographer_core::graph::{Author, Graph, Progress, Readiness};
    use choreographer_core::project::ProjectId;
    use choreographer_core::protocol::{Opened, Speaker, TaskState};
    use choreographer_core::usage::{ProjectUsage, Usage};

    pub fn project(state: ProjectState) -> Project {
        Project {
            id: ProjectId(1),
            path: "/work/demo".into(),
            state,
            clients: 1,
            runs: 0,
            max_workers: 3,
            planning: false,
            usage: ProjectUsage::default(),
            problem: None,
            untrusted: Vec::new(),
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

    pub fn opened(state: ProjectState, untrusted: &[&str]) -> App {
        let mut app = App::new("/work/demo".into());
        app.update(Message::Connected);
        let mut project = project(state);
        project.untrusted = untrusted.iter().map(|c| (*c).to_owned()).collect();
        respond(
            &mut app,
            1,
            Reply::Opened(Box::new(Opened {
                project,
                assignments: Vec::new(),
                history: vec![entry(1, "Added /work/demo")],
                plan: Plan::default(),
                chat: Vec::new(),
            })),
        );
        app
    }

    fn respond(app: &mut App, id: u64, result: Reply) -> Vec<Action> {
        app.update(Message::Server(ServerMessage::Response { id, result }))
    }

    fn event(app: &mut App, event: Event) {
        app.update(Message::Server(ServerMessage::Event(event)));
    }

    fn press(app: &mut App, key: char) -> Vec<Action> {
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
    fn trust_is_only_given_when_commands_are_shown() {
        assert_eq!(press(&mut opened(ProjectState::Active, &[]), 't'), []);
        let mut app = opened(ProjectState::Active, &["check: npm test"]);
        let commands = vec!["check: npm test".to_owned()];
        let path = "/work/demo".into();
        assert_eq!(
            press(&mut app, 't'),
            [Action::Send(Command::Trust { path, commands })]
        );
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
            id: AssignmentId(id),
            title: format!("Task {id}"),
            state,
            outcome: None,
            summary: None,
            problem: None,
            question: None,
            usage: Usage::default(),
            runs: Vec::new(),
        }
    }

    /// An app with these assignments, of which the last one is selected.
    pub fn working(assignments: Vec<Assignment>) -> App {
        let mut app = opened(ProjectState::Active, &[]);
        for assignment in assignments {
            event(&mut app, Event::AssignmentChanged { assignment });
        }
        press(&mut app, 'j');
        app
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
        assert_eq!(app.form.unwrap().text, "Title");
    }

    #[test]
    fn a_number_answers_with_that_option() {
        let mut asking = assignment(7, AssignmentState::NeedsInput);
        asking.question = Some(choreographer_core::assignment::Question {
            question: "Which one?".into(),
            options: vec!["left".into(), "right".into()],
            waits_for: Default::default(),
            recommendation: None,
        });
        for (typed, expected) in [("2", "right"), ("3", "3"), ("both", "both")] {
            let mut app = working(vec![asking.clone()]);
            press(&mut app, 'a');
            let command = Command::Answer {
                assignment: AssignmentId(7),
                answer: expected.into(),
            };
            assert_eq!(enter(&mut app, typed), [Action::Send(command)]);
        }
    }

    #[test]
    fn only_the_selected_worker_is_followed() {
        let running = |id| assignment(id, AssignmentState::Running);
        let mut app = working(vec![running(1), running(2)]);
        let line = |id, line: &str| Event::Activity {
            assignment: AssignmentId(id),
            line: line.into(),
        };
        event(&mut app, line(1, "one"));
        event(&mut app, line(2, "two"));
        assert_eq!(app.activity, ["two"]);

        let request = Command::Activity {
            assignment: AssignmentId(1),
        };
        assert_eq!(press(&mut app, 'k'), [Action::Send(request)]);
        let late = Reply::Activity {
            assignment: AssignmentId(2),
            lines: vec!["two".into()],
        };
        respond(&mut app, 9, late);
        assert!(app.activity.is_empty());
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
            depends_on: Default::default(),
        };
        Graph {
            milestones: Vec::new(),
            tasks: titles.iter().enumerate().map(task).collect(),
        }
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
                edits: Vec::new(),
                revision: 4,
                result: Ok(graph(&["Base", "Extra"])),
            }],
        }
    }

    pub fn proposing() -> App {
        let mut app = opened(ProjectState::Active, &[]);
        event(&mut app, Event::PlanChanged { plan: plan(7) });
        app
    }

    pub fn says(app: &mut App, id: i64, speaker: Speaker, text: &str) {
        let text = text.into();
        let message = ChatMessage {
            id,
            speaker,
            text,
            at: 0,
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
        assert_eq!(app.screen, Screen::Planner);
        let tell = Command::Tell {
            path: "/work/demo".into(),
            text: "Hi".into(),
        };
        assert_eq!(enter(&mut app, "Hi"), [Action::Send(tell)]);
    }

    #[test]
    fn keys_for_work_do_nothing_on_other_screens() {
        let mut app = working(vec![assignment(1, AssignmentState::Running)]);
        app.update(Message::Key(KeyCode::Tab.into()));
        assert_eq!(app.screen, Screen::Plan);
        press(&mut app, 'c');
        assert_eq!(app.confirming, None);
    }

    pub fn reviewing() -> App {
        let mut app = working(vec![assignment(1, AssignmentState::InReview)]);
        app.update(Message::Key(KeyCode::Enter.into()));
        let result = Reply::Review(Box::new(crate::review::tests::review()));
        app.update(Message::Server(ServerMessage::Response { id: 9, result }));
        app
    }

    #[test]
    fn finished_work_is_opened_and_approved() {
        let mut app = working(vec![assignment(1, AssignmentState::InReview)]);
        let read = Command::ReadReview {
            assignment: AssignmentId(1),
        };
        assert_eq!(
            app.update(Message::Key(KeyCode::Enter.into())),
            [Action::Send(read)]
        );

        let mut app = reviewing();
        press(&mut app, 'a');
        let (assignment_id, commit) = (AssignmentId(1), "abc".to_owned());
        let approve = Command::Approve {
            assignment: assignment_id,
            commit,
        };
        assert_eq!(press(&mut app, 'y'), [Action::Send(approve)]);
        let assignment = assignment(1, AssignmentState::Approved);
        event(&mut app, Event::AssignmentChanged { assignment });
        assert!(app.reviewing.is_none());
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
        press(&mut app, 'q');
        assert_eq!(app.confirming, Some(Confirm::LeaveReview));
        press(&mut app, 'n');

        press(&mut app, 'r');
        let request = Command::RequestChanges {
            assignment: AssignmentId(1),
            commit: "abc".into(),
            comment: "Almost\n\nsrc/a.rs:\nSplit this".into(),
        };
        assert_eq!(enter(&mut app, "Almost"), [Action::Send(request)]);
        assert!(app.reviewing.is_some(), "the daemon may refuse it");
    }
}
