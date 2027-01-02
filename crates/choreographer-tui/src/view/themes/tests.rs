use crate::app::tests::{opened, planned_work, press};
use crate::app::{Action, App, Message};
use crate::theme::{self, Color, Mode, Theme};
use crate::view::draw;
use crate::view::tests::{button, click_at, screens, sized};
use choreographer_core::assignment::AssignmentState;
use choreographer_core::project::ProjectState;
use choreographer_core::theme::ThemeSetting;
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
        for theme in theme::built_in() {
            app.themes.keep(theme);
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
    for theme in theme::built_in() {
        app.themes.keep(theme);
        let (_, colors) = frames(&app);
        let plain = theme.color(theme::BUTTON);
        let pointed = colors[(column, row)].bg;
        let brightness = |color| theme::tests::contrast(color, theme.color(theme::TEXT));
        // It moves towards the text, which is bright in a dark theme and dark in a light one.
        assert!(brightness(pointed) < brightness(plain), "{}", theme.name);
        seen.insert(pointed);
    }
    assert_eq!(seen.len(), theme::built_in().len());
}

#[test]
fn moving_shows_a_theme_and_only_enter_or_a_click_uses_it() {
    let mut app = opened(ProjectState::Active, &[]);
    app.pulse.has_shades = true;
    let of = |theme: &Theme| theme.color(theme::HEADER);
    let themes = theme::built_in();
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
        (&app.themes.used().id, app.theme_list.is_none()),
        (&themes[1].id, true)
    );
    assert_eq!(background(&app), of(&themes[1]));

    // The help has a button for it.
    press(&mut app, '?');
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
    assert_eq!(app.themes.used().name, "Nord");
    assert!(app.theme_list.is_none());
    // A click beside the list leaves it.
    press(&mut app, 'T');
    press(&mut app, 'k');
    sized(&app, SIZE.0, SIZE.1);
    click_at(&mut app, 10, 20);
    assert_eq!(background(&app), of(app.themes.used()));
    assert_eq!(app.themes.used().name, "Nord");

    app.pulse.has_shades = false;
    press(&mut app, 'T');
    assert!(sized(&app, SIZE.0, SIZE.1).contains("Themes need 24-bit colors."));
}

/// The default theme has exact colors, which are not mixed from its palette.
#[test]
fn the_default_theme_looks_as_before() {
    let app = planned_work(&[AssignmentState::NeedsInput]);
    let (names, colors) = frames(&app);
    let mut seen = 0;
    for (name, color) in names.content.iter().zip(&colors.content) {
        for (meaning, value) in [
            (theme::HEADER, 0x001d_1f30),
            (theme::PANE, 0x0017_1825),
            (theme::TITLE_FOCUSED, 0x002a_7093),
            (theme::NEEDS_YOU_ROW, 0x0043_2e20),
        ] {
            if name.bg == meaning {
                assert_eq!(color.bg, theme::picture(value));
                seen |= value;
            }
        }
    }
    assert_eq!(seen, 0x001d_1f30 | 0x0017_1825 | 0x002a_7093 | 0x0043_2e20);
}

