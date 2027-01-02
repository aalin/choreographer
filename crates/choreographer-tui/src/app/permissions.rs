//! The window about connected agents. Here is what they may do, which the user confirms and revokes.
//! What they decided is in `settled.rs`.

use super::settled::{Decisions, Tab};
use super::{Action, App, Connection, Pressed, PressedOn};
use crate::mouse::{Area, Target};
use choreographer_core::permission::{Permission, PermissionState, Permissions};
use choreographer_core::protocol::Command;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Position;
use std::time::Instant;

pub const OPEN: KeyCode = KeyCode::Char('E');

/// The window while it is open.
#[derive(Debug)]
pub struct PermissionList {
    pub tab: Tab,
    pub decisions: Decisions,
    pub row: usize,
    /// The user has to say yes before this one is confirmed.
    pub asks: Option<Permission>,
    /// The daemon was told that the user has seen these.
    told: Vec<Permission>,
    since: Instant,
}

impl PermissionList {
    pub fn current(&self) -> Permission {
        Permission::ALL[self.row]
    }

    /// Something else is below the pointer now, so the second click of a double click does nothing.
    pub(super) fn has_new_place(&mut self) {
        self.since = Instant::now();
    }
}

impl App {
    /// Nothing if no project is known.
    pub fn permissions(&self) -> Option<&Permissions> {
        self.project.as_ref().map(|project| &project.permissions)
    }

    /// How many requests the user has not looked at yet.
    pub fn new_permissions(&self) -> usize {
        let is_connected = self.connection == Connection::Connected;
        let permissions = self.permissions().filter(|_| is_connected);
        permissions.map_or(0, |permissions| permissions.new_requests().len())
    }

    /// Opens the window where something is new. A request for a permission comes first.
    pub(super) fn open_permissions(&mut self) {
        if self.project.is_none() {
            return;
        }
        let new = self.permissions().map(Permissions::new_requests);
        let first = new.and_then(|new| new.first().copied());
        let row = Permission::ALL.iter().position(|one| Some(*one) == first);
        let has_news = row.is_none() && self.new_decisions() > 0;
        self.permission_list = Some(PermissionList {
            tab: if has_news {
                Tab::Decisions
            } else {
                Tab::Permissions
            },
            decisions: Decisions::new(),
            row: row.unwrap_or(0),
            asks: None,
            told: Vec::new(),
            since: Instant::now(),
        });
    }

    /// Ends the hint about what the open window shows. New requests can arrive meanwhile.
    pub(super) fn tell_seen_permissions(&mut self) -> Option<Command> {
        let new = self.permissions()?.new_requests();
        let list = self.permission_list.as_mut();
        let list = list.filter(|list| list.tab == Tab::Permissions)?;
        if new.is_empty() || new == list.told {
            return None;
        }
        list.told.clone_from(&new);
        Some(Command::SeePermissions {
            path: self.path.clone(),
            permissions: new,
        })
    }

    /// A question about a request that is gone must not stay.
    pub(super) fn check_permissions(&mut self) {
        let asks = self.permission_list.as_ref().and_then(|list| list.asks);
        let state = asks.and_then(|asks| Some(self.permissions()?.state(asks)));
        if state != Some(PermissionState::Requested)
            && let Some(list) = &mut self.permission_list
        {
            list.asks = None;
        }
    }

