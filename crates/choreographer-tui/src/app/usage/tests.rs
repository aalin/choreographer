use super::*;
use crate::app::Message;
use crate::app::tests::{NOW, assignment, event, press, project, respond};
use crate::usage::tests::{run, spending};
use crate::view::tests::sized;
use choreographer_core::assignment::AssignmentState;
use choreographer_core::graph::{Milestone, MilestoneId};
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::{Event, Reply};
use choreographer_core::usage::{Cost, RunKind, RunUsage, TokenRun};

const DAY: i64 = 86_400_000;

/// An app with four tasks, of which two are in a milestone.
fn planned() -> App {
    let mut app = crate::board::tests::planned(&[&[], &[], &[], &[]]);
    let mut plan = app.plan.clone();
    for (id, title) in [(1, "Checkout"), (2, "Accounts")] {
        plan.graph.milestones.push(Milestone {
            id: MilestoneId(id),
            title: title.into(),
            goal: String::new(),
        });
    }
    for (task, milestone) in [(0, 1), (1, 1), (2, 2)] {
        plan.graph.tasks[task].milestone = Some(MilestoneId(milestone));
    }
    event(&mut app, Event::PlanChanged { plan });
    app
}

fn is_request(actions: &[Action]) -> bool {
    let path = "/work/demo".into();
    *actions == [Action::Send(Command::ReadUsage { path })]
}

/// The daemon answers the request that was just sent.
fn answer(app: &mut App, runs: Vec<TokenRun>) {
    app.spent.requested(Some(50));
    let reply = Reply::Usage(Box::new(spending(runs)));
    assert_eq!(respond(app, 50, reply), []);
}

/// The view with these runs, over all time.
pub fn showing(runs: Vec<TokenRun>) -> App {
    let mut app = planned();
    assert!(is_request(&press(&mut app, 'u')));
    answer(&mut app, runs);
    press(&mut app, 'a');
    app
}

pub fn sample() -> App {
    showing(vec![
        run(&[2], NOW - 40 * DAY, [90_000, 20_000, 2_000_000]),
        run(&[0], NOW - 3 * DAY, [1_200_000, 200_000, 30_000_000]),
        run(&[1], NOW - 2 * DAY, [300_000, 26_000, 9_000_000]),
        run(&[1], NOW - DAY, [100_000, 16_000, 4_000_000]),
        run(&[3], NOW, [150_000, 30_000, 5_000_000]),
        run(&[1, 3], NOW, [120_000, 9_000, 1_000_000]),
        run(&[4], NOW, [80_000, 9_000, 1_000_000]),
    ])
}

fn key(app: &mut App, code: KeyCode) {
    app.update(Message::Key(code.into()));
}

fn of(tasks: &[i64]) -> Of {
    Of::Tasks(tasks.iter().copied().map(TaskId).collect())
}

#[test]
fn the_numbers_are_read_again_when_a_run_has_ended() {
    let mut app = planned();
    assert!(is_request(&press(&mut app, 'u')));
    assert!(app.spent.numbers.is_none());
    let ended = |app: &mut App, cost| {
        let mut assignment = assignment(7, AssignmentState::Running);
        assignment.runs.push(RunUsage {
            kind: RunKind::Work,
            cost,
            model: None,
            started_at: None,
            ended_at: None,
        });
        let event = Event::AssignmentChanged { assignment };
        app.update(Message::Server(
            choreographer_core::protocol::ServerMessage::Event(Box::new(event)),
        ))
    };
    // There is only one request at a time.
    assert!(ended(&mut app, Cost::Unknown).is_empty());
    app.spent.requested(Some(50));
    let reply = Reply::Usage(Box::new(spending(Vec::new())));
    assert!(is_request(&respond(&mut app, 50, reply)));
    answer(&mut app, Vec::new());
    assert!(ended(&mut app, Cost::Unknown).is_empty(), "nothing new");

    // A turn of the planner has ended.
    let turn = |app: &mut App, planning| {
        let mut project = project(ProjectState::Active);
        project.planning = planning;
        let event = Event::ProjectChanged { project };
        app.update(Message::Server(
            choreographer_core::protocol::ServerMessage::Event(Box::new(event)),
        ))
    };
    assert!(turn(&mut app, true).is_empty());
    assert!(is_request(&turn(&mut app, false)));
    app.spent.requested(Some(51));
    let message = "disk full".to_owned();
    respond(&mut app, 51, Reply::Error { message });
    assert_eq!(app.spent.problem.as_deref(), Some("disk full"));
    // Nobody looks at it.
    press(&mut app, 'u');
    assert!(turn(&mut app, true).is_empty());
    assert!(turn(&mut app, false).is_empty());
}

#[test]
fn keys_lead_to_milestones_tasks_and_runs_and_back() {
    let mut app = sample();
    press(&mut app, 'j');
    assert_eq!(app.spent.selected, Some(Of::Planner));
    press(&mut app, 's');
    press(&mut app, 'j');
    press(&mut app, 'j');
    let checkout = Of::Milestone(Some(MilestoneId(1)));
    assert_eq!(app.spent.selected.as_ref(), Some(&checkout));
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.spent.within.as_ref(), Some(&checkout));
    let rows = app.used_rows(&app.used());
    let tasks: Vec<_> = rows.into_iter().map(|row| row.of).collect();
    assert_eq!(tasks, [of(&[1]), of(&[2])]);
    press(&mut app, 'j');
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.spent.details, Some(of(&[1])));
    key(&mut app, KeyCode::Esc);
    key(&mut app, KeyCode::Esc);
    assert_eq!((&app.spent.within, &app.spent.details), (&None, &None));
    assert_eq!(app.spent.selected, Some(checkout));

    // The switches stay when the view is closed.
    press(&mut app, 'g');
    key(&mut app, KeyCode::Esc);
    assert!(!app.spent.is_open());
    press(&mut app, 'u');
    assert_eq!(
        (app.spent.by, app.spent.shape),
        (By::Milestones, Shape::Map)
    );

    // The map has the same way, and the details lead to the task.
    press(&mut app, 's');
    sized(&app, 120, 40);
    app.spent.selected = Some(of(&[1]));
    key(&mut app, KeyCode::Left);
    assert_eq!(app.spent.selected, Some(Of::Planner));
    key(&mut app, KeyCode::Right);
    assert_ne!(app.spent.selected, Some(Of::Planner));
    app.spent.selected = Some(of(&[1]));
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.spent.details, Some(of(&[1])));
    key(&mut app, KeyCode::Enter);
    assert!(!app.covers_panes());
    assert_eq!(app.selected_id(), Some(TaskId(1)));
}

#[test]
fn periods_and_columns_are_chosen_by_key() {
    let mut app = sample();
    let runs = |app: &App| app.used().len();
    assert_eq!(runs(&app), 7);
    press(&mut app, 'w');
    assert_eq!(runs(&app), 6);
    press(&mut app, 'd');
    assert_eq!(runs(&app), 3);
    sized(&app, 120, 40);
    press(&mut app, '[');
    assert_eq!(app.spent.column, Some(23));
    press(&mut app, ']');
    assert_eq!(app.spent.column, None);
    press(&mut app, ']');
    assert_eq!(app.spent.column, Some(0));
    press(&mut app, 'w');
    assert_eq!(app.spent.column, None);
    // The board and the view replace each other.
    press(&mut app, 'b');
    assert!(app.board.is_open() && !app.spent.is_open());
    press(&mut app, 'u');
    assert!(!app.board.is_open() && app.spent.is_open());
}
