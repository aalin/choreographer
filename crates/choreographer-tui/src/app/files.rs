//! The list of the changed files with their functions, to jump to one of them.

use super::{Action, App, Pressed, PressedOn};
use crate::mouse::{Area, Target};
use crate::panes::Pane;
use crate::review::Reviewing;
use crate::review::outline::{Change, Entry, Outline};
use choreographer_core::assignment::{AssignmentId, Versions};
use choreographer_core::protocol::Command;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Position;
use std::cell::Cell;
use std::time::Instant;

/// How many entries a page key moves.
const PAGE: isize = 10;
/// How many lines stay visible above a function.
const ABOVE: usize = 3;

/// The list while it is open. What is in it follows from the diff.
#[derive(Debug)]
pub struct FileList {
    /// Until the user moves, it is the entry of the cursor.
    chosen: Option<Chosen>,
    /// The first visible entry, and how many are visible. Drawing keeps the chosen one visible.
    pub top: Cell<usize>,
    pub visible: Cell<usize>,
    since: Instant,
}

/// It is found again when functions arrive, or when the changes of unfinished work grow.
#[derive(Debug)]
struct Chosen {
    /// The name of the file, if it is one.
    file: Option<String>,
    row: usize,
}

impl FileList {
    /// The number of the chosen entry.
    pub fn chosen(&self, reviewing: &Reviewing, entries: &[Entry]) -> usize {
        let Some(chosen) = &self.chosen else {
            return reviewing.entry_at(entries, reviewing.cursor);
        };
        let is_it = |entry: &Entry| match &chosen.file {
            Some(file) => entry.change == Change::File && entry.name == *file,
            None => entry.row == chosen.row,
        };
        let exact = entries.iter().position(is_it);
        exact.unwrap_or_else(|| {
            let before = entries.iter().rposition(|entry| entry.row <= chosen.row);
            before.unwrap_or(0)
        })
    }
}

impl App {
    /// Asks for the complete files when a review is visible for the first time.
    pub(super) fn ask_for_files(&mut self) -> Option<Command> {
        let assignment = self.reviewing()?.review.assignment;
        let reviewing = self.reviews.get_mut(&assignment)?;
        if std::mem::replace(&mut reviewing.has_asked, true) {
            return None;
        }
        let files = reviewing.files_with_functions();
        (!files.is_empty()).then(|| Command::ReadVersions {
            assignment,
            commit: reviewing.review.commit.clone(),
            files,
        })
    }

    pub(super) fn files_read(&mut self, versions: Versions) -> Vec<Action> {
        let reviewing = self.reviews.get(&versions.assignment);
        let same = reviewing.filter(|one| one.review.commit == versions.commit);
        let Some(reviewing) = same.filter(|_| !versions.files.is_empty()) else {
            return Vec::new();
        };
        vec![Action::FindFunctions {
            assignment: versions.assignment,
            commit: versions.commit,
            diff: reviewing.review.diff.clone(),
            files: versions.files,
        }]
    }

    pub(super) fn functions_found(&mut self, id: AssignmentId, commit: &str, outline: Outline) {
        let reviewing = self.reviews.get_mut(&id);
        if let Some(reviewing) = reviewing.filter(|one| one.review.commit == commit) {
            reviewing.set_outline(outline);
        }
    }

    pub(super) fn open_files(&mut self) {
        if self.diff().is_some_and(|diff| !diff.entries().is_empty()) {
            self.files = Some(FileList {
                chosen: None,
                top: Cell::new(0),
                visible: Cell::new(0),
                since: Instant::now(),
            });
        }
    }

    /// Closes the list when its diff is not visible any more.
    pub(super) fn check_files(&mut self) {
        let is_visible = self.shows_details() && self.diff().is_some();
        self.files.take_if(|_| !is_visible);
    }

    /// The entries with the number of the chosen one.
    fn listed_files(&self) -> Option<(Vec<Entry>, usize)> {
        let (list, reviewing) = self.files.as_ref().zip(self.diff())?;
        let entries = reviewing.entries();
        let chosen = list.chosen(reviewing, &entries);
        Some((entries, chosen))
    }

    fn choose_file(&mut self, find: impl FnOnce(usize) -> usize) {
        let Some((entries, chosen)) = self.listed_files() else {
            return;
        };
        let entry = find(chosen).min(entries.len().saturating_sub(1));
        if let Some((list, entry)) = self.files.as_mut().zip(entries.get(entry)) {
            list.chosen = Some(Chosen {
                file: (entry.change == Change::File).then(|| entry.name.clone()),
                row: entry.row,
            });
        }
    }

    fn move_file(&mut self, step: isize) {
        self.choose_file(|chosen| chosen.saturating_add_signed(step));
    }

    /// Shows an entry at the top. The chosen one stays visible, so it can change.
    pub(super) fn show_file_line(&mut self, line: usize) {
        let Some((entries, _)) = self.listed_files() else {
            return;
        };
        let Some(list) = &self.files else {
            return;
        };
        let visible = list.visible.get().max(1);
        let top = line.min(entries.len().saturating_sub(visible));
        list.top.set(top);
        self.choose_file(|chosen| chosen.clamp(top, top + visible - 1));
    }

    fn jump_to_file(&mut self, entry: Option<usize>) {
        let Some((entries, chosen)) = self.listed_files() else {
            return;
        };
        self.files = None;
        let entry = entries.get(entry.unwrap_or(chosen));
        if let Some((reviewing, entry)) = self.shown_diff().zip(entry) {
            reviewing.go_to(entry.row);
            let above = if entry.change == Change::File {
                0
            } else {
                ABOVE
            };
            reviewing.top.set(entry.row.saturating_sub(above));
            // The arrows go on from there.
            self.panes.focus(Pane::Details);
        }
    }

    pub(super) fn files_key(&mut self, key: KeyEvent) -> Vec<Action> {
        match key.code {
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                return vec![Action::Quit];
            }
            KeyCode::Esc | KeyCode::Char('f') => self.files = None,
            KeyCode::Enter => self.jump_to_file(None),
            KeyCode::Down | KeyCode::Char('j') => self.move_file(1),
            KeyCode::Up | KeyCode::Char('k') => self.move_file(-1),
            KeyCode::PageDown => self.move_file(PAGE),
            KeyCode::PageUp => self.move_file(-PAGE),
            KeyCode::Home => self.move_file(isize::MIN),
            KeyCode::End => self.move_file(isize::MAX),
            _ => {}
        }
        Vec::new()
    }

    pub(super) fn files_mouse(&mut self, mouse: MouseEvent) -> Vec<Action> {
        let position = Position::new(mouse.column, mouse.row);
        let area = self.hits.borrow().area(position);
        let target = self.hits.borrow().target(position);
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.dragged = position;
                // The second click of a double click on the button that opened the list.
                let mut list = self.files.iter();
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
                    // Functions have arrived in between, and moved what was there.
                    (PressedOn::Target(before), now) if before != now => {}
                    (_, Some(Target::File(row))) => {
                        let entries = self.listed_files().map(|(entries, _)| entries);
                        let entries = entries.unwrap_or_default();
                        let entry = entries.iter().position(|entry| entry.row == row);
                        self.jump_to_file(entry);
                    }
                    (_, Some(Target::Key(key))) => return self.files_key(key),
                    _ if pressed.area != Some(Area::Files) => self.files = None,
                    _ => {}
                }
            }
            MouseEventKind::ScrollDown => self.move_file(1),
            MouseEventKind::ScrollUp => self.move_file(-1),
            _ => {}
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests;
