use crate::animation::Animations;
use crate::app::tests::{NOW, press};
use crate::app::usage::tests::{sample, showing};
use crate::usage::Shape;
use crate::usage::tests::{costing, incomplete, run, unknown};
use crate::view::tests::{button, click_at, sized};
use choreographer_core::graph::TaskId;
use choreographer_core::spent::{By, Of, Period};
use choreographer_core::usage::{Purpose, TokenRun};
use std::time::{Duration, Instant};

fn has(shown: &str, texts: &[&str]) {
    for text in texts {
        assert!(shown.contains(text), "{text} is missing in\n{shown}");
    }
}

#[test]
fn the_first_screen_answers_how_much_on_what_and_on_which_tasks() {
    let app = sample();
    let shown = sized(&app, 120, 40);
    has(
        &shown,
        &[
            "\u{2588} 2M new context",
            "\u{2593} 310k output",
            "\u{2591} 52M cached",
            "7 runs",
            "84 steps",
            "Over time",
            "Work 40%",
            "Planning 60%",
            "Planner",
            "#1    Task 1",
            "#1, #3 Task 1; Task 3",
            "442k     2 runs        24 steps",
        ],
    );
    let shown = sized(&app, 80, 24);
    has(
        &shown,
        &[
            "2M new context",
            "Over time",
            "Planning 60%",
            "Planner",
            "442k",
        ],
    );
    assert!(
        !shown.contains("24 steps"),
        "the details have them\n{shown}"
    );
}

#[test]
fn all_kinds_fit_and_each_run_has_its_own() {
    use choreographer_core::usage::WorkReason::{Conflicts, FailedChecks, RequestedChanges};
    let work = [
        None,
        Some(Conflicts),
        Some(FailedChecks),
        Some(RequestedChanges),
    ];
    let work = work.map(|reason| TokenRun {
        reason,
        ..run(&[1], NOW, [2000, 0, 0])
    });
    let others = [Purpose::Planning, Purpose::Review, Purpose::Merge];
    let others = others.map(|purpose| TokenRun {
        purpose,
        ..run(&[1], NOW, [2000, 0, 0])
    });
    let mut app = showing(work.into_iter().chain(others).collect());
    let names = [
        "Work",
        "Conflicts",
        "Failed checks",
        "Requested changes",
        "Planning",
        "Reviews",
        "Other",
    ];
    for (width, height) in [(120, 40), (60, 30)] {
        let shown = sized(&app, width, height);
        for name in names {
            assert!(shown.contains(&format!("{name} 1")), "{name}\n{shown}");
        }
    }
    app.spent.details = Some(Of::Tasks(vec![TaskId(1)]));
    has(&sized(&app, 80, 24), &names[..4]);
}

#[test]
fn unknown_is_never_zero() {
    let shown = sized(&showing(Vec::new()), 120, 40);
    has(&shown, &["No agent has run yet"]);
    let app = showing(vec![
        incomplete(run(&[1], NOW, [5000, 0, 0])),
        unknown(run(&[2], NOW, [0, 0, 0])),
    ]);
    let shown = sized(&app, 120, 40);
    has(
        &shown,
        &[
            "\u{2265} 5k new context",
            "\u{2265} at least: 2 runs have incomplete or unknown numbers",
            "the steps of 1 run are unknown",
            "unknown      1 run",
            "? steps",
        ],
    );
    // Nothing has an answer yet.
    let mut app = crate::app::tests::opened(choreographer_core::project::ProjectState::Active, &[]);
    press(&mut app, 'u');
    has(&sized(&app, 120, 40), &["Loading the numbers"]);
}

