//! Choosing a color theme. The whole screen shows the current one of the list at once.

use super::{Action, App, Pressed, PressedOn};
use crate::mouse::{Area, Target};
use crate::theme::{self, Theme};
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Position;
use std::time::Instant;

/// The list while it is open.
#[derive(Debug)]
pub struct ThemeList {
    pub row: usize,
    since: Instant,
}

impl App {
    /// The theme for the next frame.
    pub fn shown_theme(&self) -> &'static Theme {
        match &self.theme_list {
            Some(list) => &theme::all()[list.row],
            None => self.theme,
        }
    }

    pub(super) fn open_themes(&mut self) {
        let mut themes = theme::all().iter();
        let row = themes.position(|theme| theme.id == self.theme.id);
        self.theme_list = Some(ThemeList {
            row: row.unwrap_or(0),
            since: Instant::now(),
        });
    }

    fn close_themes(&mut self) {
        self.theme_list = None;
        self.choices.appear();
    }

    fn move_theme(&mut self, step: isize) {
        if let Some(list) = &mut self.theme_list {
            let last = theme::all().len() - 1;
            list.row = list.row.saturating_add_signed(step).min(last);
        }
    }

    pub(super) fn theme_key(&mut self, key: KeyEvent) -> Vec<Action> {
        match key.code {
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                return vec![Action::Quit];
            }
            KeyCode::Esc | KeyCode::Char('T') => self.close_themes(),
            KeyCode::Enter => {
                self.theme = self.shown_theme();
                self.close_themes();
            }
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
                        self.theme = &theme::all()[row];
                        self.close_themes();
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
