use super::*;
use crate::app::tests::{assignment, choose, event, press, respond, working};
use crate::app::{Message, View};
use crate::review::outline::tests::change;
use crate::view::tests::{click_text, sized};
use choreographer_core::assignment::{AssignmentState, FileVersions, Review};
use choreographer_core::protocol::{Event, Reply};
use choreographer_core::so_far::SoFar;
use ratatui::crossterm::event::KeyCode;

const ID: AssignmentId = AssignmentId(1);
const SIZE: (u16, u16) = (120, 40);

/// Two files, and between them many lines that did not change.
fn changes() -> (String, Vec<FileVersions>) {
    let method = "+use a;\n impl App {\n     fn load() {\n+        1\n     }\n     fn save() {\n+        2\n     }\n }";
    let (first, one) = change("src/a.rs", method);
    let (second, _) = change("notes.md", " a\n-b");
    (first + &second, vec![one])
}

fn review(commit: &str) -> Review {
    Review {
        assignment: ID,
        commit: commit.into(),
        checks: Vec::new(),
        diff: changes().0,
        was_reviewed: false,
    }
}

/// A review that is just open, and what it asks for.
fn opened() -> (App, Vec<Action>) {
    let mut app = working(vec![assignment(1, AssignmentState::InReview)]);
    choose(&mut app, ID);
    let actions = respond(&mut app, 9, Reply::Review(Box::new(review("abc"))));
    press(&mut app, '2');
    (app, actions)
}

fn arrive(app: &mut App, commit: &str) {
    let versions = Versions {
        assignment: ID,
        commit: commit.into(),
        files: changes().1,
        left_out: Vec::new(),
    };
    for action in respond(app, 10, Reply::Versions(Box::new(versions))) {
        let Action::FindFunctions {
            assignment,
            commit,
            diff,
            files,
        } = action
        else {
            panic!("{action:?}");
        };
        let outline = Outline::new(&diff, &files);
        app.update(Message::Functions {
            assignment,
            commit,
            outline,
        });
    }
}

/// The open list with functions.
fn listing() -> App {
    let (mut app, _) = opened();
    arrive(&mut app, "abc");
    press(&mut app, 'f');
    app
}

fn key(app: &mut App, code: KeyCode) {
    app.update(Message::Key(code.into()));
}

fn cursor(app: &App) -> &str {
    let reviewing = app.diff().unwrap();
    reviewing.rows[reviewing.cursor].text.trim()
}

#[test]
fn the_list_jumps_to_files_and_functions() {
    let (mut app, actions) = opened();
    let asks = Action::Send(Command::ReadVersions {
        assignment: ID,
        commit: "abc".into(),
        files: vec!["src/a.rs".into()],
    });
    assert_eq!(actions, [asks]);

    // The files are there at once, and nothing moves away when the functions follow.
    press(&mut app, 'f');
    key(&mut app, KeyCode::Down);
    let shown = sized(&app, SIZE.0, SIZE.1);
    assert!(shown.contains("\u{25b8}notes.md"), "{shown}");
    assert!(!shown.contains("App::load"), "{shown}");
    arrive(&mut app, "abc");
    let shown = sized(&app, SIZE.0, SIZE.1);
    assert!(shown.contains("\u{25b8}notes.md"), "{shown}");
    assert!(shown.contains("  ~ App::load"), "{shown}");
    key(&mut app, KeyCode::Up);
    key(&mut app, KeyCode::Enter);
    assert_eq!((cursor(&app), app.files.is_none()), ("2", true));
    let shown = sized(&app, SIZE.0, SIZE.1);
    assert!(shown.contains("src/a.rs  App::save"), "{shown}");

    // It opens where the cursor is, and esc changes nothing.
    press(&mut app, 'f');
    let shown = sized(&app, SIZE.0, SIZE.1);
    assert!(shown.contains("\u{25b8}  ~ App::save"), "{shown}");
    key(&mut app, KeyCode::PageUp);
    key(&mut app, KeyCode::Esc);
    assert_eq!((cursor(&app), app.files.is_none()), ("2", true));

    click_text(&mut app, SIZE, "f files");
    click_text(&mut app, SIZE, "~ App::load");
    assert_eq!((cursor(&app), app.files.is_none()), ("1", true));
    press(&mut app, 'f');
    click_text(&mut app, SIZE, "2 files, 3");
    assert_eq!((cursor(&app), app.files.is_none()), ("1", true));
}

#[test]
fn comments_stay_and_are_counted() {
    let (mut app, _) = opened();
    press(&mut app, ']');
    press(&mut app, 'c');
    app.update(Message::Paste("Why?".into()));
    key(&mut app, KeyCode::Enter);
    arrive(&mut app, "abc");
    press(&mut app, 'f');
    let shown = sized(&app, SIZE.0, SIZE.1);
    assert!(shown.contains("1 comment "), "{shown}");
    key(&mut app, KeyCode::End);
    key(&mut app, KeyCode::Enter);
    assert_eq!(cursor(&app), "notes.md");
    assert_eq!(app.diff().unwrap().comments.len(), 1);
}

#[test]
fn an_answer_about_an_older_version_is_ignored() {
    let (mut app, _) = opened();
    arrive(&mut app, "older");
    app.update(Message::Functions {
        assignment: ID,
        commit: "older".into(),
        outline: Outline::new(&changes().0, &changes().1),
    });
    assert_eq!(app.diff().unwrap().entries().len(), 2);
}

#[test]
fn unfinished_work_has_a_list_of_its_files() {
    let mut app = working(vec![assignment(1, AssignmentState::Running)]);
    choose(&mut app, ID);
    press(&mut app, 'v');
    assert_eq!(app.view(), View::SoFar);
    let arrived = |diff: String| Event::SoFar {
        assignment: ID,
        changes: Ok(Box::new(SoFar {
            diff,
            ..SoFar::default()
        })),
    };
    event(&mut app, arrived(changes().0));
    press(&mut app, 'f');
    key(&mut app, KeyCode::Down);
    // The chosen file stays the same while others come before it.
    let (more, _) = change("another.rs", "+a");
    event(&mut app, arrived(more + &changes().0));
    let shown = sized(&app, SIZE.0, SIZE.1);
    assert!(shown.contains("\u{25b8}notes.md"), "{shown}");
    key(&mut app, KeyCode::Enter);
    assert_eq!(cursor(&app), "notes.md");
}

#[test]
fn the_list_fits_into_small_screens_and_its_keys_are_buttons() {
    let mut app = listing();
    for (width, height) in [(200, 60), (80, 24), (50, 14), (20, 5), (3, 2)] {
        sized(&app, width, height);
    }
    click_text(&mut app, SIZE, "enter go to it");
    assert!(app.files.is_none());
}
