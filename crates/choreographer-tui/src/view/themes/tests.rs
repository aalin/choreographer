use crate::app::tests::{opened, planned_work, press};
use crate::app::{App, Message};
use crate::theme::{self, Color, Mode, Theme};
use crate::view::draw;
use crate::view::tests::{button, click_at, screens, sized};
use choreographer_core::assignment::AssignmentState;
use choreographer_core::project::ProjectState;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Position;
use std::collections::HashSet;

const SIZE: (u16, u16) = (120, 40);

fn key(app: &mut App, code: KeyCode) {
    app.update(Message::Key(code.into()));
}

/// A frame with the names of the colors, and the same one as the terminal gets it.
fn frames(app: &App) -> (Buffer, Buffer) {
    let mut terminal = Terminal::new(TestBackend::new(SIZE.0, SIZE.1)).unwrap();
    let names = terminal.draw(|frame| draw(frame, app)).unwrap();
    let names = names.buffer.clone();
    let mut colors = names.clone();
    Mode::Full.apply(&mut colors);
    (names, colors)
}

fn background(app: &App) -> Color {
    frames(app).1[(0, 0)].bg
}

#[test]
fn a_frame_has_only_colors_of_its_theme_and_keeps_its_marks() {
    let mut apps = screens();
    // All of them are the same kind of cells, so a few are enough.
    apps.truncate(12);
    for app in &mut apps {
        for theme in theme::all() {
            app.theme = theme;
            let (names, colors) = frames(app);
            for (name, color) in names.content.iter().zip(&colors.content) {
                assert_eq!(
                    (color.fg, color.bg),
                    (theme.color(name.fg), theme.color(name.bg))
                );
                assert!(theme::tests::is_exact(color.fg) && theme::tests::is_exact(color.bg));
                assert_eq!(color.underline_color, name.underline_color);
            }
        }
    }
}

#[test]
fn colors_are_mixed_from_the_theme() {
    let mut app = planned_work(&[AssignmentState::NeedsInput]);
    app.pulse.has_shades = true;
    let (column, _, row) = button(&app, SIZE, " b Board ");
    app.point(Position::new(column, row));
    let mut seen = HashSet::new();
    for theme in theme::all() {
        app.theme = theme;
        let (_, colors) = frames(&app);
        let plain = theme.color(theme::BUTTON);
        let pointed = colors[(column, row)].bg;
        let brightness = |color| theme::tests::contrast(color, theme.color(theme::TEXT));
        // It moves towards the text, which is bright in a dark theme and dark in a light one.
        assert!(brightness(pointed) < brightness(plain), "{}", theme.name);
        seen.insert(pointed);
    }
    assert_eq!(seen.len(), theme::all().len());
}

#[test]
fn moving_shows_a_theme_and_only_enter_or_a_click_keeps_it() {
    let mut app = opened(ProjectState::Active, &[]);
    app.pulse.has_shades = true;
    let of = |theme: &Theme| theme.color(theme::HEADER);
    let themes = theme::all();
    press(&mut app, 'T');
    assert!(sized(&app, SIZE.0, SIZE.1).contains("in use"));
    press(&mut app, 'j');
    press(&mut app, 'j');
    assert_eq!(background(&app), of(&themes[2]));
    key(&mut app, KeyCode::Esc);
    assert_eq!(background(&app), of(&themes[0]));

    press(&mut app, 'T');
    press(&mut app, 'j');
    key(&mut app, KeyCode::Enter);
    assert_eq!(
        (app.theme.id, app.theme_list.is_none()),
        (themes[1].id, true)
    );
    assert_eq!(background(&app), of(&themes[1]));

    // The help has a button for it.
    press(&mut app, '?');
    let (column, _, row) = button(&app, SIZE, " T themes ");
    click_at(&mut app, column, row);
    let shown = sized(&app, SIZE.0, SIZE.1);
    assert!(!shown.contains("24-bit"));
    let row = shown
        .lines()
        .position(|line| line.contains("Nord"))
        .unwrap();
    click_at(&mut app, 100, row as u16);
    assert_eq!((app.theme.name, app.theme_list.is_none()), ("Nord", true));
    // A click beside the list leaves it.
    press(&mut app, 'T');
    press(&mut app, 'k');
    sized(&app, SIZE.0, SIZE.1);
    click_at(&mut app, 10, 20);
    assert_eq!(background(&app), of(app.theme));
    assert_eq!(app.theme.name, "Nord");

    app.pulse.has_shades = false;
    press(&mut app, 'T');
    assert!(sized(&app, SIZE.0, SIZE.1).contains("Themes need 24-bit colors."));
}

/// The colors of the default theme before there were others.
#[test]
fn the_default_theme_looks_as_before() {
    let app = planned_work(&[AssignmentState::NeedsInput]);
    let (names, colors) = frames(&app);
    let mut seen = 0;
    for (name, color) in names.content.iter().zip(&colors.content) {
        for (meaning, value) in [
            (theme::HEADER, 0x001d_2030),
            (theme::PANE, 0x001a_1b26),
            (theme::TITLE_FOCUSED, 0x003b_579e),
            (theme::NEEDS_YOU_ROW, 0x0040_2a1c),
        ] {
            if name.bg == meaning {
                assert_eq!(color.bg, theme::picture(value));
                seen |= value;
            }
        }
    }
    assert_eq!(seen, 0x001d_2030 | 0x001a_1b26 | 0x003b_579e | 0x0040_2a1c);
}
