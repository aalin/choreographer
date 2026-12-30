//! The project cannot be opened: why, and trying it again. Until it works, nothing else can be
//! done, because every other command needs a project.

use super::{Action, App, Confirm, Connection, page, scroll};
use choreographer_core::protocol::Command;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Debug, Default)]
pub struct Opening {
    /// The request that opens the project.
    request: Option<u64>,
    /// Set as long as no project could be opened.
    pub failed: Option<Failed>,
}

#[derive(Debug)]
pub struct Failed {
    /// The directory in which the TUI was started.
    pub path: String,
    /// What the daemon says. Its indented lines are commands.
    pub reason: String,
    /// How often it failed again.
    pub again: usize,
    /// The answer to the newest attempt is on its way.
    pub is_trying: bool,
}

impl Opening {
    pub(super) fn disconnected(&mut self) {
        self.request = None;
        if let Some(failed) = &mut self.failed {
            failed.is_trying = false;
        }
    }
}

impl App {
    pub(super) fn open_project(&mut self) -> Vec<Action> {
        if let Some(failed) = &mut self.opening.failed {
            failed.is_trying = true;
        }
        let path = self.path.clone();
        vec![Action::Send(Command::Open { path })]
    }

    /// The command that opens the project got this number.
    pub fn open_requested(&mut self, request: Option<u64>) {
        self.opening.request = request;
    }

    /// The daemon has answered a request. Returns whether the screen says now why there is no
    /// project. If one was open before, it stays on the screen.
    pub(super) fn open_failed(&mut self, request: u64, problem: Option<&str>) -> bool {
        let is_open = self.opening.request.take_if(|known| *known == request);
        let Some(reason) = problem.filter(|_| is_open.is_some() && self.project.is_none()) else {
            return false;
        };
        let again = self.opening.failed.take().map(|failed| failed.again + 1);
        if again.is_none() {
            self.details_scroll.set(0);
            // Nothing that was visible until now may react.
            self.hits.get_mut().clear();
            self.selecting.get_mut().start_frame();
            self.selecting.get_mut().clear();
            self.pressed = None;
        }
        self.opening.failed = Some(Failed {
            path: self.path.display().to_string(),
            reason: reason.into(),
            again: again.unwrap_or(0),
            is_trying: false,
        });
        true
    }

    /// Closes everything that needs a project. Texts are kept as drafts.
    pub(super) fn check_opening(&mut self) {
        if self.opening.failed.is_none() {
            return;
        }
        self.leave();
        self.find = None;
        self.files = None;
        self.ready = None;
        self.uncover_panes();
        self.confirming
            .take_if(|confirm| !matches!(confirm, Confirm::Quit));
    }

    /// All keys while the project cannot be opened, except those of the list of themes.
    pub(super) fn opening_key(&mut self, key: KeyEvent) -> Vec<Action> {
        let has_control = key.modifiers.contains(KeyModifiers::CONTROL);
        if has_control && key.code == KeyCode::Char('c') {
            return vec![Action::Quit];
        }
        if let Some(confirm) = self.confirming.take() {
            return match key.code {
                KeyCode::Char('y') => self.confirmed(confirm),
                _ => Vec::new(),
            };
        }
        if has_control || key.modifiers.contains(KeyModifiers::ALT) {
            return Vec::new();
        }
        if key.code == KeyCode::Char('T') {
            self.help = false;
            self.open_themes();
            return Vec::new();
        }
        if self.help {
            match key.code {
                KeyCode::Down | KeyCode::Char('j') => scroll(&self.help_scroll, 1),
                KeyCode::Up | KeyCode::Char('k') => scroll(&self.help_scroll, -1),
                KeyCode::PageDown | KeyCode::PageUp => scroll(&self.help_scroll, page(key.code)),
                _ => self.help = false,
            }
            return Vec::new();
        }
        match key.code {
            KeyCode::Char('?') => {
                self.help = true;
                self.help_scroll.set(0);
            }
            KeyCode::Char('q') if self.has_unsent() => self.confirming = Some(Confirm::Quit),
            KeyCode::Char('q') => return vec![Action::Quit],
            KeyCode::Char('r') => return self.try_again(),
            _ => {}
        }
        Vec::new()
    }