#[test]
fn the_switch_and_own_themes_work_with_keys_and_the_mouse() {
    let mut app = opened(ProjectState::Active, &[]);
    app.pulse.has_shades = true;
    app.themes.file = "/files/themes.toml".into();
    let line = |app: &App, text: &str| {
        let shown = sized(app, SIZE.0, SIZE.1);
        let mut lines = shown.lines().enumerate();
        let found = lines.find(|(_, line)| line.contains(text));
        found.map(|(row, line)| (row as u16, line.to_owned()))
    };
    press(&mut app, 'T');
    assert!(line(&app, "[ ]  a Follow light and dark").is_some());
    assert!(line(&app, "Your own themes: /files/themes.toml").is_some());
    app.own_themes(Ok(
        "[mine]\nname = \"My \\u001bNord\"\nbased_on = \"nord\"".into()
    ));
    assert!(line(&app, "Your own themes").is_none());

    let actions = app.update(Message::Key(KeyCode::Char('a').into()));
    assert_eq!(actions, [Action::AskBackground]);
    assert!(line(&app, "[x]  a Follow light and dark").is_some());
    assert!(line(&app, "The terminal does not tell").is_some());
    assert!(
        line(&app, "Choreographer  ")
            .unwrap()
            .1
            .contains("\u{2713} dark")
    );
    let (_, latte) = line(&app, "Catppuccin Latte").unwrap();
    assert!(latte.contains("light") && !latte.contains('\u{2713}'));

    let (row, mine) = line(&app, "My Nord").unwrap();
    assert!(mine.contains("yours"), "{mine}");
    click_at(&mut app, 100, row);
    assert_eq!(
        (app.themes.used().id.as_str(), &app.notice),
        ("mine", &None)
    );
    // A light one waits until the terminal is light.
    press(&mut app, 'T');
    let (row, _) = line(&app, "Gruvbox light").unwrap();
    click_at(&mut app, 100, row);
    assert_eq!(app.themes.used().id, "mine");
    assert!(app.notice.as_ref().unwrap().contains("terminal is light"));
    app.background(true);
    assert_eq!(app.themes.used().id, "gruvbox-light");

    // A changed file shows at once, and the list stays at its theme.
    app.background(false);
    press(&mut app, 'T');
    app.own_themes(Ok(
        "[a]\nbased_on = \"nord\"\n[mine]\nbased_on = \"dracula\"".into(),
    ));
    assert_eq!(app.shown_theme().id, "mine");
    let dracula = theme::built_in().iter().find(|one| one.id == "dracula");
    assert_eq!(background(&app), dracula.unwrap().color(theme::HEADER));
    // In a small window, the list scrolls to its last row, and the switch stays.
    let small = sized(&app, 60, 12);
    assert!(
        small.contains("mine") && small.contains("Follow light"),
        "{small}"
    );
    app.own_themes(Ok("[mine]\nblu = \"\"".into()));
    assert!(
        app.notice
            .as_ref()
            .unwrap()
            .starts_with("themes.toml: \"mine\" ")
    );
    app.own_themes(Ok(String::new()));
    assert_eq!(
        (app.notice.clone(), app.shown_theme().id.as_str()),
        (None, "choreographer")
    );

    let (column, _, row) = button(&app, SIZE, " a Follow light and dark ");
    click_at(&mut app, column, row);
    assert!(!app.themes.choice().follows && app.theme_list.is_some());
}

#[test]
fn the_list_has_the_line_that_keeps_a_theme() {
    let mut app = opened(ProjectState::Active, &[]);
    press(&mut app, 'T');
    let shown = sized(&app, SIZE.0, SIZE.1);
    assert!(!shown.contains("until you quit") && !shown.contains(" y  copy "));
    assert_eq!(press(&mut app, 'y'), []);
    press(&mut app, 'j');
    let line = "theme = \"catppuccin-latte\"";
    let shown = sized(&app, SIZE.0, SIZE.1);
    for text in ["until you quit", "line to config.toml for all", line] {
        assert!(shown.contains(text), "{text}\n{shown}");
    }
    let (column, _, row) = button(&app, SIZE, " y copy ");
    assert_eq!(click_at(&mut app, column, row), [Action::Copy(line.into())]);
    let shown = sized(&app, 80, 24);
    assert!(shown.contains("above the first [table]"), "{shown}");

    // The screen shows only a part of this one.
    press(&mut app, 'a');
    let both = "theme = { light = \"catppuccin-latte\", dark = \"choreographer\" }";
    assert!(sized(&app, SIZE.0, SIZE.1).contains(&both[..40]));
    assert_eq!(press(&mut app, 'y'), [Action::Copy(both.into())]);
    // The themes need the room more than the explanation.
    press(&mut app, 'k');
    let small = sized(&app, 80, 18);
    assert!(!small.contains("until you quit"), "{small}");
    assert!(small.contains(&both[..40]), "{small}");

    // It would be the second one in the same file.
    app.set_themes(None, Some(ThemeSetting::One("nord".into())));
    assert!(sized(&app, SIZE.0, SIZE.1).contains("replace the theme in"));
}
