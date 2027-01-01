use crate::app::tests::{NOW, choose, planned_work, press};
use crate::app::{App, View};
use crate::view::tests::{show_tab, sized};
use choreographer_core::assignment::{AssignmentId, AssignmentState, Outcome};
use choreographer_core::usage::{Cost, RunKind, RunUsage};
use std::time::{Duration, Instant};

const SECOND: i64 = 1_000;
const MINUTE: i64 = 60 * SECOND;
const SIZE: (u16, u16) = (120, 40);

fn run(started_at: i64, ended_at: Option<i64>) -> RunUsage {
    RunUsage {
        kind: RunKind::Work,
        cost: match ended_at {
            Some(_) => Cost::Unknown,
            None => Cost::Running,
        },
        model: None,
        started_at: Some(started_at),
        ended_at,
    }
}

/// Task 1 in this state for so long, after an agent worked on it for 24 minutes.
fn waiting(state: AssignmentState, duration: i64) -> App {
    let mut app = planned_work(&[state]);
    let (work, since) = (&mut app.assignments[0], NOW - duration);
    work.state_since = Some(since);
    work.runs = vec![run(since - 185 * MINUTE, Some(since - 161 * MINUTE))];
    app
}

#[test]
fn the_time_follows_the_state_and_goes_first_in_a_narrow_pane() {
    let mut app = waiting(AssignmentState::InReview, 185 * MINUTE);
    let screen = sized(&app, SIZE.0, SIZE.1);
    assert!(screen.contains("needs your review 3h 5m "), "{screen}");
    assert!(screen.contains("Review: InReview  3h 5m "), "{screen}");
    app.panes.focus(crate::panes::Pane::Tasks);
    for _ in 0..40 {
        press(&mut app, '-');
    }
    let screen = sized(&app, SIZE.0, SIZE.1);
    let row = screen.lines().find(|row| row.contains("needs your review"));
    assert!(
        !row.expect("the words are whole").contains("3h"),
        "{screen}"
    );

    press(&mut app, 'b');
    let screen = sized(&app, 200, 40);
    assert!(screen.contains("needs your review 3h 5m "), "{screen}");

    app.assignments[0].state_since = None;
    press(&mut app, 'b');
    let screen = sized(&app, SIZE.0, SIZE.1);
    assert!(screen.contains("needs your review  "), "{screen}");
    assert!(!screen.contains("3h") && !screen.contains("0s"), "{screen}");
}

#[test]
fn the_details_of_merged_work_say_how_long_it_took() {
    let mut app = waiting(AssignmentState::Done, 0);
    app.assignments[0].outcome = Some(Outcome::Changed);
    choose(&mut app, AssignmentId(11));
    for view in [View::Output, View::Instructions] {
        show_tab(&mut app, SIZE, view);
        while app.view() != view {
            press(&mut app, 'v');
        }
        let screen = sized(&app, SIZE.0, SIZE.1);
        for text in [
            "Started 15 Jan 04:55, merged 15 Jan 08:00",
            "3h 5m in total, agents worked 24m",
            "took 3h 5m",
        ] {
            assert!(screen.contains(text), "{text} is missing in\n{screen}");
        }
    }
    assert_eq!(app.idle(Instant::now()), None, "nothing counts up");
    press(&mut app, 'b');
    let screen = sized(&app, 200, 40);
    assert!(screen.contains("took 3h 5m"), "{screen}");
}

#[test]
fn the_screen_is_drawn_again_when_a_visible_time_changes() {
    let idle = |app: &App| {
        sized(app, SIZE.0, SIZE.1);
        app.idle(Instant::now())
    };
    let app = waiting(AssignmentState::InReview, 40 * SECOND + 300);
    assert_eq!(idle(&app), Some(Duration::from_millis(700)));
    let app = waiting(AssignmentState::InReview, 12 * MINUTE + 15 * SECOND);
    assert_eq!(idle(&app), Some(Duration::from_secs(45)));
    let app = planned_work(&[AssignmentState::InReview]);
    assert_eq!(idle(&app), None);
}
