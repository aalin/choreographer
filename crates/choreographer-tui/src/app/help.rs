//! The help: first the keys of the current place in a box, then everything.

use super::{Action, App, Connection, Pressed, PressedOn, WHEEL, page, permissions, scroll};
use crate::mouse::{Area, Target};
use ratatui::crossterm::event::{KeyCode, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Position;

/// How much of the help is open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Help {
    #[default]
    Closed,
    /// The keys of the current place, in a box above it.
    Short,
    /// All keys, instead of everything else.
    Complete,
}

impl Help {
    pub fn is_open(self) -> bool {
        self != Self::Closed
    }
}

impl App {
    pub(super) fn open_help(&mut self) {
        // Otherwise the first `esc` would only remove what is selected below the box.
        self.selecting.get_mut().clear();
        self.show_help(Help::Short);
    }

    fn show_help(&mut self, help: Help) {
        self.help = help;
        self.help_scroll.set(0);
    }

    /// Whether the key lets a paused or stopped project go on. The complete help leaves the line
    /// with this button visible.
    pub(super) fn help_resumes(&self, key: KeyCode) -> bool {
        let is_connected = self.connection == Connection::Connected;
        key == KeyCode::Char('p')
            && self.help == Help::Complete
            && is_connected
            && !self.is_running()
    }

    /// All keys while the help is open. What does not scroll or lead elsewhere only closes it,
    /// because the user does not see what the key would be about.
    pub(super) fn help_key(&mut self, key: KeyCode) {
        match key {
            KeyCode::Down | KeyCode::Char('j') => return scroll(&self.help_scroll, 1),
            KeyCode::Up | KeyCode::Char('k') => return scroll(&self.help_scroll, -1),
            KeyCode::PageDown | KeyCode::PageUp => return scroll(&self.help_scroll, page(key)),
            KeyCode::Char('?') if self.help == Help::Short => {
                return self.show_help(Help::Complete);
            }
            _ => self.help = Help::Closed,
        }
        // The others need a project.
        let has_project = self.opening.failed.is_none();
        match key {
            KeyCode::Char('T') => self.open_themes(),
            KeyCode::Char('b') if has_project => self.open_board(),
            KeyCode::Char('u') if has_project => self.open_usage(),
            KeyCode::Char('i') if has_project => self.open_ideas(),
            KeyCode::Char('P') if has_project => self.open_ready(),
            permissions::OPEN if has_project => self.open_permissions(),
            _ => {}
        }
    }

    /// The mouse while the box is open. A click beside it closes it, and does nothing else.
    pub(super) fn help_mouse(&mut self, mouse: MouseEvent) -> Vec<Action> {
        let position = Position::new(mouse.column, mouse.row);
        let area = self.hits.borrow().area(position);
        let target = self.hits.borrow().target(position);
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.dragged = position;
                self.pressed = Some(Pressed {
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
                    (_, Some(Target::Key(key))) => return self.key(key),
                    _ if pressed.area != Some(Area::Help) => self.help = Help::Closed,
                    _ => {}
                }
            }
            MouseEventKind::ScrollDown => scroll(&self.help_scroll, WHEEL),
            MouseEventKind::ScrollUp => scroll(&self.help_scroll, -WHEEL),
            _ => {}
        }
        Vec::new()
    }

    /// Closes the box when something else gets the keys: the search, or a text box that has opened
    /// because an answer of the daemon has arrived.
    pub(super) fn check_help(&mut self) {
        if self.help == Help::Short && (self.find.is_some() || self.form.is_some()) {
            self.help = Help::Closed;
        }
    }
}

#[cfg(test)]
mod tests;
