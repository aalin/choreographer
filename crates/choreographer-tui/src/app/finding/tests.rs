use super::*;
use crate::app::Message;
use crate::app::tests::{assignment, event, press};
use crate::board::tests::{hold, planned, work};
use crate::view::tests::{click_text, sized};
use choreographer_core::assignment::{AssignmentId, AssignmentState, Fit, Misfit};
use choreographer_core::graph::TaskId;
use choreographer_core::protocol::Event;

const SIZE: (u16, u16) = (80, 24);

/// 1 is merged, 2 runs, 3 waits for a review, 4 comes next, and 5 is on hold.
fn app() -> App {
    let mut app = planned(&[&[], &[], &[], &[], &[]]);
    let mut plan = app.plan.clone();
    let titles = [
        "Colors of the board",
        "Colors of the graph",
        "Scroll the help",
        "Show the next step",
        "Größe der Spalten",
    ];
    for (task, title) in plan.graph.tasks.iter_mut().zip(titles) {
        task.title = title.into();
    }
    plan.graph.tasks[3].description = "First.\nIt uses the colors, too.".into();
    event(&mut app, Event::PlanChanged { plan });
    work(&mut app, 1, AssignmentState::Done);
    work(&mut app, 2, AssignmentState::Running);
    work(&mut app, 3, AssignmentState::InReview);
    hold(&mut app, 5, "later");
    sized(&app, SIZE.0, SIZE.1);
    app
}

fn key(app: &mut App, code: KeyCode) {
    app.update(Message::Key(code.into()));
}

fn find(app: &mut App, text: &str) -> Vec<i64> {
    press(app, '/');
    text.chars()
        .for_each(|character| drop(press(app, character)));
    results(app)
}

fn results(app: &App) -> Vec<i64> {
    let rows = app.find.as_ref().unwrap().rows.iter();
    rows.filter_map(|row| row.number).collect()
}

fn selected(app: &App) -> i64 {
    app.selected_id().map_or(0, |task| task.0)
}

#[test]
fn work_that_goes_on_comes_before_merged_work_and_states_limit_the_result() {
    for (text, expected) in [
        ("colors", &[2, 1, 4][..]),
        ("merged", &[1]),
        ("colors running", &[2]),
        ("on hold", &[5]),
        ("needs you", &[3]),
        // Its title has the word, too.
        ("next", &[4]),
        ("review", &[3]),
        ("grosse", &[5]),
    ] {
        assert_eq!(find(&mut app(), text), expected, "{text}");
    }
    for text in ["conflicts", "resolving conflicts", "working", "running"] {
        let mut app = app();
        let conflicts = Misfit::Conflicts(vec!["src/a.rs".into()]);
        *app.assignments[1].fit = Fit::Misfit(conflicts);
        assert_eq!(find(&mut app, text), [2], "{text}");
    }
    let mut app = app();
    find(&mut app, "colors");
    let shown = sized(&app, SIZE.0, SIZE.1);
    for text in ["3 found", "2 Colors of the graph", "working", "It uses the"] {
        assert!(shown.contains(text), "{text} is missing in\n{shown}");
    }
    key(&mut app, KeyCode::Esc);
    find(&mut app, "xyz");
    let shown = sized(&app, SIZE.0, SIZE.1);
    assert!(shown.contains("No task matches."), "{shown}");
}

