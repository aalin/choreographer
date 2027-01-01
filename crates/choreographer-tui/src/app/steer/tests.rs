use crate::app::tests::{NOW, assignment, choose, event, planned_work, press, respond, working};
use crate::app::{Action, App, Message};
use crate::form::Purpose;
use crate::output::tests::entry;
use crate::review::Reviewing;
use crate::view::tests::{click, sized};
use choreographer_core::activity::What;
use choreographer_core::assignment::{AssignmentId, AssignmentState, WorkMessage};
use choreographer_core::graph::Author;
use choreographer_core::protocol::{Command, Event, Reply};
use ratatui::crossterm::event::KeyCode;

fn shown(app: &App) -> String {
    sized(app, 90, 24)
}

/// Writes this in the box that is open.
fn send(app: &mut App, text: &str) -> Vec<Action> {
    app.update(Message::Paste(text.into()));
    app.update(Message::Key(KeyCode::Enter.into()))
}

fn message(id: i64, text: &str) -> Action {
    Action::Send(Command::MessageWorker {
        assignment: AssignmentId(id),
        text: text.into(),
    })
}

fn becomes(app: &mut App, id: i64, state: AssignmentState) {
    let assignment = assignment(id, state);
    event(app, Event::AssignmentChanged { assignment });
}

fn told(by: Author, text: &str, is_read: bool) -> WorkMessage {
    WorkMessage {
        by,
        agent: None,
        text: text.into(),
        sent_at: NOW,
        delivered_at: is_read.then_some(NOW),
    }
}

#[test]
fn a_running_worker_gets_a_message_by_key_and_by_click() {
    let mut app = planned_work(&[AssignmentState::Running]);
    press(&mut app, 'j');
    shown(&app);
    assert_eq!(press(&mut app, 'w'), []);
    let box_ = shown(&app);
    assert!(box_.contains("Write to the worker of task 1"), "{box_}");
    assert!(box_.contains("It stops what it is doing now"), "{box_}");
    assert_eq!(send(&mut app, "One\ntwo"), [message(11, "One\ntwo")]);
    assert_eq!(click(&mut app, "write to worker"), []);
    assert_eq!(send(&mut app, "Three"), [message(11, "Three")]);
    assert_eq!(app.form, None);
}

#[test]
fn a_notice_says_what_to_do_if_there_can_be_no_message() {
    let mut app = working(vec![assignment(1, AssignmentState::InReview)]);
    assert!(!shown(&app).contains("write to worker"));
    press(&mut app, 'w');
    assert_eq!(app.form, None);
    let notice = app.notice.unwrap();
    assert!(notice.contains("Request changes in the review instead"));
}

#[test]
fn the_text_stays_if_the_work_changes_or_the_daemon_refuses_it() {
    let mut app = working(vec![
        assignment(2, AssignmentState::Running),
        assignment(1, AssignmentState::Running),
    ]);
    shown(&app);
    press(&mut app, 'w');
    app.update(Message::Paste("Use tabs".into()));
    becomes(&mut app, 1, AssignmentState::InReview);
    let notice = app.notice.clone().unwrap();
    assert!(notice.contains("Request changes"), "{notice}");
    assert_eq!(app.update(Message::Key(KeyCode::Enter.into())), []);
    app.update(Message::Key(KeyCode::Esc.into()));
    choose(&mut app, AssignmentId(2));
    assert!(!shown(&app).contains("Use tabs"), "it belongs to its work");
    choose(&mut app, AssignmentId(1));
    // It is needed for the review.
    shown(&app);
    press(&mut app, 'w');
    assert_eq!(app.form.as_ref().unwrap().text(), "Use tabs");

    becomes(&mut app, 1, AssignmentState::Running);
    let sent = app.update(Message::Key(KeyCode::Enter.into()));
    assert_eq!(sent, [message(1, "Use tabs")]);
    assert!(app.has_unsent(), "nobody knows yet whether it has arrived");
    app.message_requested(Some(7));
    let message = "the worker has just asked a question".into();
    respond(&mut app, 7, Reply::Error { message });
    assert!(app.notice.as_ref().unwrap().contains("just asked"));
    let assignment = AssignmentId(1);
    let draft = app.draft(&Purpose::Worker { assignment });
    assert_eq!(draft.unwrap().text(), "Use tabs");
    click(&mut app, " continue ");
    assert_eq!(app.form.as_ref().unwrap().text(), "Use tabs");
}

