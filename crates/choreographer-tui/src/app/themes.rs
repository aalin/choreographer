//! Choosing a color theme. The whole screen shows the current one of the list at once.

use super::{Action, App, Pressed, PressedOn};
use crate::mouse::{Area, Target};
use crate::theme::{self, Theme};
use choreographer_client::themes::{self, Missing, Palette};
use choreographer_core::text;
use choreographer_core::theme::ThemeSetting;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Position;
use serde::Deserialize;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

/// The list while it is open.
#[derive(Debug)]
pub struct ThemeList {
    pub row: usize,
    since: Instant,
}

/// Which theme is used, or which two. They are named by their IDs.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Choice {
    /// The only one if the theme does not follow the terminal.
    pub theme: String,
    /// The background of the terminal decides between the next two.
    #[serde(default)]
    pub follows: bool,
    /// Without following, these are what the user had before.
    #[serde(default)]
    pub light: Option<String>,
    #[serde(default)]
    pub dark: Option<String>,
}

impl Default for Choice {
    fn default() -> Self {
        ThemeSetting::One(theme::built_in()[0].id.clone()).into()
    }
}

impl From<ThemeSetting> for Choice {
    fn from(setting: ThemeSetting) -> Self {
        match setting {
            ThemeSetting::One(theme) => Self {
                theme,
                follows: false,
                light: None,
                dark: None,
            },
            ThemeSetting::Both { light, dark } => Self {
                theme: dark.clone(),
                follows: true,
                light: Some(light),
                dark: Some(dark),
            },
        }
    }
}

impl Choice {
    /// What a settings file needs for it.
    pub fn setting(&self) -> ThemeSetting {
        let id = |id: &Option<String>| id.as_ref().unwrap_or(&self.theme).clone();
        match self.follows {
            true => ThemeSetting::Both {
                light: id(&self.light),
                dark: id(&self.dark),
            },
            false => ThemeSetting::One(self.theme.clone()),
        }
    }

    /// The ID of the theme for this background, which can be unknown.
    fn on(&self, is_light: Option<bool>) -> &str {
        let fitting = match is_light {
            Some(true) => &self.light,
            _ => &self.dark,
        };
        let fitting = fitting.as_ref().filter(|_| self.follows);
        fitting.unwrap_or(&self.theme)
    }

    /// Chooses a theme. Returns whether it is used at once.
    fn keep(&mut self, theme: &Theme, is_light: Option<bool>) -> bool {
        if self.follows {
            let place = match theme.is_light {
                true => &mut self.light,
                false => &mut self.dark,
            };
            *place = Some(theme.id.clone());
            if theme.is_light != is_light.unwrap_or(false) {
                return false;
            }
        }
        self.theme = theme.id.clone();
        true
    }
}

/// All themes that there are, and which one is used.
#[derive(Debug, Default)]
pub struct Themes {
    own: Vec<Arc<Theme>>,
    /// The file that defines them.
    pub file: PathBuf,
    /// What is wrong in the file, as a text for the user.
    pub mistake: Option<String>,
    /// The settings of the project and of all projects.
    project: Option<ThemeSetting>,
    global: Option<ThemeSetting>,
    /// What the settings decide.
    settled: Choice,
    /// What the user tries out instead. It is kept nowhere.
    tried: Option<Choice>,
    /// The names in the settings that do not exist, and what the user was told about them.
    missing: Vec<Missing>,
    told: Option<String>,
    /// Whether the background of the terminal is light, if the terminal has said it.
    pub is_light: Option<bool>,
}

impl Themes {
    /// The built-in themes, and then those of the user.
    pub fn list(&self) -> impl Iterator<Item = &Arc<Theme>> {
        theme::built_in().iter().chain(&self.own)
    }

    pub fn has_own(&self) -> bool {
        !self.own.is_empty()
    }

    fn own_palettes(&self) -> Vec<Palette> {
        self.own.iter().map(|own| (***own).clone()).collect()
    }

    /// The row of a theme in the list.
    fn row(&self, id: &str) -> Option<usize> {
        self.list().position(|theme| theme.id == id)
    }

    pub fn choice(&self) -> &Choice {
        self.tried.as_ref().unwrap_or(&self.settled)
    }

    /// The theme for the background of the terminal. What the user tries out can be gone, and then
    /// the settings count.
    pub fn used(&self) -> &Arc<Theme> {
        let find = |choice: &Choice| {
            let id = choice.on(self.is_light);
            self.list().find(|theme| theme.id == id)
        };
        let found = find(self.choice()).or_else(|| find(&self.settled));
        found.unwrap_or(&theme::built_in()[0])
    }

