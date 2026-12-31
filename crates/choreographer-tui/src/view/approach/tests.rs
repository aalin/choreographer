use crate::app::approach::tests::{approach, change, questions, showing};
use crate::app::{Confirm, Message, View};
use crate::view::tests::{button, click_at, click_text, sized};
use choreographer_core::approach::ApproachState;
use choreographer_core::assignment::{AssignmentId, AssignmentState};
use choreographer_core::settled::SettledBy;
use ratatui::crossterm::event::KeyCode;

const SIZE: (u16, u16) = (120, 40);

#[test]
fn the_view_shows_the_approach_its_questions_and_the_decision() {
    let mut app = showing(&questions());
    let shown = sized(&app, SIZE.0, SIZE.1);
    for text in [
        "Approach: Task 11",
        "shows you its approach",
        "I add a table.",
        "Question 2 of 2",
        "right",
    ] {
        assert!(shown.contains(text), "{text} is missing in\n{shown}");
    }
    assert!(!shown.contains("Version"), "{shown}");

    // The approach stays below the list, and the last step approves.
    let (column, _, row) = button(&app, SIZE, " a Approve ");
    click_at(&mut app, column, row);
    for (option, next) in [
        ("right", "enter Next: question 2 of 2"),
        ("two", "enter Check your answers"),
    ] {
        click_text(&mut app, SIZE, option);
        assert!(sized(&app, SIZE.0, SIZE.1).contains("I add a table."));
        click_text(&mut app, SIZE, next);
    }
    button(&app, SIZE, " enter Approve with these answers ");
    click_text(&mut app, SIZE, "esc Leave");
    click_text(&mut app, SIZE, "r Comment");
    assert!(app.form.is_some());

    let mut decided = approach(2, &[]);
    decided.state = ApproachState::Approved;
    decided.answers = "right".into();
    decided.settled_by = Some(SettledBy::User);
    change(&mut app, AssignmentState::InReview, decided);
    app.update(Message::Key(KeyCode::Esc.into()));
    click_text(&mut app, SIZE, " Output ");
    click_text(&mut app, SIZE, " Approach ");
    assert_eq!(app.view(), View::Approach);
    let shown = sized(&app, SIZE.0, SIZE.1);
    for text in ["Version 2", "You approved this approach.", "Your answers"] {
        assert!(shown.contains(text), "{text} is missing in\n{shown}");
    }

    let mut app = showing(&[]);
    click_text(&mut app, SIZE, "a Approve");
    let asked = Confirm::ApproveApproach(AssignmentId(11), 1);
    assert_eq!(app.confirming, Some(asked));
}
