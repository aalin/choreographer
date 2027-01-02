//! Work that waits for the limit of a provider, and trying it now.

use super::{Action, App, Connection};
use choreographer_core::protocol::Command;
use choreographer_texts::tui as texts;

impl App {
    /// Whether something would start if no limit were reached.
    pub fn waits_for_limit(&self) -> bool {
        let project = self.project.as_ref();
        self.connection == Connection::Connected
            && self.is_running()
            && project.is_some_and(|project| !project.held_by_limits.is_empty())
    }

    /// Why the agent of the conversation on the screen does not answer yet.
    pub fn limit_of_talk(&self) -> Option<&str> {
        let project = self.project.as_ref().filter(|_| self.waits_for_limit())?;
        match self.ideas.is_open() {
            true => project.limit_of_idea(self.ideas.chosen()?.summary.id),
            false => project.limit_of_planner(),
        }
    }

    pub(super) fn try_now(&mut self) -> Vec<Action> {
        if !self.waits_for_limit() {
            self.notice = Some(texts::notices::NO_WORK_AT_LIMIT.into());
            return Vec::new();
        }
        self.send(|path| Command::TryNow { path })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{event, planned_work, press, project};
    use crate::view::tests::{button, click_at, sized};
    use choreographer_core::assignment::AssignmentState;
    use choreographer_core::project::ProjectState;
    use choreographer_core::protocol::Event;
    use choreographer_core::reached::Held;

    #[test]
    fn a_reached_limit_is_shown_with_a_key_and_a_button() {
        let mut app = planned_work(&[AssignmentState::Queued]);
        assert!(press(&mut app, 'R').is_empty());
        assert_eq!(app.notice.as_deref(), Some("No work waits for a limit"));

        let text = "Claude limit reached, continues at 00:20";
        let mut held = Held::new(text.into());
        held.work.push(app.assignments[0].id);
        let mut project = project(ProjectState::Active);
        project.held_by_limits.push(held);
        event(&mut app, Event::ProjectChanged { project });
        for size in [(80, 24), (120, 40)] {
            let screen = sized(&app, size.0, size.1);
            assert!(screen.contains(&format!("{text}  R try now")), "{screen}");
            assert!(screen.contains("NEEDS YOU "), "{screen}");
        }
        // In the status, and at the work.
        let screen = sized(&app, 160, 40);
        assert!(
            screen.matches("Claude limit reached").count() > 1,
            "{screen}"
        );

        let command = Command::TryNow {
            path: "/work/demo".into(),
        };
        let expected = [Action::Send(command)];
        assert_eq!(press(&mut app, 'R'), expected);
        let (column, _, row) = button(&app, (160, 40), " R try now ");
        assert_eq!(click_at(&mut app, column, row), expected);
    }
}
