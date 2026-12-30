use super::*;
use crate::app::ideas::tests::ideas;
use crate::app::tests::{planned_work, press, reviewed};
use crate::app::usage::tests::sample;
use crate::app::{Message, View};
use crate::panes::Pane;
use crate::view::tests::{button, click_at, sized};
use choreographer_core::assignment::AssignmentState::{Failed, InReview, Running};

const SIZE: (u16, u16) = (120, 40);
const LOW: (u16, u16) = (80, 24);

fn key(app: &mut App, code: KeyCode) -> Vec<Action> {
    app.update(Message::Key(code.into()))
}

/// The review of finished work, with the focus on it.
fn review() -> App {
    let mut app = reviewed(planned_work(&[InReview]), 11);
    app.panes.focus(Pane::Details);
    sized(&app, SIZE.0, SIZE.1);
    assert_eq!(app.view(), View::Review);
    app
}

fn opened_with(mut app: App, keys: &str) -> App {
    keys.chars().for_each(|key| drop(press(&mut app, key)));
    app
}

#[test]
fn the_first_key_shows_the_current_place_and_the_second_one_everything() {
    let tasks = || opened_with(planned_work(&[Running]), "1");
    type Case = (&'static str, fn() -> App, &'static str);
    let places: [Case; 5] = [
        ("Review", review, "comment on the line of a file"),
        (
            "Tasks",
            || opened_with(planned_work(&[Running]), "1"),
            "select a task",
        ),
        (
            "Board",
            || opened_with(planned_work(&[Running]), "b"),
            "close the board",
        ),
        ("Usage", sample, "show a map instead of the list"),
        ("Ideas", || opened_with(ideas(), "i"), "begin a new idea"),
    ];
    for (name, open, text) in places {
        for keys in [1, 2] {
            let mut app = open();
            sized(&app, SIZE.0, SIZE.1);
            press(&mut app, '?');
            let shown = sized(&app, SIZE.0, SIZE.1);
            assert!(shown.contains(&format!("Keys: {name} ")), "{shown}");
            assert!(shown.contains(text), "{shown}");
            // Nothing has to be scrolled.
            assert!(!shown.contains("page up/down scroll"), "{shown}");
            if keys == 2 {
                press(&mut app, '?');
                assert!(sized(&app, SIZE.0, SIZE.1).contains("How it works"));
            }
            key(&mut app, KeyCode::Esc);
            assert_eq!(app.help, Help::Closed);
            let shown = sized(&app, SIZE.0, SIZE.1);
            assert!(!shown.contains("Keys: ") && !shown.contains("How it works"));
        }
    }
    let mut app = tasks();
    (0..3).for_each(|_| drop(press(&mut app, '?')));
    assert_eq!(app.help, Help::Closed);
}

#[test]
fn a_key_in_the_box_never_decides() {
    for state in [InReview, Failed, Running] {
        for pressed in ['a', 'r', 'x', 'c', 'H', 'p', 'S', 'q', 'o', 'm'] {
            let mut app = reviewed(planned_work(&[state]), 11);
            sized(&app, SIZE.0, SIZE.1);
            press(&mut app, '?');
            assert_eq!(press(&mut app, pressed), [], "{pressed}");
            assert_eq!((&app.form, &app.confirming), (&None, &None));
            assert_eq!(app.help, Help::Closed);
        }
    }
    let mut app = review();
    press(&mut app, '?');
    press(&mut app, 'b');
    assert!(app.board.is_open() && !app.help.is_open());
}

#[test]
fn the_box_can_be_used_with_the_mouse() {
    for size in [SIZE, LOW] {
        let mut app = review();
        sized(&app, size.0, size.1);
        press(&mut app, '?');
        let (column, _, row) = button(&app, size, " ? All keys ");
        click_at(&mut app, column, row);
        assert_eq!(app.help, Help::Complete, "{size:?}");
        app.help = Help::Short;
        let (column, _, row) = button(&app, size, " esc Close ");
        click_at(&mut app, column, row);
        assert_eq!(app.help, Help::Closed, "{size:?}");

        // A click beside it only closes it, also on a button.
        let (column, _, row) = button(&app, size, " q leave ");
        press(&mut app, '?');
        sized(&app, size.0, size.1);
        assert_eq!(click_at(&mut app, 0, row), []);
        assert_eq!(app.help, Help::Closed, "{size:?}");
        press(&mut app, '?');
        sized(&app, size.0, size.1);
        assert_eq!(click_at(&mut app, column, row), []);
        assert_eq!(app.help, Help::Closed, "{size:?}");
    }
}

#[test]
fn a_box_that_does_not_fit_scrolls() {
    let size = (80, 12);
    let mut app = review();
    sized(&app, size.0, size.1);
    press(&mut app, '?');
    assert!(!sized(&app, size.0, size.1).contains("leave. Running"));
    key(&mut app, KeyCode::PageDown);
    key(&mut app, KeyCode::PageDown);
    assert!(sized(&app, size.0, size.1).contains("leave. Running"));
    assert!(
        app.hits
            .borrow()
            .scrollbars
            .has(crate::app::scrollbars::Scrolled::Help)
    );
}