#[test]
fn what_looks_like_a_button_reacts() {
    for size in [(120, 40), (80, 24)] {
        let press_button = |app: &mut _, text: &str| {
            let (column, _, row) = button(app, size, text);
            click_at(app, column, row);
        };
        let click_text = |app: &mut _, text: &str| {
            let shown = sized(app, size.0, size.1);
            // Each line is in quotes.
            let line = shown.lines().position(|line| line.contains(text));
            let row = line.unwrap_or_else(|| panic!("{text} is missing in\n{shown}"));
            let line = shown.lines().nth(row).unwrap();
            let column = line[..line.find(text).unwrap()].chars().count() - 1;
            click_at(app, column as u16, row as u16);
        };
        let mut app = sample();
        press(&mut app, 'u');
        press_button(&mut app, " u Usage ");
        assert!(app.spent.is_open());
        press_button(&mut app, " w 7 days ");
        assert_eq!(app.spent.period, Period::Week);
        press_button(&mut app, " c Include cached ");
        assert!(app.spent.with_cached);
        has(&sized(&app, size.0, size.1), &["Over time, with cached"]);
        press_button(&mut app, " \u{25b8}Cached included ");
        assert!(!app.spent.with_cached);
        // The name of the day is part of its column.
        click_text(&mut app, "14 ");
        has(
            &sized(&app, size.0, size.1),
            &["Thu 14 Jan: 100,000 new context"],
        );

        press_button(&mut app, " s Milestones ");
        assert_eq!(app.spent.by, By::Milestones);
        has(
            &sized(&app, size.0, size.1),
            &["1 of 2 tasks", "No milestone"],
        );
        click_text(&mut app, "Checkout");
        assert!(app.spent.within.is_some());
        press_button(&mut app, " \u{25b8}Milestones ");
        assert!(app.spent.within.is_none());

        press_button(&mut app, " g Map ");
        assert_eq!(app.spent.shape, Shape::Map);
        press_button(&mut app, " s Tasks ");
        click_text(&mut app, "#1 ");
        assert_eq!(app.spent.details, Some(Of::Tasks(vec![TaskId(1)])));
        let shown = sized(&app, size.0, size.1);
        has(&shown, &["Work", "Opus 5.6", "14 Jan 08:00", "12m", "300k"]);
        press_button(&mut app, " esc back ");
        assert!(app.spent.details.is_none());
        press_button(&mut app, " u close ");
        assert!(!app.covers_panes());
    }
}

#[test]
fn the_map_of_milestones_has_their_tasks_inside() {
    let mut app = sample();
    press(&mut app, 's');
    press(&mut app, 'g');
    let shown = sized(&app, 120, 40);
    has(
        &shown,
        &[
            "Planner",
            "Checkout  552k",
            "Accounts  180k",
            "2 others",
            "#1",
        ],
    );
    let tiles = app.spent.tiles.borrow();
    for (index, tile) in tiles.iter().enumerate() {
        for other in &tiles[index + 1..] {
            assert!(tile.area.intersection(other.area).is_empty());
        }
    }
}

#[test]
fn bars_grow_only_with_animations() {
    let mut app = sample();
    let still = sized(&app, 120, 40);
    app.animations = Animations::new(true);
    let start = Instant::now();
    let at = |app: &crate::app::App, time| {
        app.animations.set_time(start + Duration::from_millis(time));
        sized(app, 120, 40)
    };
    assert_eq!(at(&app, 0), still, "nothing has changed");
    app.spent.grow();
    let blocks = |shown: &str| shown.matches('\u{2588}').count();
    assert!(blocks(&at(&app, 0)) < blocks(&at(&app, 100)));
    assert_eq!(at(&app, 400), still);
    assert_eq!(app.animations.idle(start), None);
}

#[test]
fn dollars_replace_tokens_everywhere() {
    for size in [(120, 40), (80, 24)] {
        let mut app = showing(vec![
            costing(run(&[1], NOW, [900_000, 0, 0]), 1_250_000),
            costing(run(&[2], NOW, [1000, 0, 0]), 12_000_000),
            // Codex reports tokens, but no cost.
            run(&[3], NOW, [500_000, 0, 0]),
        ]);
        let order = |app: &crate::app::App| {
            let rows = app.used_rows(&app.used()).into_iter();
            rows.map(|row| row.of).collect::<Vec<_>>()
        };
        let tasks = |ids: [i64; 3]| ids.map(|id| Of::Tasks(vec![TaskId(id)])).to_vec();
        assert_eq!(order(&app), tasks([1, 3, 2]));
        let in_tokens = sized(&app, size.0, size.1);
        assert!(!in_tokens.contains("bill"));

        press(&mut app, '$');
        assert_eq!(order(&app), tasks([2, 1, 3]));
        let shown = sized(&app, size.0, size.1);
        has(
            &shown,
            &[
                "\u{2265} $13.25 at list prices",
                "With a subscription, this is not your bill.",
                "1 run has no known cost",
                "$20",
                "$12.00",
                "unknown",
            ],
        );
        assert!(!shown.contains("cached"), "{shown}");
        press(&mut app, 'c');
        assert!(!app.spent.with_cached);

        let (column, _, row) = button(&app, size, " $ Tokens ");
        click_at(&mut app, column, row);
        assert_eq!(sized(&app, size.0, size.1), in_tokens);
        let (column, _, row) = button(&app, size, " $ Dollars ");
        click_at(&mut app, column, row);
        assert_eq!(sized(&app, size.0, size.1), shown);

        // The runs, and then the context, which has no dollars.
        app.spent.details = Some(Of::Tasks(vec![TaskId(2)]));
        let details = sized(&app, size.0, size.1);
        has(&details, &["Cost", "$12.00"]);
        assert!(!details.contains("Output"), "{details}");
        press(&mut app, 'f');
        press(&mut app, '$');
        assert!(app.spent.in_dollars);
    }
}
