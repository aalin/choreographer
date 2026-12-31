use super::*;
use crate::app::Message;
use crate::app::tests::{STILL, assignment, event, planned_work, press};
use crate::board::tests::{group, planned};
use crate::view::tests::sized;
use choreographer_core::approach::{ApproachMark, ApproachSetting, ApproachState};
use choreographer_core::assignment::AssignmentState::{self, NeedsInput, Queued, Running};
use choreographer_core::graph::Author;
use choreographer_core::protocol::Event;
use choreographer_core::question::{Answer, Part};

const ID: AssignmentId = AssignmentId(11);

pub fn approach(version: u32, parts: &[Part]) -> Approach {
    Approach {
        version,
        text: "I **add** a table.".into(),
        parts: parts.to_vec(),
        state: ApproachState::Waiting,
        answers: String::new(),
        comment: String::new(),
        at: 0,
        settled_by: None,
        from_connected: Vec::new(),
    }
}

pub fn change(app: &mut App, state: AssignmentState, approach: Approach) {
    let mut assignment = assignment(ID.0, state);
    (assignment.question, assignment.approach_first) = (None, true);
    assignment.approach = Some(Box::new(approach));
    event(app, Event::AssignmentChanged { assignment });
}

/// Task 1 shows the first version of its approach, and the user looks at it.
pub fn showing(parts: &[Part]) -> App {
    let mut app = planned_work(&[NeedsInput]);
    change(&mut app, NeedsInput, approach(1, parts));
    press(&mut app, 'o');
    app
}

pub fn questions() -> [Part; 2] {
    [
        Part::new("Which one?", &["left", "right"]),
        Part::new("How many?", &["one", "two"]),
    ]
}

fn key(app: &mut App, code: KeyCode) -> Vec<Action> {
    app.update(Message::Key(code.into()))
}

fn answer(question: usize, option: usize) -> Answer {
    Answer {
        question,
        ..Answer::option(option)
    }
}

fn approved(answers: Vec<Answer>) -> [Action; 1] {
    [Action::Send(Command::ApproveApproach {
        assignment: ID,
        version: 1,
        answers,
    })]
}

#[test]
fn an_approval_asks_once_more_or_for_the_answers() {
    let mut app = showing(&[]);
    assert_eq!(app.view(), View::Approach);
    assert_eq!(press(&mut app, 'a'), []);
    assert_eq!(press(&mut app, 'y'), approved(Vec::new()));
    // It stays visible until the worker goes on.
    let mut decided = approach(1, &[]);
    decided.state = ApproachState::Approved;
    change(&mut app, Queued, decided.clone());
    assert_eq!(app.view(), View::Approach);
    change(&mut app, Running, decided);
    assert_eq!(app.view(), View::Output);
    assert!(app.views().contains(&View::Approach));

    let mut app = showing(&questions());
    press(&mut app, 'a');
    assert_eq!(app.view(), View::Approach);
    press(&mut app, '2');
    for _ in 0..2 {
        assert_eq!(key(&mut app, KeyCode::Enter), []);
    }
    let answers = vec![answer(1, 2), answer(2, 1)];
    assert_eq!(key(&mut app, KeyCode::Enter), approved(answers));
    assert!(!app.has_unsent());
}

#[test]
fn a_comment_has_the_answers_so_far_and_prevents_an_approval() {
    let mut app = showing(&questions());
    press(&mut app, 'a');
    press(&mut app, '2');
    key(&mut app, KeyCode::Esc);
    press(&mut app, 'r');
    app.update(Message::Paste("Simpler".into()));
    key(&mut app, KeyCode::Esc);
    // The answers can still change, but not be sent without the comment.
    press(&mut app, 'a');
    for _ in 0..3 {
        assert_eq!(key(&mut app, KeyCode::Enter), []);
    }
    assert_eq!(app.notice.as_deref(), Some(UNSENT));
    key(&mut app, KeyCode::Esc);

    press(&mut app, 'r');
    let comment = Command::CommentApproach {
        assignment: ID,
        version: 1,
        comment: "Simpler".into(),
        answers: vec![answer(1, 2), answer(2, 1)],
    };
    assert_eq!(key(&mut app, KeyCode::Enter), [Action::Send(comment)]);
    change(&mut app, Running, approach(1, &questions()));
    assert_eq!(app.notice, None, "nothing was lost");

    let mut app = showing(&[]);
    press(&mut app, 'r');
    assert_eq!(key(&mut app, KeyCode::Enter), [], "it is empty");
    assert!(app.notice.is_some());
    press(&mut app, 'r');
    app.update(Message::Paste("Simpler".into()));
    key(&mut app, KeyCode::Esc);
    press(&mut app, 'a');
    assert_eq!(app.confirming, None);
    assert_eq!(app.notice.as_deref(), Some(UNSENT));
}

#[test]
fn nothing_is_sent_about_an_older_version() {
    // The list, the text box and the confirmation.
    for (parts, open) in [(&questions()[..], 'a'), (&[], 'r'), (&[], 'a')] {
        let mut app = showing(parts);
        press(&mut app, open);
        app.update(Message::Paste("Simpler".into()));
        change(&mut app, NeedsInput, approach(2, parts));
        assert_eq!(app.notice.as_deref(), Some(NEWER));
        for code in [KeyCode::Char('y'), KeyCode::Enter] {
            assert_eq!(key(&mut app, code), [], "{open} {code}");
        }
    }
}

#[test]
fn f_switches_what_applies_now() {
    use ApproachSetting::{Always, Marked, Never};
    let mark = |is_wanted, by| Some(ApproachMark { is_wanted, by });
    let (you, planner) = (Author::User, Author::Planner);
    for (setting, mark, expected) in [
        (Marked, None, true),
        (Marked, mark(true, planner), false),
        (Always, None, false),
        (Always, mark(false, you), true),
        (Never, mark(true, planner), true),
        (Never, mark(true, you), false),
    ] {
        let mut app = planned(&[&[]]);
        app.plan.graph.tasks[0].approach_first = mark;
        let mut settings = STILL;
        settings.approach_first = setting;
        event(&mut app, Event::SettingsChanged { settings });
        press(&mut app, 'j');
        sized(&app, 120, 40);
        let sent = Command::SetApproachFirst {
            path: "/work/demo".into(),
            task: TaskId(1),
            is_wanted: expected,
        };
        let context = format!("{setting:?} {mark:?}");
        assert_eq!(press(&mut app, 'F'), [Action::Send(sent)], "{context}");
    }
}

#[test]
fn a_group_is_switched_off_where_it_is_on() {
    let mut app = planned(&[&[], &[]]);
    group(&mut app, &[1, 2]);
    app.plan.graph.tasks[1].approach_first = Some(ApproachMark {
        is_wanted: true,
        by: Author::Planner,
    });
    press(&mut app, 'j');
    let shown = sized(&app, 160, 40);
    assert!(
        shown.contains("yes, task 2 of its group needs it"),
        "{shown}"
    );
    let sent = Command::SetApproachFirst {
        path: "/work/demo".into(),
        task: TaskId(2),
        is_wanted: false,
    };
    assert_eq!(press(&mut app, 'F'), [Action::Send(sent)]);
}