#[test]
fn a_lost_connection_keeps_only_what_has_not_arrived() {
    for has_arrived in [true, false] {
        let mut work = assignment(1, AssignmentState::Running);
        work.messages = vec![told(Author::User, "Again", true)];
        let mut app = working(vec![work.clone()]);
        shown(&app);
        press(&mut app, 'w');
        send(&mut app, "Again");
        app.message_requested(Some(7));
        app.update(Message::Disconnected);
        assert!(app.has_unsent());
        if has_arrived {
            work.messages.push(told(Author::User, "Again", false));
        }
        app.assignments = vec![work];
        app.find_lost_messages();
        assert_eq!(app.drafts.len(), usize::from(!has_arrived));
        assert_eq!(app.has_unsent(), !has_arrived);
    }
}

#[test]
fn the_output_shows_each_message_once_where_it_was_read() {
    let mut work = assignment(1, AssignmentState::Running);
    let long = format!("Long {} end", "word ".repeat(300));
    work.messages = vec![
        told(Author::User, "Before all", true),
        told(Author::Planner, "Mind the\nnames", true),
        told(Author::User, "And hurry", false),
        told(Author::User, &long, true),
        WorkMessage {
            agent: Some("Codex".into()),
            ..told(Author::Mcp, "Try the parser", true)
        },
    ];
    let mut app = working(vec![work]);
    let note = |text: &str| What::Note { text: text.into() };
    let says = |text: &str| What::Message { text: text.into() };
    let cut = format!(
        "You wrote to the worker: Long {} \u{2026} 600 characters left out \u{2026} word end",
        "word ".repeat(100).trim_end()
    );
    let entries = [
        note("The planner wrote to the worker: Mind the names"),
        note("Interrupted"),
        note("The planner wrote to the worker: Mind the names"),
        says("I mind them"),
        note(&cut),
        note("Codex, a connected agent, wrote to the worker: Try the parser"),
        note("You wrote to the worker: And hurry"),
        says("The last words"),
    ];
    let entries = (0..).zip(entries).map(|(n, what)| entry(n, what));
    app.output.set(entries.collect(), None);
    let shown = sized(&app, 120, 80);
    let place = |text: &str| {
        assert_eq!(shown.matches(text).count(), 1, "{text} in\n{shown}");
        shown.find(text).unwrap()
    };
    let places = [
        "Before all",
        "Interrupted",
        "Mind the",
        "I mind them",
        "Long word",
        "Codex, a connected agent  08:00",
        "Try the parser",
        "The last words",
        "Not read yet",
        "And hurry",
    ];
    assert!(places.map(place).is_sorted(), "{shown}");
    assert_eq!(shown.matches("Read by the worker").count(), 4);
    assert_eq!(shown.matches("Planner  08:00").count(), 1, "{shown}");
    assert!(!shown.contains("wrote to the worker"), "{shown}");
}

#[test]
fn a_comment_in_a_review_with_messages_belongs_to_its_line() {
    let mut work = assignment(1, AssignmentState::InReview);
    work.messages = vec![
        told(Author::User, "Use\n\n- tabs", true),
        told(Author::Planner, "Never read", false),
    ];
    let mut app = crate::app::tests::reviewed(working(vec![work.clone()]), 1);
    let review = app.reviews[&work.id].review.clone();
    let without = Reviewing::new(review.clone(), "Done", &[], &[]);
    let reviewing = Reviewing::new(review, "Done", &[], &work.messages);
    assert_eq!(reviewing.rows.len(), without.rows.len() + 2);
    app.reviews.insert(work.id, reviewing);
    press(&mut app, '\r');
    app.update(Message::Key(KeyCode::Enter.into()));
    let shown = sized(&app, 120, 40);
    assert!(shown.contains("Read by the worker"), "{shown}");
    assert!(!shown.contains("Never read"), "{shown}");
    assert!(shown.find("Done") < shown.find("tabs"), "{shown}");

    let reviewing = app.reviews.get_mut(&work.id).unwrap();
    let is_added = |row: &crate::review::Row| row.kind == crate::review::Kind::Added;
    let row = reviewing.rows.iter().position(is_added).unwrap();
    let (text, place) = (reviewing.rows[row].text.clone(), reviewing.place(row));
    reviewing.go_to(row);
    press(&mut app, 'c');
    send(&mut app, "Why?");
    let message = app.reviews[&work.id].message("");
    let number = place.rsplit(':').next().unwrap();
    assert!(
        message.contains(&format!("line {number}:\n> {text}\nWhy?")),
        "{message}"
    );
}
