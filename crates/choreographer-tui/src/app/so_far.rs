//! Looking at the changes of unfinished work, and going on to its review.

use super::scrollbars::Scrolled;
use super::{App, Confirm, View};
use crate::panes::Pane;
use crate::review::Reviewing;
use crate::selection::Region;
use choreographer_core::assignment::{AssignmentId, AssignmentState};
use choreographer_core::protocol::Command;
use ratatui::crossterm::event::KeyCode;

/// After the review took the place of the changes so far, keys can still be meant for these. This
/// is in milliseconds.
const LED: i64 = 2000;

impl App {
    /// Tells the daemon whose changes are visible, and shows those that have arrived.
    pub(super) fn follow_changes(&mut self) -> Option<Command> {
        let is_visible = self.view() == View::SoFar && self.shows_details();
        let looks_at = self.work().map(|work| work.id).filter(|_| is_visible);
        let before = self.so_far.looks_at();
        let has_changed = self.so_far.look_at(looks_at);
        if let Some(before) = before.filter(|_| looks_at.is_none()) {
            self.lead_to_review(before);
        }
        if before.is_some() && looks_at.is_none() {
            let assignments = &self.assignments;
            let is_known = |id| {
                assignments
                    .iter()
                    .any(|a| a.id == id && !a.state.is_finished())
            };
            self.so_far.keep_seen(is_known);
        }
        // New text must not move what the user is selecting or scrolls with its bar.
        let held = self.hits.get_mut().scrollbars.held();
        if self.selecting.get_mut().dragged() != Some(Region::Details)
            && held != Some(Scrolled::Changes)
        {
            self.so_far.update();
        }
        has_changed.then_some(Command::LookAt {
            assignment: looks_at,
        })
    }

    /// The user looked at the changes of this work. If it is finished now, they see its review.
    fn lead_to_review(&mut self, id: AssignmentId) {
        let work = self.work().filter(|work| work.id == id);
        if work.is_none_or(|work| work.state != AssignmentState::InReview) {
            return;
        }
        // Later work on it begins with its output again.
        self.chosen = None;
        self.led = Some((id, (self.clock)()));
        // This would throw away what the user has not seen.
        self.confirming
            .take_if(|confirm| *confirm == Confirm::Cancel(id));
    }

    /// Whether this work was handed in just now, so that a key that decides about its review can be
    /// meant for something else. Says so.
    pub(super) fn was_led_here(&mut self) -> bool {
        let work = self.work().map(|work| work.id);
        let now = (self.clock)();
        let is_new = |(id, at): (AssignmentId, i64)| Some(id) == work && now - at < LED;
        if !self.led.is_some_and(is_new) {
            return false;
        }
        let text = "The work was finished just now, and this is its review. Press the key again";
        self.notice = Some(text.into());
        true
    }

    /// The keys that move through the files of the changes so far.
    pub(super) fn changes_key(&mut self, key: KeyCode) -> bool {
        let has_focus = self.panes.focused() == Pane::Details;
        let forward = match key {
            KeyCode::Char('f') => {
                self.open_files();
                return true;
            }
            KeyCode::Char(']') => true,
            KeyCode::Char('[') => false,
            KeyCode::Right | KeyCode::Char('l') if has_focus => true,
            KeyCode::Left | KeyCode::Char('h') if has_focus => false,
            _ => return false,
        };
        if let Some(reviewing) = self.so_far.reviewing_mut() {
            reviewing.move_to_file(forward);
        }
        true
    }

    /// The same as [`Self::shown_diff`], to read it.
    pub fn diff(&self) -> Option<&Reviewing> {
        match self.view() {
            View::SoFar => self.so_far.shown().map(|shown| &shown.reviewing),
            View::Review => self.reviewing(),
            _ => None,
        }
    }

    /// The diff that the middle pane shows, of finished or unfinished work.
    pub(super) fn shown_diff(&mut self) -> Option<&mut Reviewing> {
        if self.view() == View::SoFar {
            return self.so_far.reviewing_mut();
        }
        let work = self.work()?.id;
        self.reviews.get_mut(&work)
    }
}
