//! Choosing a color theme. The whole screen shows the current one of the list at once.

use super::{Action, App, Pressed, PressedOn};
use crate::mouse::{Area, Target};
use crate::theme::kept::Choice;
use crate::theme::{self, Theme, own};
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Position;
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

/// All themes that there are, and which one is used.
#[derive(Debug, Default)]
pub struct Themes {
    own: Vec<Arc<Theme>>,
    /// The file that defines them.
    pub file: PathBuf,
    /// What is wrong in the file, as a text for the user.
    pub mistake: Option<String>,
    pub choice: Choice,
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

    /// The row of a theme in the list.
    fn row(&self, id: &str) -> Option<usize> {
        self.list().position(|theme| theme.id == id)
    }

    /// The ID of the theme that the user wants now. It may be gone.
    fn chosen(&self) -> &str {
        let choice = &self.choice;
        let fitting = match self.is_light {
            Some(true) => &choice.light,
            _ => &choice.dark,
        };
        let fitting = fitting.as_ref().filter(|_| choice.follows);
        fitting.unwrap_or(&choice.theme)
    }

    /// The chosen theme, or the default if it is gone.
    pub fn used(&self) -> &Arc<Theme> {
        let mut themes = self.list();
        let found = themes.find(|theme| theme.id == self.chosen());
        found.unwrap_or(&theme::built_in()[0])
    }

    /// Chooses a theme. Returns whether it is used at once.
    pub fn keep(&mut self, theme: &Theme) -> bool {
        let choice = &mut self.choice;
        if choice.follows {
            let place = match theme.is_light {
                true => &mut choice.light,
                false => &mut choice.dark,
            };
            *place = Some(theme.id.clone());
            if theme.is_light != self.is_light.unwrap_or(false) {
                return false;
            }
        }
        choice.theme = theme.id.clone();
        true
    }

    /// Starts or stops to follow the terminal. What is used at the end stays, or becomes the one
    /// for its kind.
    pub fn switch(&mut self) {
        let used = self.used().clone();
        self.choice.theme = self.chosen().to_owned();
        let choice = &mut self.choice;
        choice.follows = !choice.follows;
        if choice.follows {
            let (same, other) = match used.is_light {
                true => (&mut choice.light, &mut choice.dark),
                false => (&mut choice.dark, &mut choice.light),
            };
            *same = Some(choice.theme.clone());
            other.get_or_insert_with(|| used.counterpart().id.clone());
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

    /// Takes the file with the themes of the user, which is new or has changed.
    pub fn own_themes(&mut self, file: io::Result<String>) {
        let shown = self.shown_theme().id.clone();
        let mistakes = match file {
            Ok(text) => own::read(&text, &self.themes.own).map(|(themes, mistakes)| {
                self.themes.own = themes;
                mistakes
            }),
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

    /// Chooses the theme of the current row.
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

    fn switch_themes(&mut self) -> Vec<Action> {
        self.themes.switch();
        // The screen shows what the switch does.
        let row = self.themes.row(&self.themes.used().id);
        if let Some(list) = &mut self.theme_list {
            list.row = row.unwrap_or(0);
        }
        // It can have changed since the start.
        let asks = self.themes.choice.follows;
        asks.then_some(Action::AskBackground).into_iter().collect()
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
            KeyCode::Char('a') => return self.switch_themes(),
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
    fn themes_have_a_counterpart_of_the_other_kind() {
        for (id, other) in [
            ("gruvbox-light", "gruvbox-dark"),
            ("solarized-dark", "solarized-light"),
            ("catppuccin-mocha", "catppuccin-latte"),
            ("catppuccin-latte", "catppuccin-mocha"),
            ("catppuccin-frappe", "catppuccin-latte"),
            ("choreographer", "catppuccin-latte"),
        ] {
            assert_eq!(theme(id).counterpart().id, other);
        }
    }
}
