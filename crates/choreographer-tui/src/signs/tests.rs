use super::*;
use crate::animation::Animations;
use crate::app::help::Help;
use crate::app::tests::{activity, event, planned_work, press};
use crate::theme::Mode;
use crate::view::tests::cells;
use AssignmentState::{Done, InReview, NeedsInput, Running};

const SIZE: (u16, u16) = (160, 40);

/// Work in these states, with a clock that only the test moves.
fn app(states: &[AssignmentState]) -> App {
    let mut app = planned_work(states);
    app.animations = Animations::new(true);
    app
}

/// Draws all frames of this time. Returns their number, and how many cells changed.
fn run(app: &App, start: Instant, milliseconds: u64) -> (usize, usize) {
    let end = start + Duration::from_millis(milliseconds);
    let mut before: Option<Vec<_>> = None;
    let (mut now, mut frames, mut changed) = (start, 0, 0);
    while now < end {
        app.animations.set_time(now);
        let cells = cells(app, SIZE.0, SIZE.1).concat();
        if let Some(before) = before.replace(cells.clone()) {
            changed += before.iter().zip(&cells).filter(|(a, b)| a != b).count();
        }
        frames += 1;
        now += app.animations.idle(now).unwrap_or(end - now);
    }
    (frames, changed)
}

fn signs(app: &App) -> Vec<String> {
    let cells = cells(app, SIZE.0, SIZE.1).concat();
    assert!(
        cells
            .iter()
            .all(|cell| cell.underline_color != theme::MOVING)
    );
    let symbols = cells.iter().map(|cell| cell.symbol().to_owned());
    symbols
        .filter(|one| STEPS.contains(&one.as_str()))
        .collect()
}

#[test]
fn all_signs_move_together_with_four_frames_in_a_second() {
    let start = Instant::now();
    for board in [false, true] {
        let mut app = app(&[Running, Running, Done]);
        if board {
            press(&mut app, 'b');
        }
        // Two in the line for NOW, and two in the list or on the cards.
        assert_eq!(run(&app, start, 10_000), (40, 39 * 4), "{board}");
        let mut seen = Vec::new();
        for step in 0..4 {
            app.animations.set_time(start + STEP * step);
            let signs = signs(&app);
            assert_eq!(signs.len(), 4);
            assert!(signs.iter().all(|sign| *sign == signs[0]));
            assert_eq!(Span::raw(signs[0].clone()).width(), 1);
            seen.push(signs[0].clone());
        }
        // The shape says it, so no color is necessary.
        assert_eq!(seen, STEPS);
    }
}

#[test]
fn a_sign_stands_still_if_nothing_works_or_nobody_sees_it() {
    type Change = fn(&mut App);
    let cases: [(&str, AssignmentState, Change); 9] = [
        ("a review", InReview, |_| {}),
        ("a question", NeedsInput, |_| {}),
        ("a turn", Running, |app| {
            event(
                app,
                activity(11, "Waits for its turn to run a heavy command"),
            );
        }),
        ("a benchmark of another worker", Running, |app| {
            let note = "Waits for a benchmark to end before it runs a heavy command";
            event(app, activity(11, note));
        }),
        ("another window", Running, |app| app.pulse.is_away = true),
        ("no animations", Running, |app| {
            app.animations = Animations::new(false)
        }),
        ("no daemon", Running, |app| {
            app.connection = Connection::Reconnecting
        }),
        ("the help", Running, |app| app.help = Help::Complete),
        ("done", Done, |_| {}),
    ];
    for (name, state, change) in cases {
        let mut app = app(&[state]);
        change(&mut app);
        assert_eq!(run(&app, Instant::now(), 5000), (1, 0), "{name}");
        assert_eq!(signs(&app), [""; 0], "{name}");
    }
    // It goes on when the command has its turn and something else happens.
    let mut app = app(&[Running]);
    event(
        &mut app,
        activity(11, "Waits for its turn to run a heavy command"),
    );
    event(&mut app, activity(11, "> Read: a.rs"));
    app.animations.set_time(Instant::now());
    assert_eq!(signs(&app).len(), 2);
}

#[test]
fn few_colors_change_nothing_about_a_sign() {
    let app = app(&[Running]);
    app.animations.set_time(Instant::now());
    let mut buffer = Buffer::empty(ratatui::layout::Rect::new(0, 0, SIZE.0, SIZE.1));
    buffer.content = cells(&app, SIZE.0, SIZE.1).concat();
    Mode::None.apply(&mut buffer);
    let has_sign = buffer.content.iter().any(|cell| cell.symbol() == STEPS[0]);
    assert!(has_sign);
}
