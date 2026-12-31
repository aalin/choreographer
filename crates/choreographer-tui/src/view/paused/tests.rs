use super::*;
use crate::app::ideas::tests::{act, ideas};
use crate::app::tests::{assignment, opened, planned_work, press};
use crate::app::{Action, Message};
use crate::view::tests::{click_text, sized};
use choreographer_core::assignment::AssignmentState;
use choreographer_core::protocol::Command;

const BUTTON: &str = " p resume ";

fn set(app: &mut App, state: ProjectState) {
    app.project.as_mut().unwrap().state = state;
}

fn resumes(actions: &[Action]) -> bool {
    matches!(actions.last(), Some(Action::Send(Command::Resume { .. })))
}

#[test]
fn every_view_has_the_line_and_a_click_on_it_resumes() {
    let keys = ["", "b", "u", "i", "g", "?", "??", "m"];
    for (state, text) in [
        (ProjectState::Paused, "The project is paused"),
        (ProjectState::Stopped, "The project is stopped"),
    ] {
        for keys in keys {
            for size in [(120, 40), (80, 24)] {
                let mut app = planned_work(&[AssignmentState::Queued]);
                app.selection = Some(app.selection_of(app.assignments[0].id));
                for key in keys.chars() {
                    press(&mut app, key);
                }
                let active = sized(&app, size.0, size.1);
                assert!(!active.contains("The project is"), "{keys}: {active}");
                set(&mut app, state);
                let shown = sized(&app, size.0, size.1);
                let line = shown.lines().nth(1).unwrap();
                assert!(line.contains(text), "{keys}: {shown}");
                // The small help gets all clicks, and one beside it only closes it.
                if keys != "?" {
                    let actions = click_text(&mut app, size, BUTTON);
                    assert!(resumes(&actions), "{keys}: {actions:?}");
                }
            }
        }
    }
}

#[test]
fn the_line_says_what_still_runs_and_keeps_its_button() {
    let mut app = planned_work(&[AssignmentState::Running, AssignmentState::Running]);
    set(&mut app, ProjectState::Paused);
    let line = |app: &App, width| sized(app, width, 24).lines().nth(1).unwrap().to_owned();
    let long = "2 runs still finish. Nothing new starts, and the planner does not answer.";
    assert!(line(&app, 120).contains(long));
    assert!(line(&app, 80).contains("2 runs still finish. Nothing new starts."));
    for width in [20, 30, 40, 60] {
        assert!(line(&app, width).contains(BUTTON), "{width}");
    }
    app.assignments = vec![assignment(1, AssignmentState::Running)];
    app.project.as_mut().unwrap().planning = true;
    let long = "1 run still finishes. Nothing new starts, and the planner answers no new messages.";
    assert!(line(&app, 130).contains(long));

    // Nobody knows the state without the daemon.
    app.connection = Connection::Reconnecting;
    assert!(!sized(&app, 120, 40).contains("The project is"));
}

#[test]
fn the_text_boxes_say_that_messages_are_answered_later() {
    // Lines of the pane are next to those of other panes, so this looks for the start.
    let planner = "You can write, and the planner";
    let mut app = opened(ProjectState::Active, &[]);
    assert!(!sized(&app, 120, 40).contains(planner));
    set(&mut app, ProjectState::Paused);
    assert!(sized(&app, 120, 40).contains(planner));
    // The box is a single line.
    let short = "The planner answers when the project goes on.";
    let shown = sized(&app, 80, 24);
    assert!(shown.contains(short), "{shown}");
    press(&mut app, 'm');
    app.update(Message::Paste("Hello".into()));
    for (width, height) in [(120, 40), (80, 24)] {
        let shown = sized(&app, width, height);
        assert!(shown.contains(planner), "{shown}");
        assert!(shown.contains("Hello"), "{shown}");
    }
    app.project.as_mut().unwrap().planning = true;
    let ends = "The planner still ends its turn";
    assert!(sized(&app, 120, 40).contains(ends));
    // Stopping interrupts it.
    set(&mut app, ProjectState::Stopped);
    assert!(sized(&app, 120, 40).contains(planner));

    let mut app = ideas();
    set(&mut app, ProjectState::Paused);
    act(&mut app, KeyCode::Char('i'));
    let shown = sized(&app, 120, 40);
    assert!(shown.contains("You can write, and the agent"), "{shown}");
}