    pub(super) fn permission_key(&mut self, key: KeyEvent) -> Vec<Action> {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return vec![Action::Quit];
        }
        self.pressed = None;
        self.notice = None;
        let Some(list) = &mut self.permission_list else {
            return Vec::new();
        };
        if let Some(permission) = list.asks.take() {
            return match key.code {
                KeyCode::Char('y') => {
                    self.send(|path| Command::ConfirmPermission { path, permission })
                }
                _ => Vec::new(),
            };
        }
        match (key.code, list.tab) {
            (KeyCode::Tab | KeyCode::BackTab, Tab::Decisions) => {
                list.show(Tab::Permissions);
                return Vec::new();
            }
            (KeyCode::Tab | KeyCode::BackTab, Tab::Permissions) => {
                list.show(Tab::Decisions);
                return Vec::new();
            }
            (OPEN, _) => {
                self.permission_list = None;
                return Vec::new();
            }
            (code, Tab::Decisions) => return self.decision_key(code),
            _ => {}
        }
        match key.code {
            KeyCode::Down | KeyCode::Char('j') => self.move_permission(1),
            KeyCode::Up | KeyCode::Char('k') => self.move_permission(-1),
            KeyCode::Enter => return self.change_permission(),
            KeyCode::Esc => self.permission_list = None,
            _ => {}
        }
        Vec::new()
    }

    fn move_permission(&mut self, step: isize) {
        if let Some(list) = self.permission_list.as_mut().filter(|l| l.asks.is_none()) {
            let last = Permission::ALL.len() - 1;
            list.row = list.row.saturating_add_signed(step).min(last);
        }
    }

    /// Asks before it confirms. Revoking only takes something away, so it needs no question.
    fn change_permission(&mut self) -> Vec<Action> {
        let Some(permission) = self.permission_list.as_ref().map(PermissionList::current) else {
            return Vec::new();
        };
        let state = self.permissions().map(|known| known.state(permission));
        match state {
            Some(PermissionState::Requested) => {
                if let Some(list) = &mut self.permission_list {
                    list.asks = Some(permission);
                }
                Vec::new()
            }
            Some(PermissionState::Confirmed | PermissionState::Suspended) => {
                self.send(|path| Command::RevokePermission { path, permission })
            }
            Some(PermissionState::NotRequested | PermissionState::Unknown) | None => Vec::new(),
        }
    }

    pub(super) fn permission_mouse(&mut self, mouse: MouseEvent) -> Vec<Action> {
        let position = Position::new(mouse.column, mouse.row);
        let area = self.hits.borrow().area(position);
        let target = self.hits.borrow().target(position);
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.dragged = position;
                // The second click of a double click on what opened the window or the question.
                let mut list = self.permission_list.iter();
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
                return match (pressed.on, target) {
                    (PressedOn::Target(before), now) if before != now => Vec::new(),
                    (_, target) => self.click_permission(target, pressed.area),
                };
            }
            MouseEventKind::ScrollDown => self.wheel_permissions(area, 1),
            MouseEventKind::ScrollUp => self.wheel_permissions(area, -1),
            _ => {}
        }
        Vec::new()
    }

    fn wheel_permissions(&mut self, area: Option<Area>, step: isize) {
        let list = self.permission_list.as_ref();
        match list.map(|list| list.tab) {
            Some(Tab::Decisions) => self.wheel_decisions(area, step),
            _ => self.move_permission(step),
        }
    }

    fn click_permission(&mut self, target: Option<Target>, area: Option<Area>) -> Vec<Action> {
        if let Some(Target::Key(key)) = target {
            return self.permission_key(key);
        }
        let Some(list) = &mut self.permission_list else {
            return Vec::new();
        };
        // Everything but a yes means no.
        if list.asks.take().is_some() {
            return Vec::new();
        }
        match target {
            Some(Target::Permission(row)) => list.row = row,
            Some(Target::ChangePermission(row)) => {
                list.row = row;
                list.since = Instant::now();
                return self.change_permission();
            }
            Some(Target::Decision(_)) => self.click_decision(target),
            _ if !matches!(area, Some(Area::Permissions | Area::Decision)) => {
                self.permission_list = None;
            }
            _ => {}
        }
        Vec::new()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::app::tests::{event, opened, press, project};
    use crate::view::tests::{click, sized};
    use choreographer_core::permission::Permission::{AnswerWorkerQuestions, MessageWorkers};
    use choreographer_core::project::ProjectState;
    use choreographer_core::protocol::Event;

    pub fn asking(permissions: Permissions) -> App {
        let mut app = opened(ProjectState::Active, &[]);
        changed(&mut app, permissions);
        app
    }

    fn changed(app: &mut App, permissions: Permissions) {
        let mut project = project(ProjectState::Active);
        project.permissions = permissions;
        event(app, Event::ProjectChanged { project });
    }

    #[test]
    fn mouse_and_keys_confirm_and_revoke() {
        let path = || "/work/demo".into();
        let both = vec![AnswerWorkerQuestions, MessageWorkers];
        let mut permissions = Permissions {
            requested: both.clone(),
            ..Permissions::default()
        };
        let mut app = asking(permissions.clone());
        let shown = sized(&app, 120, 40);
        assert!(shown.contains("Connected agents ask for 2 permissions."));
        assert!(shown.contains("Nothing right now."), "it is quiet");
        let seen = Command::SeePermissions {
            path: path(),
            permissions: both.clone(),
        };
        assert_eq!(click(&mut app, " E show "), [Action::Send(seen)]);
        permissions.seen = both;
        changed(&mut app, permissions.clone());
        assert!(!sized(&app, 120, 40).contains("Connected agents ask for"));

        // Every answer but yes means no.
        let permission = AnswerWorkerQuestions;
        let confirm = [Action::Send(Command::ConfirmPermission {
            path: path(),
            permission,
        })];
        let enter = |app: &mut App| app.update(super::super::Message::Key(KeyCode::Enter.into()));
        assert_eq!(enter(&mut app), []);
        assert_eq!(press(&mut app, 'n'), []);
        assert_eq!(press(&mut app, 'y'), [], "nothing is asked any more");
        assert_eq!(enter(&mut app), []);
        assert_eq!(press(&mut app, 'y'), confirm);
        assert_eq!(click(&mut app, " Confirm "), []);
        assert_eq!(click(&mut app, " y Yes"), confirm);

        permissions.seen = vec![MessageWorkers];
        permissions.confirmed = vec![permission];
        changed(&mut app, permissions.clone());
        let revoke = [Action::Send(Command::RevokePermission {
            path: path(),
            permission,
        })];
        assert_eq!(enter(&mut app), revoke);
        assert_eq!(click(&mut app, " Revoke "), revoke);

        // With a mistake in the file, revoking is still possible.
        permissions.requested.clear();
        permissions.has_mistake = true;
        changed(&mut app, permissions);
        let shown = sized(&app, 120, 40);
        assert!(shown.contains("has a mistake") && !shown.contains(" Confirm "));
        assert_eq!(enter(&mut app), revoke);
        press(&mut app, 'E');
        assert!(app.permission_list.is_none());
    }
}
