use crate::app::tests::{assignment, event, press, proposing, reviewed, working};
use crate::app::{App, Message, View};
use crate::layout::PaneLayout;
use crate::panes::Pane::{self, Details, Planner, Tasks};
use crate::view::tests::{click_text, planned, sized};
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

/// Four tasks as a graph that has the focus.
fn graph() -> App {
    let mut app = planned(&[&[], &[1], &[2], &[3]]);
    app.panes.focus(Details);
    sized(&app, 160, 50);
    app
}

#[test]
fn the_graph_fills_the_window_until_it_is_left() {
    let mut app = graph();
    click_text(&mut app, (160, 50), "f Fill window");
    assert_eq!((visible(&app), app.view()), (vec![Details], View::Graph));
    assert!(sized(&app, 160, 50).contains("f Show panes"));
    // Whoever closes it gets it back like this.
    press(&mut app, 'g');
    assert_eq!(visible(&app), ALL);
    press(&mut app, 'g');
    assert_eq!(visible(&app), [Details]);
    // Opening a task brings back the panes.
    key(&mut app, KeyCode::Right);
    key(&mut app, KeyCode::Enter);
    assert_eq!(visible(&app), ALL);
    assert!(app.view() != View::Graph && app.selected_id().is_some());
    // So does another pane, with a graph beside it.
    press(&mut app, 'g');
    press(&mut app, '<');
    assert_eq!((visible(&app), app.view()), (ALL.into(), View::Graph));
    for back in [KeyCode::Char('f'), KeyCode::Esc] {
        press(&mut app, '2');
        press(&mut app, 'f');
        assert_eq!(visible(&app), [Details]);
        key(&mut app, back);
        assert_eq!((visible(&app), app.view()), (ALL.into(), View::Graph));
        press(&mut app, 'g');
        press(&mut app, 'g');
        assert_eq!(visible(&app), ALL, "the user has left the full window");
    }
    key(&mut app, KeyCode::Esc);
    assert_ne!(app.view(), View::Graph);
}

#[test]
fn a_full_graph_leaves_hidden_panes_and_the_layout_alone() {
    let mut app = graph();
    press(&mut app, '>');
    let layout = app.panes.layout();
    press(&mut app, 'f');
    assert_eq!(visible(&app), [Details]);
    press(&mut app, 'f');
    assert_eq!(visible(&app), [Tasks, Details]);
    assert_eq!(app.panes.layout(), layout);
    // With one column there is nothing to hide.
    let shown = sized(&app, 50, 40);
    assert!(!shown.contains("Fill window") && !shown.contains("fill window"));
    press(&mut app, 'f');
    sized(&app, 160, 50);
    assert_eq!(visible(&app), [Tasks, Details]);
}

#[test]
fn a_wide_review_follows_a_full_graph_and_leads_back() {
    let mut app = waiting();
    let plan = planned(&[&[], &[1]]).plan;
    event(&mut app, Event::PlanChanged { plan });
    press(&mut app, 'g');
    press(&mut app, 'f');
    assert_eq!((visible(&app), app.view()), (vec![Details], View::Graph));
    press(&mut app, 'o');
    assert_eq!((visible(&app), app.view()), (vec![Details], View::Review));
    press(&mut app, 'z');
    assert_eq!((visible(&app), app.view()), (ALL.into(), View::Review));
    press(&mut app, 'z');
    press(&mut app, 'g');
    assert_eq!((visible(&app), app.view()), (vec![Details], View::Graph));
    press(&mut app, 'f');
    assert_eq!(visible(&app), ALL);
}

#[test]
fn a_proposal_can_be_decided_in_a_full_graph() {
    let mut app = proposing();
    app.show_view(View::Graph);
    app.panes.focus(Details);
    press(&mut app, 'f');
    let shown = sized(&app, 160, 50);
    assert!(
        shown.contains("a Accept") && shown.contains("NEEDS YOU"),
        "{shown}"
    );
    press(&mut app, 'a');
    assert!(app.confirming.is_some());
}
