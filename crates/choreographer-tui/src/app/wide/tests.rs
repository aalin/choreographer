use crate::app::tests::{assignment, event, press, reviewed, working};
use crate::app::{App, Message, View};
use crate::layout::PaneLayout;
use crate::panes::Pane::{self, Details, Planner, Tasks};
use crate::view::tests::{click_text, sized};
use choreographer_core::assignment::AssignmentState::{Approved, InReview};
use choreographer_core::protocol::Event;
use ratatui::crossterm::event::KeyCode;

const ALL: [Pane; 3] = Pane::ALL;

/// Two reviews of which the first is selected, with the focus on the list.
fn waiting() -> App {
    let work = vec![assignment(1, InReview), assignment(2, InReview)];
    let mut app = reviewed(reviewed(working(work), 2), 1);
    press(&mut app, '1');
    app
}

fn key(app: &mut App, code: KeyCode) {
    app.update(Message::Key(code.into()));
}

fn visible(app: &App) -> Vec<Pane> {
    let panes = ALL.into_iter();
    panes.filter(|pane| app.panes.is_visible(*pane)).collect()
}

#[test]
fn only_a_review_that_is_opened_on_purpose_gets_the_whole_width() {
    let mut app = waiting();
    for step in ['j', 'k'] {
        press(&mut app, step);
        assert_eq!((visible(&app), app.view()), (ALL.into(), View::Review));
    }
    // A text box of the review changes nothing.
    press(&mut app, 'r');
    assert_eq!(visible(&app), ALL);
    key(&mut app, KeyCode::Esc);

    press(&mut app, '>');
    key(&mut app, KeyCode::Enter);
    assert_eq!(visible(&app), [Details]);
    press(&mut app, 'r');
    assert_eq!(visible(&app), [Details]);
    key(&mut app, KeyCode::Esc);
    press(&mut app, 'b');
    press(&mut app, 'b');
    assert_eq!(visible(&app), [Details], "the board only covers it");
    key(&mut app, KeyCode::Esc);
    assert_eq!(visible(&app), [Tasks, Details], "the other one was hidden");

    // Its tab is another way, and so is the next decision.
    press(&mut app, '>');
    while app.view() != View::Review {
        press(&mut app, 'v');
    }
    assert_eq!(visible(&app), [Details]);
    let before = app.selection;
    press(&mut app, 'o');
    assert_ne!(app.selection, before);
    assert_eq!((visible(&app), app.view()), (vec![Details], View::Review));
    press(&mut app, 'v');
    assert_eq!(visible(&app), ALL);
}

#[test]
fn a_key_switches_and_each_side_can_come_back_alone() {
    let mut app = waiting();
    press(&mut app, 'z');
    assert_eq!(
        (visible(&app), app.panes.focused()),
        (vec![Details], Details)
    );
    assert!(sized(&app, 120, 40).contains("z show panes"));
    press(&mut app, 'z');
    assert_eq!(visible(&app), ALL);
    assert!(sized(&app, 120, 40).contains("z whole width"));
    click_text(&mut app, (120, 40), "z whole width");
    assert_eq!(visible(&app), [Details]);
    for (code, expected) in [
        (KeyCode::Char('m'), [Details, Planner]),
        (KeyCode::Tab, [Details, Planner]),
        (KeyCode::BackTab, [Tasks, Details]),
        (KeyCode::Char('<'), [Tasks, Details]),
    ] {
        key(&mut app, code);
        assert_eq!(visible(&app), expected, "{code}");
        if app.form.is_some() {
            key(&mut app, KeyCode::Esc);
        }
        press(&mut app, 'z');
        assert_eq!(visible(&app), [Details]);
    }
}

#[test]
fn an_approval_brings_back_the_panes_and_nothing_is_kept() {
    let mut app = waiting();
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.panes.layout(), PaneLayout::default());
    press(&mut app, 'a');
    press(&mut app, 'y');
    assert_eq!(visible(&app), [Details]);
    let id = app.work().unwrap().id.0;
    let assignment = assignment(id, Approved);
    event(&mut app, Event::AssignmentChanged { assignment });
    assert_eq!(visible(&app), ALL);
    assert_eq!(app.panes.layout(), PaneLayout::default());
}

#[test]
fn fewer_columns_hide_only_the_tasks_or_nothing() {
    let mut app = waiting();
    sized(&app, 100, 30);
    assert_eq!(visible(&app), [Tasks, Details]);
    key(&mut app, KeyCode::Enter);
    assert_eq!(visible(&app), [Details]);
    assert!(sized(&app, 100, 30).contains("z show panes"));
    key(&mut app, KeyCode::Esc);
    assert_eq!(visible(&app), [Tasks, Details]);

    let mut app = waiting();
    sized(&app, 50, 30);
    key(&mut app, KeyCode::Enter);
    assert_eq!((visible(&app), app.view()), (vec![Details], View::Review));
    let screen = sized(&app, 50, 30);
    assert!(!screen.contains("show panes") && !screen.contains("whole width"));
    press(&mut app, 'z');
    sized(&app, 120, 30);
    assert_eq!(visible(&app), ALL, "nothing has made room");
}
