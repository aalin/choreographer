//! The list of merged work that the main branch does not have yet, and bringing it there.

use super::{Action, App, Confirm, Pressed, PressedOn, Selection};
use crate::mouse::{Area, Target};
use choreographer_core::assignment::AssignmentId;
use choreographer_core::project::{MergedWork, ReadyForMain};
use choreographer_core::protocol::Command;
use choreographer_texts::tui as texts;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Position;
use std::cell::Cell;

/// How many tasks a page key moves.
const PAGE: isize = 5;

/// The list while it is open.
#[derive(Debug, Default)]
pub struct Ready {
    /// It stays the same when other work is merged.
    chosen: Option<AssignmentId>,
    /// The first visible row.
    pub top: Cell<usize>,
    /// How many rows were visible.
    pub visible: Cell<usize>,
    /// The daemon has not answered yet.
    pub is_promoting: bool,
    /// How the last promote ended, and whether the main branch has moved.
    pub result: Option<(bool, String)>,
}

impl Ready {
    /// The row of the chosen work, or the first one.
    pub fn row(&self, work: &[MergedWork]) -> usize {
        let mut rows = work.iter();
        let row = rows.position(|one| Some(one.assignment) == self.chosen);
        row.unwrap_or(0)
    }
}

/// How the main branch is called in a sentence.
pub fn main_name(ready: &ReadyForMain) -> &str {
    ready.main.as_deref().unwrap_or("the main branch")
}

pub fn selection(work: &MergedWork) -> Selection {
    work.task
        .map_or(Selection::Work(work.assignment), Selection::Task)
}

impl App {
    /// What waits for the main branch, if anything does.
    pub fn ready_for_main(&self) -> Option<&ReadyForMain> {
        self.project.as_ref()?.ready_for_main.as_deref()
    }

    pub(super) fn open_ready(&mut self) {
        if self.ready_for_main().is_some() {
            self.ready = Some(Ready::default());
        } else {
            self.notice = Some(texts::notices::NOTHING_TO_PROMOTE.into());
        }
    }

    fn close_ready(&mut self) {
        self.ready = None;
        self.choices.appear();
    }

    pub(super) fn ready_key(&mut self, key: KeyEvent) -> Vec<Action> {
        match key.code {
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                return vec![Action::Quit];
            }
            KeyCode::Esc => self.close_ready(),
            KeyCode::Char('P') => self.ask_to_promote(),
            KeyCode::Enter => {
                let work = self.ready_for_main().map_or(&[][..], |ready| &ready.work);
                let row = self.ready.as_ref().map_or(0, |list| list.row(work));
                if let Some(selection) = work.get(row).map(selection) {
                    self.go_to_ready(selection);
                }
            }
            KeyCode::Down | KeyCode::Char('j') => self.choose_ready(1),
            KeyCode::Up | KeyCode::Char('k') => self.choose_ready(-1),
            KeyCode::PageDown => self.choose_ready(PAGE),
            KeyCode::PageUp => self.choose_ready(-PAGE),
            _ => {}
        }
        Vec::new()
    }

    pub(super) fn ready_mouse(&mut self, mouse: MouseEvent) -> Vec<Action> {
        let position = Position::new(mouse.column, mouse.row);
        let area = self.hits.borrow().area(position);
        let target = self.hits.borrow().target(position);
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.dragged = position;
                let is_new = self.hits.borrow().is_new(position, self.caution);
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
                    (_, Some(Target::Show(selection))) => self.go_to_ready(selection),
                    (_, Some(Target::Key(key))) => return self.ready_key(key),
                    _ if pressed.area != Some(Area::Ready) => self.close_ready(),
                    _ => {}
                }
            }
            MouseEventKind::ScrollDown => self.choose_ready(1),
            MouseEventKind::ScrollUp => self.choose_ready(-1),
            _ => {}
        }
        Vec::new()
    }

    fn go_to_ready(&mut self, selection: Selection) {
        self.ready = None;
        self.go_to_found(selection);
    }

    fn choose_ready(&mut self, step: isize) {
        let project = self.project.as_ref();
        let ready = project.and_then(|project| project.ready_for_main.as_ref());
        let (Some(list), Some(ready)) = (&mut self.ready, ready) else {
            return;
        };
        let last = ready.work.len().saturating_sub(1);
        let row = list.row(&ready.work).saturating_add_signed(step).min(last);
        list.chosen = ready.work.get(row).map(|work| work.assignment);
    }

    /// Shows a row at the top. The chosen one stays visible.
    pub(super) fn show_ready_line(&mut self, line: usize) {
        let project = self.project.as_ref();
        let ready = project.and_then(|project| project.ready_for_main.as_ref());
        let (Some(list), Some(ready)) = (&mut self.ready, ready) else {
            return;
        };
        let visible = list.visible.get().max(1);
        let line = line.min(ready.work.len().saturating_sub(visible));
        let row = list.row(&ready.work).clamp(line, line + visible - 1);
        list.chosen = ready.work.get(row).map(|work| work.assignment);
        list.top.set(line);
    }

    /// Asks about exactly what the user sees now.
    fn ask_to_promote(&mut self) {
        let is_promoting = self.ready.as_ref().is_some_and(|list| list.is_promoting);
        if let Some(ready) = self.ready_for_main().filter(|_| !is_promoting) {
            self.confirming = Some(Confirm::Promote {
                main: main_name(ready).to_owned(),
                commits: ready.commits,
                commit: ready.commit.clone(),
            });
        }
    }

    pub(super) fn promote(&mut self, commit: String) -> Vec<Action> {
        let sent = self.send(|path| Command::Promote { path, commit });
        if let Some(list) = &mut self.ready {
            list.is_promoting = !sent.is_empty();
            list.result = None;
        }
        sent
    }

    pub(super) fn promoted(&mut self, has_moved: bool, mut text: String) {
        if has_moved {
            text += " Nothing was pushed.";
        }
        match &mut self.ready {
            Some(list) => {
                list.is_promoting = false;
                list.result = Some((has_moved, text));
            }
            // The user has closed the list in the meantime.
            None if has_moved => self.copied = Some(text),
            None => self.notice = Some(text),
        }
    }
}

#[cfg(test)]
mod tests;
