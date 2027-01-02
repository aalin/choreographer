use crate::app::tests::{assignment, choose, event, planned_work, press, working};
use crate::app::{Action, App, Kind, Message};
use crate::board::{Cards, Column};
use crate::signs;
use crate::view::tests::{click, sized};
use choreographer_core::assignment::{Assignment, AssignmentId, AssignmentState, Pause};
use choreographer_core::graph::Author;
use choreographer_core::protocol::{Command, Event};
use ratatui::crossterm::event::KeyCode;

const SIZE: (u16, u16) = (90, 24);

fn enter(app: &mut App) -> Vec<Action> {
    app.update(Message::Key(KeyCode::Enter.into()))
}

fn pause(id: i64, reason: &str) -> Action {
    Action::Send(Command::PauseWork {
        assignment: AssignmentId(id),
        reason: reason.into(),
    })
}

fn resume(id: i64) -> Action {
    let assignment = AssignmentId(id);
    Action::Send(Command::ResumeWork { assignment })
}

/// What the daemon says after a pause.
fn paused(app: &mut App, mut work: Assignment) {
    work.pause = Some(Box::new(Pause {
        by: Author::User,
        reason: Some("too early".into()),
        since: None,
    }));
    event(app, Event::AssignmentChanged { assignment: work });
}

#[test]
fn work_is_paused_and_resumed_by_key_and_by_click() {
    // Also work that is not a task of the plan.
    let planned = || {
        let mut app = planned_work(&[AssignmentState::Running]);
        press(&mut app, 'j');
        app
    };
    let other = || working(vec![assignment(11, AssignmentState::Running)]);
    for mut app in [planned(), other()] {
        sized(&app, SIZE.0, SIZE.1);
        assert_eq!(press(&mut app, 'H'), []);
        let shown = sized(&app, SIZE.0, SIZE.1);
        assert!(shown.contains("You can leave it empty"), "{shown}");
        app.update(Message::Paste("too early".into()));
        assert_eq!(enter(&mut app), [pause(11, "too early")]);
        assert_eq!(click(&mut app, " H pause "), []);
        assert_eq!(enter(&mut app), [pause(11, "")]);

        // Its process has not ended yet.
        let running = app.assignments[0].clone();
        paused(&mut app, running.clone());
        assert!(sized(&app, SIZE.0, SIZE.1).contains("\u{25a0} pausing"));
        let mut ended = running;
        ended.state = AssignmentState::Queued;
        paused(&mut app, ended);
        assert!(!signs::works(&app, &app.assignments[0]));
        let shown = sized(&app, SIZE.0, SIZE.1);
        assert!(shown.contains("paused by you: too early"), "{shown}");
        let cards = Cards::of(app.known());
        assert_eq!(cards.column(Column::OnHold).len(), 1);
        assert!(!app.can_move_card(&cards));

        assert_eq!(click(&mut app, " H resume "), [resume(11)]);
        assert_eq!(press(&mut app, 'H'), [resume(11)]);
        assert_eq!(app.form, None);
    }
}

#[test]
fn work_in_review_is_not_paused_and_a_notice_says_why() {
    let mut app = working(vec![assignment(1, AssignmentState::InReview)]);
    let shown = sized(&app, SIZE.0, SIZE.1);
    assert!(!shown.contains("H pause"), "{shown}");
    assert_eq!(press(&mut app, 'H'), []);
    assert_eq!(app.form, None);
    let notice = app.notice.as_ref().unwrap();
    assert!(notice.contains("waits for your review"), "{notice}");
}

#[test]
fn a_reason_is_dropped_when_the_work_cannot_be_paused_any_more() {
    let mut app = working(vec![assignment(1, AssignmentState::Running)]);
    sized(&app, SIZE.0, SIZE.1);
    press(&mut app, 'H');
    app.update(Message::Paste("later".into()));
    let assignment = assignment(1, AssignmentState::InReview);
    event(&mut app, Event::AssignmentChanged { assignment });
    assert_eq!(enter(&mut app), []);
    let notice = app.notice.as_ref().unwrap();
    assert!(notice.contains("cannot be paused any more"), "{notice}");
}

#[test]
fn a_paused_question_is_put_aside_and_can_still_be_answered() {
    let asking = || assignment(1, AssignmentState::NeedsInput);
    let mut app = working(vec![asking()]);
    assert_eq!(app.decisions().len(), 1);
    paused(&mut app, asking());
    assert!(app.decisions().is_empty());
    let shown = sized(&app, 120, 40);
    assert!(shown.contains("Nothing right now."), "{shown}");
    for text in ["Why?", "a Answer", "This work is paused.", "H resume"] {
        assert!(shown.contains(text), "{text} is missing in\n{shown}");
    }
    press(&mut app, 'a');
    app.update(Message::Paste("Because".into()));
    assert!(matches!(
        enter(&mut app)[..],
        [Action::Send(Command::Answer { .. })]
    ));
    let shown = sized(&app, 120, 40);
    assert!(shown.contains("you resume it with H."), "{shown}");

    // Somebody resumes it before it was answered.
    let mut app = working(vec![asking()]);
    paused(&mut app, asking());
    choose(&mut app, AssignmentId(1));
    let assignment = asking();
    event(&mut app, Event::AssignmentChanged { assignment });
    let kinds: Vec<_> = app.decisions().iter().map(|one| one.kind).collect();
    assert_eq!(kinds, [Kind::Question]);
}