    /// Uses a theme until the TUI ends or the settings change. Returns whether it is used at once.
    pub fn keep(&mut self, theme: &Theme) -> bool {
        let choice = self.tried.get_or_insert_with(|| self.settled.clone());
        choice.keep(theme, self.is_light)
    }

    /// Starts or stops to follow the terminal. What is used at the end stays, or becomes the one
    /// for its kind.
    pub fn switch(&mut self) {
        let used = self.used().clone();
        let mut choice = self.choice().clone();
        choice.theme = choice.on(self.is_light).to_owned();
        choice.follows = !choice.follows;
        if choice.follows {
            let (same, other) = match used.is_light {
                true => (&mut choice.light, &mut choice.dark),
                false => (&mut choice.dark, &mut choice.light),
            };
            *same = Some(choice.theme.clone());
            other.get_or_insert_with(|| used.counterpart().id.clone());
        }
        self.tried = Some(choice);
    }

    pub fn project(&self) -> Option<&ThemeSetting> {
        self.project.as_ref()
    }

    pub fn global(&self) -> Option<&ThemeSetting> {
        self.global.as_ref()
    }

    /// The line that a settings file needs for this theme, if the settings decide otherwise.
    pub fn line(&self, theme: &Theme) -> Option<String> {
        let mut choice = self.choice().clone();
        choice.keep(theme, self.is_light);
        let setting = choice.setting();
        (setting != self.settled.setting()).then(|| setting.line())
    }

    /// Where the line belongs. A second one in the same file would be a mistake.
    pub fn place(&self) -> &'static str {
        match (&self.project, &self.global) {
            (Some(_), _) => {
                "replace the theme in choreographer.toml, which counts before config.toml:"
            }
            (None, Some(_)) => {
                "replace the theme in config.toml for all projects, or add a line to \
                 choreographer.toml for this one, above the first [table]:"
            }
            (None, None) => {
                "add a line to config.toml for all projects, or to choreographer.toml for this \
                 one, above the first [table]:"
            }
        }
    }

    /// The same after the line was copied. It fits into a narrow window.
    fn place_of_copied(&self) -> &'static str {
        match (&self.project, &self.global) {
            (Some(_), _) => "Copied. Replace the theme in choreographer.toml with it",
            (None, Some(_)) => {
                "Copied. Replace the one in config.toml, or put it on top of choreographer.toml"
            }
            (None, None) => {
                "Copied. Add it to config.toml or choreographer.toml, above the first [table]"
            }
        }
    }
}

impl App {
    /// The theme for the next frame.
    pub fn shown_theme(&self) -> &Arc<Theme> {
        let list = self.theme_list.as_ref();
        let current = list.and_then(|list| self.themes.list().nth(list.row));
        current.unwrap_or_else(|| self.themes.used())
    }

    /// Takes the settings of the project and of all projects. A change ends what the user tries out.
    pub fn set_themes(&mut self, project: Option<ThemeSetting>, global: Option<ThemeSetting>) {
        let themes = &mut self.themes;
        if (&themes.project, &themes.global) != (&project, &global) {
            (themes.project, themes.global) = (project, global);
            themes.tried = None;
            self.settle_theme();
        }
    }

    /// Finds out what the settings decide, and names what does not exist once.
    fn settle_theme(&mut self) {
        let themes = &mut self.themes;
        let (project, global) = (themes.project.as_ref(), themes.global.as_ref());
        let (setting, missing) = themes::choose(project, global, &themes.own_palettes());
        themes.settled = setting.into();
        if missing == themes.missing {
            return;
        }
        let before = std::mem::replace(&mut themes.missing, missing);
        let new = themes.missing.iter().filter(|one| !before.contains(one));
        let new = new.map(|one| {
            let name = text::clean(&one.name).replace(['\n', '\t'], " ");
            format!("{}: there is no theme \"{name}\"", one.file)
        });
        let new = new.collect::<Vec<_>>().join(". ");
        let told = themes.told.replace(new.clone());
        if self.notice.is_some() && self.notice == told {
            self.notice = None;
        }
        if !new.is_empty() {
            self.also_tell(new);
        }
    }

    /// Says something at a time when the user may not have read the last notice.
    pub fn also_tell(&mut self, text: String) {
        self.notice = Some(match self.notice.take() {
            Some(before) => format!("{before}. {text}"),
            None => text,
        });
    }

