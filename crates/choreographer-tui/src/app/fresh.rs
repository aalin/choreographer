//! Letting the planner start fresh, after a question.

use super::{Action, App, Confirm, Connection};
use crate::panes::Pane;
use choreographer_core::fresh::{FreshStart, NOTHING_TO_DO, PlannerSession};
use choreographer_core::protocol::Command;

impl App {
    pub fn planner_session(&self) -> Option<&PlannerSession> {
        self.project.as_ref()?.planner_session.as_ref()
    }

    /// Whether the planner starts fresh as soon as its turn has ended.
    pub fn fresh_start_waits(&self) -> bool {
        let session = self.planner_session();
        session.is_some_and(|session| session.fresh_start == Some(FreshStart::Waits))
    }

    pub fn can_start_fresh(&self) -> bool {
        let session = self.planner_session();
        self.connection == Connection::Connected
            && session.is_some_and(|session| session.fresh_start.is_none())
    }

    /// Asks the user first. The key only works while they see the conversation with the planner.
    pub(super) fn ask_fresh_start(&mut self) {
        if self.covers_panes() || !self.panes.is_visible(Pane::Planner) {
            return;
        }
        if self.can_start_fresh() {
            self.confirming = Some(Confirm::StartFresh);
        } else if self.connection == Connection::Connected && self.planner_session().is_none() {
            self.notice = Some(NOTHING_TO_DO.into());
        }
    }

    pub(super) fn start_fresh(&mut self) -> Vec<Action> {
        self.send(|path| Command::StartFresh { path })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::{event, opened, press, project, says};
    use crate::view::tests::{button, click_at, sized};
    use choreographer_core::project::ProjectState;
    use choreographer_core::protocol::{Event, PlannerNow, Speaker};

    /// The planner works in a session of this size.
    fn planning(size: u64, fresh_start: Option<FreshStart>) -> App {
        let mut app = opened(ProjectState::Active, &[]);
        says(&mut app, 1, Speaker::User, "Hello");
        let mut project = project(ProjectState::Active);
        project.planning = true;
        project.planner_session = Some(PlannerSession {
            size: Some(size),
            fresh_start,
        });
        event(&mut app, Event::ProjectChanged { project });
        app
    }

    #[test]
    fn key_and_button_ask_before_the_planner_starts_fresh() {
        let command = Command::StartFresh {
            path: "/work/demo".into(),
        };
        for with_mouse in [false, true] {
            let mut app = planning(12_000, None);
            sized(&app, 120, 40);
            let actions = match with_mouse {
                true => {
                    let (column, _, row) = button(&app, (120, 40), " N start fresh ");
                    click_at(&mut app, column, row)
                }
                false => press(&mut app, 'N'),
            };
            assert!(actions.is_empty());
            assert_eq!(app.confirming, Some(Confirm::StartFresh));
            let screen = sized(&app, 120, 40);
            assert!(screen.contains("12k tokens"), "{screen}");
            assert!(screen.contains("not worth it yet"), "{screen}");
            assert_eq!(press(&mut app, 'y'), [Action::Send(command.clone())]);
        }
    }

    #[test]
    fn the_conversation_says_that_a_fresh_start_waits_also_while_the_planner_writes() {
        let mut app = planning(50_000, Some(FreshStart::Waits));
        let now = PlannerNow {
            running: None,
            since: 0,
        };
        event(&mut app, Event::PlannerNow { now });
        let screen = sized(&app, 120, 40);
        assert!(screen.contains("Thinking") && screen.contains("Starts fresh after this turn"));
        assert!(!screen.contains("start fresh"), "the button is gone");
        let text = "Some words".into();
        event(&mut app, Event::PlannerText { from: 0, text });
        let screen = sized(&app, 120, 40);
        assert!(screen.contains("Some words") && screen.contains("Starts fresh after this turn"));
        assert!(!screen.contains("Thinking"));
        press(&mut app, 'N');
        assert_eq!(app.confirming, None);
    }
}
