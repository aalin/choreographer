//! The hint that a project has no instructions for agents, and the two answers to it.

use super::{Action, App, Connection};
use crate::mouse::Target;
use choreographer_core::protocol::Command;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// Asks the planner to propose a task that writes them.
pub const ASK: KeyCode = KeyCode::Char('A');
/// Never shows the hint again.
pub const DISMISS: KeyCode = KeyCode::Char('D');

impl App {
    pub fn lacks_instructions(&self) -> bool {
        let project = self.project.as_ref();
        self.connection == Connection::Connected
            && project.is_some_and(|project| project.lacks_instructions)
    }

    /// Handles the keys of the hint. They only work while the user sees it, because one sends a
    /// message and the other is for good.
    pub(super) fn instructions_key(&mut self, key: KeyEvent) -> Option<Vec<Action>> {
        let others = KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER;
        let is_answer = matches!(key.code, ASK | DISMISS) && !key.modifiers.intersects(others);
        let is_visible = self.hits.borrow().shows(Target::Key(key.code.into()));
        // The ideas cover the hint, and have the same key for something else.
        let is_covered = self.ideas.is_open();
        if !is_answer || !is_visible || is_covered || !self.lacks_instructions() {
            return None;
        }
        Some(self.send(|path| match key.code {
            ASK => Command::AskForInstructions { path },
            _ => Command::DismissInstructions { path },
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{event, opened, press, project};
    use crate::view::tests::{button, click, sized};
    use choreographer_core::project::ProjectState;
    use choreographer_core::protocol::Event;

    fn lacking(untrusted: &[&str]) -> App {
        let mut app = opened(ProjectState::Active, &[]);
        let mut project = project(ProjectState::Active);
        project.lacks_instructions = true;
        project.untrusted = untrusted.iter().map(|one| (*one).to_owned()).collect();
        event(&mut app, Event::ProjectChanged { project });
        app
    }

    #[test]
    fn mouse_and_keys_answer_the_hint() {
        let path = || "/work/demo".into();
        let ask = [Action::Send(Command::AskForInstructions { path: path() })];
        let dismiss = [Action::Send(Command::DismissInstructions { path: path() })];
        let mut app = lacking(&[]);
        assert_eq!(click(&mut app, "ask the planner"), ask);
        assert_eq!(click(&mut app, "do not show again"), dismiss);
        assert_eq!(press(&mut app, 'A'), ask);
        assert_eq!(press(&mut app, 'D'), dismiss);
        press(&mut app, 'b');
        sized(&app, 90, 24);
        assert_eq!(press(&mut app, 'A'), ask, "the board shows it, too");

        let project = project(ProjectState::Active);
        event(&mut app, Event::ProjectChanged { project });
        assert!(!sized(&app, 120, 40).contains("AGENTS.md"));
        assert_eq!(press(&mut app, 'A'), []);
    }

    #[test]
    fn the_hint_is_quiet_and_gives_way() {
        let app = lacking(&[]);
        let shown = sized(&app, 120, 40);
        assert!(shown.contains("No AGENTS.md: agents have to explore the code for each task."));
        assert!(shown.contains(" NEEDS YOU ") && shown.contains("Nothing right now."));
        assert!(app.decisions().is_empty());
        for size in [(120, 40), (80, 24), (60, 24)] {
            button(&app, size, " A ask the planner ");
            button(&app, size, " D do not show again ");
        }

        let mut small = lacking(&[]);
        for (width, height) in [(120, 20), (40, 40)] {
            assert!(!sized(&small, width, height).contains("AGENTS.md"));
            assert_eq!(press(&mut small, 'A'), [], "nobody sees it");
        }
        let urgent = sized(&lacking(&["setup: a"]), 120, 40);
        assert!(urgent.contains("setup: a") && !urgent.contains("AGENTS.md"));
    }
}