#[test]
fn a_result_is_selected_where_the_user_is() {
    let enter = |app: &mut App| key(app, KeyCode::Enter);
    // The list and the details.
    let mut listed = app();
    find(&mut listed, "colors");
    key(&mut listed, KeyCode::Down);
    enter(&mut listed);
    assert!(listed.find.is_none() && listed.shows_details());
    assert_eq!(selected(&listed), 1);
    // The board, also in a column that was not visible.
    let mut board = app();
    press(&mut board, 'b');
    find(&mut board, "5");
    enter(&mut board);
    assert!(board.board.is_open());
    assert_eq!(selected(&board), 5);
    let shown = sized(&board, SIZE.0, SIZE.1);
    assert!(shown.contains("5 Größe"), "{shown}");
    // The graph.
    let mut graph = app();
    press(&mut graph, 'g');
    find(&mut graph, "scrol");
    sized(&graph, SIZE.0, SIZE.1);
    click_text(&mut graph, SIZE, "the help");
    assert!(graph.find.is_none());
    assert_eq!((graph.view(), selected(&graph)), (View::Graph, 3));
    let shown = Target::Select(Selection::Task(TaskId(3)));
    sized(&graph, SIZE.0, SIZE.1);
    assert!(graph.hits.borrow().shows(shown));
    // The board does not show cancelled work.
    let mut cancelled = app();
    let assignment = assignment(99, AssignmentState::Cancelled);
    event(&mut cancelled, Event::AssignmentChanged { assignment });
    press(&mut cancelled, 'b');
    find(&mut cancelled, "cancelled");
    enter(&mut cancelled);
    assert!(!cancelled.board.is_open() && cancelled.shows_details());
    assert_eq!(cancelled.selection, Some(Selection::Work(AssignmentId(99))));
}

#[test]
fn closing_changes_nothing() {
    let mut app = app();
    press(&mut app, 'j');
    press(&mut app, 'm');
    // In a text box, it is a character.
    press(&mut app, '/');
    assert!(app.find.is_none());
    let before = sized(&app, SIZE.0, SIZE.1);
    let click = |app: &mut App, text| drop(click_text(app, SIZE, text));
    for close in [
        (|app| key(app, KeyCode::Esc)) as fn(&mut App),
        // Beside the field, where the button was.
        |app| drop(click_text(app, SIZE, "/work/demo")),
    ] {
        click(&mut app, "/ find");
        press(&mut app, 'x');
        key(&mut app, KeyCode::Down);
        assert_ne!(sized(&app, SIZE.0, SIZE.1), before);
        close(&mut app);
        assert!(app.find.is_none());
        assert_eq!(sized(&app, SIZE.0, SIZE.1), before);
    }
    assert_eq!(app.form.as_ref().unwrap().text(), "/");
    // Going to a task keeps the text as a draft.
    click(&mut app, "/ find");
    key(&mut app, KeyCode::Enter);
    assert!(app.form.is_none() && app.drafts.len() == 1);
}

#[test]
fn the_chosen_result_stays_when_the_plan_changes() {
    let mut app = app();
    assert_eq!(find(&mut app, "colors"), [2, 1, 4]);
    // Merged work is less important, and a new task would come first.
    work(&mut app, 2, AssignmentState::Done);
    let mut plan = app.plan.clone();
    plan.graph.tasks[4].title = "Colors".into();
    event(&mut app, Event::PlanChanged { plan });
    assert_eq!(results(&app), [2, 1, 4, 5]);
    let chosen = |app: &App| app.find.as_ref().unwrap().chosen;
    assert_eq!(chosen(&app), Some(Selection::Task(TaskId(2))));
    // If it is gone, enter goes nowhere.
    let mut plan = app.plan.clone();
    plan.graph.tasks.remove(1);
    plan.states.remove(1);
    event(&mut app, Event::PlanChanged { plan });
    assert_eq!((results(&app), chosen(&app)), (vec![1, 4, 5], None));
    assert!(app.notice.is_some());
    key(&mut app, KeyCode::Enter);
    assert!(app.find.is_some());
}

#[test]
fn without_a_text_it_offers_what_was_seen_and_what_goes_on() {
    let mut app = app();
    assert_eq!(find(&mut app, ""), [3, 2, 4]);
    for number in ["1", "5"] {
        key(&mut app, KeyCode::Esc);
        find(&mut app, number);
        key(&mut app, KeyCode::Enter);
    }
    // The current one is 5.
    assert_eq!(find(&mut app, ""), [1, 3, 2, 4]);
}
