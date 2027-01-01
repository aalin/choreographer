use super::*;
use crate::app::Message;
use crate::app::tests::{STILL, event, opened, press};
use crate::theme::{self, Color, INVERSE, PANE, PANE_FOCUSED, TEXT};
use crate::view::tests::{at, button, cells, click_at};
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::{ClientSettings, Event};
use ratatui::crossterm::event::MouseEventKind;
use std::time::Instant;

const SIZE: (u16, u16) = (140, 40);
/// A free place in each pane.
const TASKS: (u16, u16) = (3, 34);
const DETAILS: (u16, u16) = (70, 34);
const PLANNER: (u16, u16) = (137, 25);

fn app() -> App {
    let mut app = opened(ProjectState::Active, &[]);
    app.pulse.has_shades = true;
    app.update(Message::Key(KeyCode::Char('1').into()));
    app
}

fn backgrounds(app: &App) -> [Color; 3] {
    let cells = cells(app, SIZE.0, SIZE.1);
    [TASKS, DETAILS, PLANNER].map(|(x, y)| cells[usize::from(y)][usize::from(x)].bg)
}

fn dimmed(part: f32) -> Color {
    theme::dim(TEXT, PANE, part).1
}

fn set(app: &mut App, focus_mode: bool) {
    let settings = ClientSettings {
        focus_mode,
        ..STILL
    };
    event(app, Event::SettingsChanged { settings });
}

#[test]
fn inactive_panes_are_dimmed_and_the_one_under_the_mouse_less() {
    let mut app = app();
    assert_eq!(backgrounds(&app), [PANE_FOCUSED, PANE, PANE]);
    press(&mut app, 'Z');
    let (less, more) = (dimmed(UNDER_MOUSE), dimmed(INACTIVE));
    assert_eq!(backgrounds(&app), [PANE_FOCUSED, more, more]);

    assert!(app.point(PLANNER.into()), "another pane is under the mouse");
    assert_eq!(backgrounds(&app), [PANE_FOCUSED, more, less]);
    assert!(!app.point((PLANNER.0, PLANNER.1 + 1).into()));
    press(&mut app, '2');
    assert_eq!(backgrounds(&app), [more, PANE_FOCUSED, less]);

    // A form has the focus, whatever pane had it before.
    press(&mut app, '1');
    press(&mut app, 'm');
    app.update(at(DETAILS, MouseEventKind::Moved));
    assert!(app.form.is_some());
    assert_eq!(app.active_pane(), Pane::Planner);
    let [tasks, details, _] = backgrounds(&app);
    assert_eq!([tasks, details], [more, less]);
}

#[test]
fn a_single_pane_is_never_dimmed() {
    let mut app = app();
    let small = |app: &App| cells(app, 50, 30);
    let before = small(&app);
    app.focus_mode.is_on = true;
    assert!(before == small(&app));
}

#[test]
fn the_key_and_the_button_win_until_the_setting_changes() {
    let mut app = app();
    set(&mut app, true);
    assert!(app.focus_mode.is_on());
    press(&mut app, 'Z');
    set(&mut app, true);
    assert!(!app.focus_mode.is_on(), "another setting has changed");

    for (text, is_on) in [(" Z Focus ", true), ("Focus ", false)] {
        cells(&app, SIZE.0, SIZE.1);
        let (x, y) = match is_on {
            true => {
                let (first, _, row) = button(&app, SIZE, text);
                (first, row)
            }
            false => {
                let hits = app.hits.borrow();
                let places = (0..SIZE.0).map(|x| (x, 0..SIZE.1));
                let mut places = places.flat_map(|(x, rows)| rows.map(move |y| (x, y)));
                let target = Some(crate::mouse::Target::Key(KEY.into()));
                places
                    .find(|place| hits.target((*place).into()) == target)
                    .unwrap()
            }
        };
        click_at(&mut app, x, y);
        assert_eq!(app.focus_mode.is_on(), is_on);
    }
    set(&mut app, false);
    set(&mut app, true);
    assert!(app.focus_mode.is_on());
}

#[test]
fn the_change_is_smooth_and_asks_for_no_frames_afterwards() {
    let mut app = app();
    app.animations = Animations::new(true);
    app.pulse.is_away = true;
    let start = Instant::now();
    let after = |app: &App, time| {
        app.animations.set_time(start + Duration::from_millis(time));
        let color = backgrounds(app)[1];
        (color, app.animations.idle(start).is_some())
    };
    assert_eq!(after(&app, 0), (PANE, false));
    press(&mut app, 'Z');
    assert_eq!(after(&app, 0), (PANE, true));
    let (color, moves) = after(&app, 40);
    assert!(moves && ![PANE, dimmed(INACTIVE)].contains(&color));
    assert_eq!(after(&app, 150), (dimmed(INACTIVE), false));
}

#[test]
fn a_strong_color_still_has_its_dark_text() {
    let (text, background) = theme::dim(INVERSE, theme::ACCENT, INACTIVE);
    assert_eq!(text, INVERSE);
    assert_ne!(background, theme::ACCENT);
}
