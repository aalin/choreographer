//! Going through the links of a pane with the keys: links, numbers of tasks, images, and the
//! buttons that copy code.

use super::{Action, App, PressedOn};
use crate::mouse::Area;
use crate::panes::Pane;
use crate::theme::Color;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Position;

/// The link that the user has selected.
#[derive(Debug)]
pub struct Linked {
    /// All cells of a link have the same mark.
    pub mark: Color,
    on: PressedOn,
}

impl App {
    /// The first cells of all links that the pane with the focus shows, with their marks.
    pub fn links(&self) -> Vec<(Position, Color)> {
        let pane = self.panes.focused();
        let is_inside = |area| match area {
            Some(Area::Idea | Area::Settled) => true,
            Some(Area::Question | Area::Options) if self.ideas.is_open() => true,
            _ if self.ideas.is_open() => false,
            Some(Area::Pane(one)) => one == pane,
            Some(Area::Question | Area::Options) => pane == Pane::Details,
            _ => false,
        };
        self.hits.borrow().links(is_inside)
    }

    /// What `enter` does with the selected link, as long as it is visible.
    pub fn linked_verb(&self) -> Option<&'static str> {
        Some(match self.linked.as_ref()?.on {
            PressedOn::Task(_) => "open task",
            PressedOn::Code(_) => "copy code",
            PressedOn::Image(_) => "open image",
            PressedOn::Link { .. } | PressedOn::Target(_) => "open link",
        })
    }

    /// Handles the keys for links. Returns nothing if the key does what it always does.
    pub(super) fn link_key(&mut self, key: KeyEvent) -> Option<Vec<Action>> {
        if self.covers_panes() && !self.ideas.is_open() {
            return None;
        }
        if key.code == KeyCode::Char('L') {
            self.next_link();
            return Some(Vec::new());
        }
        let linked = self.linked.take()?;
        match key.code {
            KeyCode::Enter => {
                let links = self.links();
                let place = links.iter().find(|(_, mark)| *mark == linked.mark);
                let now = place.and_then(|(position, _)| self.marked_at(*position));
                // The text can have changed since the user selected it.
                let Some(now) = now.filter(|now| *now == linked.on) else {
                    self.notice = Some("This link is not visible any more".into());
                    return Some(Vec::new());
                };
                // The next key can go on from here.
                self.linked = Some(linked);
                Some(self.follow(now))
            }
            KeyCode::Esc => Some(Vec::new()),
            _ => None,
        }
    }

    /// Selects the next link of the pane with the focus, and after the last one the first.
    fn next_link(&mut self) {
        let links = self.links();
        let current = self
            .linked
            .take()
            .and_then(|linked| links.iter().position(|(_, mark)| *mark == linked.mark));
        let next = current.map_or(0, |index| (index + 1) % links.len());
        let next = links.get(next);
        self.linked = next.and_then(|(position, mark)| {
            let on = self.marked_at(*position)?;
            Some(Linked { mark: *mark, on })
        });
        if self.linked.is_none() {
            self.notice = Some("No link is visible in this pane".into());
        }
    }
}
