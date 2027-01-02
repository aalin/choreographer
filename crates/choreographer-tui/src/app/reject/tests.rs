use crate::app::related::Row;
use crate::app::tests::{assignment, event, planned_work, press, reviewed, reviewing, working};
use crate::app::{Action, App, Confirm, Message, View};
use crate::form::Purpose;
use crate::panes::Pane;
use crate::view::tests::{click, sized};
use choreographer_core::assignment::{AssignmentId, AssignmentState, Member};
use choreographer_core::graph::TaskId;
use choreographer_core::image::{Image, ImageId};
use choreographer_core::protocol::{Command, Event};
use ratatui::crossterm::event::KeyCode;

const SIZE: (u16, u16) = (120, 40);

fn key(app: &mut App, code: KeyCode) -> Vec<Action> {
    app.update(Message::Key(code.into()))
}

fn reject(id: i64, reason: &str) -> Action {
    Action::Send(Command::RejectWork {
        assignment: AssignmentId(id),
        reason: reason.into(),
    })
}

fn writes_reason(app: &App) -> bool {
    let form = app.form.as_ref();
    form.is_some_and(|form| matches!(form.purpose, Purpose::RejectWork { .. }))
}

/// Task 1 is finished, and its instructions are shown.
fn instructions() -> App {
    let mut app = reviewed(planned_work(&[AssignmentState::InReview]), 11);
    app.show_view(View::Instructions);
    app
}

#[test]
fn a_reason_is_written_beside_the_review_and_kept_until_it_is_sent() {
    let mut app = reviewing();
    assert_eq!(press(&mut app, 'x'), []);
    assert_eq!(app.view(), View::Review);
    let shown = sized(&app, SIZE.0, SIZE.1);
    assert!(shown.contains("You can leave it empty"), "{shown}");
    app.update(Message::Paste("Too complicated".into()));
    key(&mut app, KeyCode::Esc);
    let shown = sized(&app, 200, 60);
    let note = "Unsent reason to reject: Too complicated";
    assert_eq!(shown.matches(note).count(), 1, "{shown}");
    // The user can also decide for the work now.
    assert!(shown.contains("a Approve"), "{shown}");

    press(&mut app, 'x');
    let sent = key(&mut app, KeyCode::Enter);
    assert_eq!(sent, [reject(1, "Too complicated")]);
    let shown = sized(&app, SIZE.0, SIZE.1);
    assert!(shown.contains("Rejected. Its branch is kept."), "{shown}");
}

#[test]
fn the_reason_may_stay_empty_and_the_changes_need_not_be_read() {
    let mut app = instructions();
    app.reviews.clear();
    sized(&app, SIZE.0, SIZE.1);
    assert_eq!(click(&mut app, " x Reject "), []);
    assert_eq!(app.view(), View::Instructions);
    assert_eq!(key(&mut app, KeyCode::Enter), [reject(11, "")]);
}

#[test]
fn all_tasks_of_a_group_are_on_hold() {
    let mut app = instructions();
    let member = |task| Member {
        task: TaskId(task),
        result: None,
        reason: String::new(),
    };
    app.assignments[0].group = vec![member(1), member(2)];
    press(&mut app, 'x');
    key(&mut app, KeyCode::Enter);
    let shown = sized(&app, SIZE.0, SIZE.1);
    assert!(shown.contains("Rejected. Its tasks are on hold"), "{shown}");
}

#[test]
fn the_old_key_only_says_which_one_rejects() {
    let mut app = instructions();
    assert_eq!(press(&mut app, 'c'), []);
    assert_eq!((&app.confirming, &app.form), (&None, &None));
    assert!(app.notice.as_ref().unwrap().contains("Press x to reject"));
    assert!(!sized(&app, SIZE.0, SIZE.1).contains("c reject"));
}

#[test]
fn the_key_removes_a_selected_image_but_the_button_rejects() {
    let mut app = instructions();
    let task = TaskId(1);
    app.plan.graph.tasks[0].images.push(Image {
        id: ImageId(7),
        name: "shot.png".into(),
        file: "x.png".into(),
    });
    app.panes.focus(Pane::Details);
    sized(&app, SIZE.0, SIZE.1);
    while app.related_row() != Some(Row::Image(ImageId(7))) {
        press(&mut app, ']');
    }
    sized(&app, SIZE.0, SIZE.1);
    press(&mut app, 'x');
    let remove = Some(Confirm::RemoveImage(task, ImageId(7)));
    assert_eq!(app.confirming, remove);
    press(&mut app, 'n');

    sized(&app, SIZE.0, SIZE.1);
    click(&mut app, " x Reject ");
    assert_eq!(app.confirming, None);
    assert!(writes_reason(&app));
}

#[test]
fn a_reason_is_not_sent_for_work_that_is_decided_already() {
    let mut app = working(vec![assignment(1, AssignmentState::InReview)]);
    press(&mut app, 'x');
    app.update(Message::Paste("No".into()));
    let assignment = assignment(1, AssignmentState::Approved);
    event(&mut app, Event::AssignmentChanged { assignment });
    assert!(app.form.as_ref().unwrap().over.is_some());
    assert_eq!(key(&mut app, KeyCode::Enter), []);
}