    /// Takes the file with the themes of the user, which is new or has changed.
    pub fn own_themes(&mut self, file: io::Result<String>) {
        let shown = self.shown_theme().id.clone();
        let mistakes = match file {
            Ok(text) => {
                themes::read(&text, &self.themes.own_palettes()).map(|(palettes, mistakes)| {
                    let own = palettes.into_iter().map(|own| Arc::new(Theme::new(own)));
                    self.themes.own = own.collect();
                    mistakes
                })
            }
            Err(error) => Err(error.to_string()),
        };
        let mistakes = mistakes.unwrap_or_else(|mistake| vec![mistake]);
        let mistake = mistakes.first().map(|first| {
            let file = self.themes.file.file_name().unwrap_or_default().display();
            let more = match mistakes.len() - 1 {
                0 => String::new(),
                1 => ". There is 1 more mistake".into(),
                more => format!(". There are {more} more mistakes"),
            };
            format!("{file}: {first}{more}")
        });
        let before = std::mem::replace(&mut self.themes.mistake, mistake.clone());
        if mistake.is_some() || (before.is_some() && self.notice == before) {
            self.notice = mistake;
        }
        self.settle_theme();
        if let Some(list) = &mut self.theme_list {
            let row = self.themes.row(&shown);
            list.row = row.unwrap_or_else(|| self.themes.row(&self.themes.used().id).unwrap_or(0));
            // The rows below the mouse can be others now.
            self.pressed = None;
        }
    }

    pub(super) fn open_themes(&mut self) {
        self.theme_list = Some(ThemeList {
            row: self.themes.row(&self.themes.used().id).unwrap_or(0),
            since: Instant::now(),
        });
    }

    /// Uses the theme of the current row.
    fn keep_theme(&mut self) {
        let theme = self.shown_theme().clone();
        if !self.themes.keep(&theme) {
            let kind = if theme.is_light { "light" } else { "dark" };
            self.notice = Some(format!(
                "{} is used when the background of the terminal is {kind}",
                theme.name
            ));
        }
        self.close_themes();
    }

    fn switch_themes(&mut self) {
        self.themes.switch();
        // The screen shows what the switch does.
        let row = self.themes.row(&self.themes.used().id);
        if let Some(list) = &mut self.theme_list {
            list.row = row.unwrap_or(0);
        }
    }

    /// Copies the line that keeps the current row, also if the screen shows only a part of it.
    fn copy_theme(&mut self) -> Vec<Action> {
        let Some(line) = self.themes.line(self.shown_theme()) else {
            return Vec::new();
        };
        let actions = self.copy(&line);
        self.copied = Some(self.themes.place_of_copied().into());
        actions
    }

    /// The terminal has said whether its background is light.
    pub fn background(&mut self, is_light: bool) {
        self.themes.is_light = Some(is_light);
    }

    fn close_themes(&mut self) {
        self.theme_list = None;
        self.choices.appear();
    }

    fn move_theme(&mut self, step: isize) {
        let last = self.themes.list().count() - 1;
        if let Some(list) = &mut self.theme_list {
            list.row = list.row.saturating_add_signed(step).min(last);
        }
    }

    pub(super) fn theme_key(&mut self, key: KeyEvent) -> Vec<Action> {
        match key.code {
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                return vec![Action::Quit];
            }
            KeyCode::Esc | KeyCode::Char('T') => self.close_themes(),
            KeyCode::Enter => self.keep_theme(),
            KeyCode::Char('a') => self.switch_themes(),
            KeyCode::Char('y') => return self.copy_theme(),
            KeyCode::Down | KeyCode::Char('j') => self.move_theme(1),
            KeyCode::Up | KeyCode::Char('k') => self.move_theme(-1),
            KeyCode::Home | KeyCode::PageUp => self.move_theme(isize::MIN),
            KeyCode::End | KeyCode::PageDown => self.move_theme(isize::MAX),
            _ => {}
        }
        Vec::new()
    }

    pub(super) fn theme_mouse(&mut self, mouse: MouseEvent) -> Vec<Action> {
        let position = Position::new(mouse.column, mouse.row);
        let area = self.hits.borrow().area(position);
        let target = self.hits.borrow().target(position);
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.dragged = position;
                // The second click of a double click on the button that opened the list.
                let mut list = self.theme_list.iter();
                let is_new = list.any(|list| list.since.elapsed() < self.caution);
                self.pressed = (!is_new).then_some(Pressed {
                    position,
                    area,
                    on: PressedOn::Target(target),
                });
            }
            MouseEventKind::Up(MouseButton::Left) => {
                // The key can have come while the mouse held something else.
                self.panes.release();
                self.selects_text = false;
                let pressed = self.pressed.take();
                let Some(pressed) = pressed.filter(|pressed| pressed.position == position) else {
                    return Vec::new();
                };
                match (pressed.on, target) {
                    (PressedOn::Target(before), now) if before != now => {}
                    (_, Some(Target::Theme(row))) => {
                        if let Some(list) = &mut self.theme_list {
                            list.row = row;
                        }
                        self.keep_theme();
                    }
                    (_, Some(Target::Key(key))) => return self.theme_key(key),
                    _ if pressed.area != Some(Area::Themes) => self.close_themes(),
                    _ => {}
                }
            }
            MouseEventKind::ScrollDown => self.move_theme(1),
            MouseEventKind::ScrollUp => self.move_theme(-1),
            _ => {}
        }
        Vec::new()
    }
}

