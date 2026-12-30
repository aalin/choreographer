use super::super::{Message, Selection, View};
use super::*;
use crate::app::tests::press;
use crate::mouse::Target;
use crate::view::tests::{click, planned, sized};
use ratatui::crossterm::event::KeyCode;

/// These tasks of 1 <- 2 <- 3 <- 4 are finished.
fn graph_with(finished: &[i64]) -> App {
    let mut app = planned(&[&[], &[1], &[2], &[3]]);
    finish(&mut app, finished);
    app
}

fn finish(app: &mut App, tasks: &[i64]) {
    for state in &mut app.plan.states {
        if tasks.contains(&state.task.0) {
            state.progress = Progress::Satisfied;
        }
    }
}

fn in_graph(app: &App) -> Vec<i64> {
    let nodes = app.graph_layout().nodes;
    let mut tasks: Vec<_> = nodes.iter().map(|node| node.task.0).collect();
    tasks.sort();
    tasks
}

fn select(app: &mut App, task: i64) {
    app.select(Selection::Task(TaskId(task)));
}

#[test]
fn finished_tasks_are_shown_and_hidden() {
    let mut app = graph_with(&[1, 2]);
    assert_eq!(in_graph(&app), [3, 4]);
    let layout = app.graph_layout();
    assert_eq!(layout.node(TaskId(3)).unwrap().column, 0);
    let shown = sized(&app, 120, 40);
    assert!(shown.contains("Plan, revision"), "{shown}");
    click(&mut app, "d Show 2 finished");
    assert_eq!(in_graph(&app), [1, 2, 3, 4]);
    // The choice is kept while the graph is closed.
    press(&mut app, 'g');
    assert_ne!(app.view(), View::Graph);
    press(&mut app, 'd');
    press(&mut app, 'g');
    assert_eq!(in_graph(&app), [1, 2, 3, 4]);
    click(&mut app, "d Hide finished");
    assert_eq!(in_graph(&app), [3, 4]);
    press(&mut app, 'd');
    assert_eq!(in_graph(&app), [1, 2, 3, 4]);
    // The key belongs to the pane with the focus.
    app.panes.focus(Pane::Planner);
    press(&mut app, 'd');
    assert_eq!(in_graph(&app), [1, 2, 3, 4]);
    // Without finished tasks there is nothing to switch.
    let none = graph_with(&[]);
    let shown = sized(&none, 120, 40);
    assert!(!shown.contains(" finished "), "{shown}");
}

#[test]
fn the_button_matters_more_than_the_revision() {
    // Wide enough for one pane, but not for both texts.
    let app = graph_with(&[1, 2]);
    let shown = sized(&app, 34, 30);
    assert!(shown.contains("d Show 2 finished"), "{shown}");
    assert!(!shown.contains("Plan, revision"), "{shown}");
}

#[test]
fn a_proposal_shows_the_finished_tasks_that_it_changes() {
    let mut app = graph_with(&[1, 2]);
    crate::app::tests::propose(&mut app, 7);
    let mut graph = app.plan.graph.clone();
    graph.tasks[0].title = "Another title".into();
    app.plan.proposals[0].result = Ok(graph);
    app.open_proposal = Some(app.plan.proposals[0].id);
    app.show_view(View::Graph);
    assert_eq!(in_graph(&app), [1, 3, 4]);
    let shown = sized(&app, 160, 50);
    assert!(shown.contains("1 ~ changed"), "{shown}");
    // The title of the decision does not take the place of the button.
    click(&mut app, "d Show 1 finished");
    assert_eq!(in_graph(&app), [1, 2, 3, 4]);
}

#[test]
fn a_graph_without_open_tasks_names_the_key() {
    let mut app = graph_with(&[1, 2, 3, 4]);
    press(&mut app, 'g');
    press(&mut app, 'g');
    assert_eq!(app.view(), View::Graph);
    let shown = sized(&app, 200, 40);
    let text = "All 4 tasks are finished. Press d to show them.";
    assert!(shown.contains(text), "{shown}");
    press(&mut app, 'd');
    let shown = sized(&app, 200, 40);
    assert!(!shown.contains(text) && shown.contains("Task 1"), "{shown}");
}

#[test]
fn the_selection_of_a_hidden_task_stays_until_an_arrow_moves_it() {
    let mut app = graph_with(&[1, 2]);
    press(&mut app, 'd');
    select(&mut app, 4);
    sized(&app, 100, 40);
    assert!(app.pan.get().0 > 0);
    // The graph is smaller now, and the selected task is still visible.
    press(&mut app, 'd');
    sized(&app, 100, 40);
    let target = Target::Select(Selection::Task(TaskId(4)));
    assert!(app.hits.borrow().shows(target));

    select(&mut app, 2);
    let shown = sized(&app, 120, 40);
    assert_eq!(app.selected_id(), Some(TaskId(2)));
    assert!(shown.contains("2 Task 2"), "its details stay\n{shown}");
    for key in [KeyCode::Left, KeyCode::Left, KeyCode::Up] {
        app.update(Message::Key(key.into()));
        assert_eq!(app.selected_id(), Some(TaskId(3)));
    }
}

#[test]
fn a_hidden_task_that_was_found_is_shown_in_the_details() {
    let mut app = graph_with(&[1, 2]);
    app.go_to_found(Selection::Task(TaskId(3)));
    assert_eq!(app.view(), View::Graph);
    app.go_to_found(Selection::Task(TaskId(1)));
    assert_ne!(app.view(), View::Graph);
    assert_eq!(app.selected_id(), Some(TaskId(1)));
}