    fn try_again(&mut self) -> Vec<Action> {
        match self.connection {
            // The project is opened as soon as there is a connection.
            Connection::DaemonStopped => {
                self.connection = Connection::Reconnecting;
                vec![Action::Reconnect { start: true }]
            }
            Connection::Reconnecting => Vec::new(),
            Connection::Connected => {
                let failed = self.opening.failed.as_ref();
                if failed.is_some_and(|failed| failed.is_trying) {
                    return Vec::new();
                }
                self.notice = None;
                self.open_project()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Message;
    use crate::app::tests::{nothing_yet, opened, press, project, respond};
    use crate::form::Purpose;
    use crate::view::tests::{click, sized};
    use choreographer_core::project::ProjectState;
    use choreographer_core::protocol::Reply;
    use std::time::Duration;

    const REASON: &str = "/work/demo has no commit yet.\nRun this:\n    git add .";

    fn refuse(app: &mut App, request: u64) {
        app.open_requested(Some(request));
        let message = REASON.to_owned();
        assert_eq!(respond(app, request, Reply::Error { message }), []);
    }

    fn unopened() -> App {
        let mut app = App::new("/work/demo".into());
        app.caution = Duration::ZERO;
        app.update(Message::Connected);
        app
    }

    fn open() -> Vec<Action> {
        let path = "/work/demo".into();
        vec![Action::Send(Command::Open { path })]
    }

    #[test]
    fn a_directory_that_cannot_be_opened_says_why_until_it_works() {
        let mut app = unopened();
        press(&mut app, 'm');
        app.update(Message::Paste("Build a shop".into()));
        refuse(&mut app, 1);
        assert!(app.form.is_none());
        assert!(app.draft(&Purpose::Message).is_some(), "it is kept");

        let shown = sized(&app, 90, 24);
        for text in [
            "cannot be opened",
            "has no commit yet.",
            "git add .",
            "another terminal",
        ] {
            assert!(shown.contains(text), "{text} is missing in\n{shown}");
        }
        for text in ["NEEDS YOU", "find", "planner", "board"] {
            assert!(!shown.contains(text), "{text} is in\n{shown}");
        }
        assert!(sized(&app, 40, 8).contains("try again"), "it stays visible");

        for key in ['m', 'n', 'i', 'b', 'p', 'S', '/', 'x'] {
            assert_eq!(press(&mut app, key), [], "{key}");
        }
        app.update(Message::Paste("text".into()));
        assert_eq!(app.update(Message::Key(KeyCode::Enter.into())), []);
        assert!(app.form.is_none() && app.confirming.is_none() && app.find.is_none());

        assert_eq!(press(&mut app, 'r'), open());
        assert_eq!(press(&mut app, 'r'), [], "one attempt at a time");
        refuse(&mut app, 2);
        assert!(sized(&app, 90, 24).contains("after 1 more try"));
        assert_eq!(click(&mut app, "r try again"), open());

        let project = project(ProjectState::Active);
        respond(&mut app, 3, Reply::Opened(Box::new(nothing_yet(project))));
        let shown = sized(&app, 90, 24);
        assert!(shown.contains("NEEDS YOU"), "{shown}");
        assert!(!shown.contains("cannot be opened"), "{shown}");
    }

    #[test]
    fn a_known_project_stays_on_the_screen_if_it_cannot_be_opened_again() {
        let mut app = opened(ProjectState::Active, &[]);
        app.update(Message::Disconnected);
        assert_eq!(app.update(Message::Connected), open());
        refuse(&mut app, 2);
        assert_eq!(app.notice.as_deref(), Some(REASON));
        assert!(sized(&app, 90, 24).contains("NEEDS YOU"));
    }
}
