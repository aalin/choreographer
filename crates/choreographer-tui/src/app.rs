//! What the TUI knows and how it reacts. Nothing here touches the terminal or the network.

use choreographer_core::project::{Project, ProjectState};
use choreographer_core::protocol::{Command, Event, LogEntry, Reply, ServerMessage};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::path::PathBuf;

/// Older lines are dropped, so that a long session does not use more and more memory.
const LOG_LENGTH: usize = 1000;

#[derive(Debug)]
pub enum Message {
    Key(KeyEvent),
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

pub struct App {
    path: PathBuf,
    pub connection: Connection,
    pub project: Option<Project>,
    pub log: Vec<LogEntry>,
    /// Something went wrong with the last action.
    pub notice: Option<String>,
    pub confirming_stop: bool,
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
            notice: None,
            confirming_stop: false,
            stop_request: None,
        }
    }

    pub fn update(&mut self, message: Message) -> Vec<Action> {
        match message {
            Message::Key(key) => self.key(key),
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
        if self.confirming_stop {
            self.confirming_stop = false;
            return match key.code {
                KeyCode::Char('y') => self.send(|path| Command::Stop { path }),
                _ => Vec::new(),
            };
        }
        self.notice = None;
        match key.code {
            KeyCode::Char('q') => vec![Action::Quit],
            KeyCode::Char('S') => {
                self.confirming_stop = true;
                Vec::new()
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
            Event::AssignmentChanged { .. } | Event::Activity { .. } => {}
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
            Reply::Opened {
                project, history, ..
            } => {
                self.project = Some(project);
                self.log = history;
            }
            Reply::Done if stopping => return vec![Action::Quit],
            Reply::Done | Reply::Projects { .. } | Reply::Activity { .. } => {}
        }
        Vec::new()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use choreographer_core::project::ProjectId;

    pub fn project(state: ProjectState) -> Project {
        Project {
            id: ProjectId(1),
            path: "/work/demo".into(),
            state,
            clients: 1,
            runs: 0,
            max_workers: 3,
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
            Reply::Opened {
                project,
                assignments: Vec::new(),
                history: vec![entry(1, "Added /work/demo")],
            },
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
}