/// A path as people write it, with `~` for their home directory.
pub fn short(path: &Path) -> String {
    let home = std::env::home_dir().filter(|home| !home.as_os_str().is_empty());
    let inside = home.and_then(|home| path.strip_prefix(home).ok().map(Path::to_owned));
    match inside {
        Some(inside) => format!("~/{}", inside.display()),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Message;
    use crate::app::tests::{STILL, event, opened, project as project_of};
    use choreographer_core::project::{Project, ProjectState};
    use choreographer_core::protocol::{ClientSettings, Event, ServerMessage};

    fn theme(id: &str) -> &'static Theme {
        let mut themes = theme::built_in().iter();
        themes.find(|theme| theme.id == id).unwrap()
    }

    #[test]
    fn the_background_of_the_terminal_decides_if_the_switch_is_on() {
        let mut themes = Themes {
            is_light: Some(true),
            ..Themes::default()
        };
        assert!(themes.keep(theme("gruvbox-dark")));
        assert_eq!(themes.used().id, "gruvbox-dark", "the switch is off");
        themes.switch();
        for (is_light, used) in [
            (None, "gruvbox-dark"),
            (Some(true), "gruvbox-light"),
            (Some(false), "gruvbox-dark"),
        ] {
            themes.is_light = is_light;
            assert_eq!(themes.used().id, used, "{is_light:?}");
        }
        assert!(themes.keep(theme("nord")));
        assert!(!themes.keep(theme("solarized-light")));
        assert_eq!(themes.used().id, "nord");
        themes.is_light = Some(true);
        assert_eq!(themes.used().id, "solarized-light");
        // What is seen stays, and the other one is still known the next time.
        themes.switch();
        themes.is_light = Some(false);
        assert_eq!(themes.used().id, "solarized-light");
        themes.switch();
        assert_eq!(themes.used().id, "nord");
    }

    #[test]
    fn what_is_tried_out_ends_with_a_changed_setting() {
        let mut app = opened(ProjectState::Active, &[]);
        let one = |id: &str| Some(ThemeSetting::One(id.into()));
        let set = |app: &mut App, project: Option<ThemeSetting>, global| {
            let settings = ClientSettings {
                theme: global,
                ..STILL
            };
            let project = Project {
                theme: project,
                ..project_of(ProjectState::Active)
            };
            event(app, Event::ProjectChanged { project });
            event(app, Event::SettingsChanged { settings });
            app.themes.used().id.clone()
        };
        assert_eq!(set(&mut app, None, one("nord")), "nord");
        assert_eq!(app.themes.line(theme("nord")), None);
        app.themes.keep(theme("dracula"));
        assert_eq!(set(&mut app, None, one("nord")), "dracula", "no change");
        assert_eq!(set(&mut app, one("rose-pine"), one("nord")), "rose-pine");
        app.themes.keep(theme("dracula"));
        assert_eq!(set(&mut app, None, one("nord")), "nord");

        // A name that does not exist is said once, and used as soon as it exists.
        assert_eq!(set(&mut app, one("mi\u{1b}ne"), one("nord")), "nord");
        assert_eq!(set(&mut app, one("mine"), one("nord")), "nord");
        let notice = app.notice.take().unwrap();
        assert_eq!(notice, "choreographer.toml: there is no theme \"mine\"");
        set(&mut app, one("mine"), one("dracula"));
        assert_eq!(app.notice, None);
        app.own_themes(Ok("[mine]\nbased_on = \"nord\"".into()));
        assert_eq!((&*app.themes.used().id, &app.notice), ("mine", &None));
        app.own_themes(Ok("[mine".into()));
        assert_eq!(app.themes.used().id, "mine", "it stays as it was");
        app.own_themes(Ok(String::new()));
        assert_eq!(app.themes.used().id, "dracula");
        assert!(app.notice.is_some(), "it has existed since the last time");
    }

    #[test]
    fn the_terminal_is_asked_when_a_setting_follows_it() {
        let mut app = opened(ProjectState::Active, &[]);
        let theme = Some(ThemeSetting::Both {
            light: "gruvbox-light".into(),
            dark: "nord".into(),
        });
        let settings = ClientSettings { theme, ..STILL };
        let event = Box::new(Event::SettingsChanged { settings });
        let actions = app.update(Message::Server(ServerMessage::Event(event)));
        assert_eq!(actions, [Action::AskBackground]);
        for (is_light, used) in [(true, "gruvbox-light"), (false, "nord")] {
            app.background(is_light);
            assert_eq!(app.themes.used().id, used);
        }
    }
}
