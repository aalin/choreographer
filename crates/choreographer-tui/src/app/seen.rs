//! Which images agents opened: those of the work in the review, and those of the planner. The
//! output has its own in its entries. [`crate::view::seen`] draws them.

use super::{App, Connection, View};
use crate::panes::Pane;
use choreographer_core::activity::What;
use choreographer_core::assignment::AssignmentId;
use choreographer_core::protocol::Command;
use choreographer_core::seen::{SeenImage, SeenIn};
use std::cell::Cell;
use std::collections::BTreeMap;

#[derive(Debug, Default)]
pub struct Seen {
    /// The work whose images are known, and these, the newest first.
    work: Option<(AssignmentId, Vec<SeenImage>)>,
    /// Those of the planner, the oldest first.
    planner: Vec<SeenImage>,
    /// The review for which the daemon was asked.
    asked: Option<AssignmentId>,
    /// The daemon has to be asked for those of the planner.
    asks_planner: bool,
    /// What the requests were about, because the answers do not say it.
    requests: BTreeMap<u64, SeenIn>,
    /// The review shows all of them, and not only the first row.
    pub shows_all: bool,
    /// The last drawing has left some out, or could do so.
    pub can_fold: Cell<bool>,
}

impl Seen {
    pub fn requested(&mut self, request: Option<u64>, of: SeenIn) {
        self.requests.extend(request.map(|request| (request, of)));
    }

    /// What this answer is about, if it is one about images.
    pub(super) fn answered(&mut self, request: u64) -> Option<SeenIn> {
        self.requests.remove(&request)
    }

    pub(super) fn arrived(&mut self, of: Option<SeenIn>, images: Vec<SeenImage>) {
        match of {
            Some(SeenIn::Work { assignment }) => self.work = Some((assignment, images)),
            Some(SeenIn::Conversation { .. }) => self.planner = images,
            None => {}
        }
    }

    pub(super) fn disconnected(&mut self) {
        self.requests.clear();
    }

    /// Anything can have happened since the last connection.
    pub(super) fn ask_again(&mut self) {
        self.asked = None;
        self.asks_planner = true;
    }

    /// There are other messages in the conversation.
    pub(super) fn ask_planner(&mut self) {
        self.asks_planner = true;
    }

    pub(super) fn toggle(&mut self) {
        self.shows_all = !self.shows_all;
    }

    /// The files of the images of this work, the newest first.
    pub fn of_work(&self, work: AssignmentId) -> impl Iterator<Item = &str> {
        let known = self.work.iter().filter(move |(id, _)| *id == work);
        known.flat_map(|(_, images)| images.iter().map(|image| &*image.file))
    }

    /// The files that the planner opened after the message `id` and before the one that follows.
    /// What it opened before there was any message belongs to the first one.
    pub fn after(&self, id: i64, is_first: bool, next: Option<i64>) -> impl Iterator<Item = &str> {
        let images = self.planner.iter().filter(move |image| match image.after {
            Some(after) => after >= id && next.is_none_or(|next| after < next),
            None => is_first,
        });
        images.map(|image| &*image.file)
    }
}

impl App {
    /// The images that are needed now and are not known.
    pub(super) fn ask_for_seen(&mut self) -> Vec<Command> {
        if self.connection != Connection::Connected || self.project.is_none() {
            return Vec::new();
        }
        let mut wanted = Vec::new();
        let work = self.work().filter(|_| self.view() == View::Review);
        let work = work.map(|work| work.id);
        // A new version of the work can have new ones.
        let is_new = self.reviewing().is_none() && work != self.requested;
        if let Some(assignment) = work.filter(|_| is_new || self.seen.asked != work) {
            self.seen.asked = work;
            self.seen.shows_all = false;
            wanted.push(SeenIn::Work { assignment });
        }
        if std::mem::take(&mut self.seen.asks_planner) {
            let first = self.chat.messages.first();
            let from = first.map_or(0, |message| message.id);
            wanted.push(SeenIn::Conversation { from });
        }
        let command = |of| Command::ListSeen {
            path: self.path.clone(),
            of,
        };
        wanted.into_iter().map(command).collect()
    }

    pub(super) fn planner_saw(&mut self, image: SeenImage) {
        // The messages before the first one are dropped, and their images with them.
        let first = self.chat.messages.first().map_or(0, |message| message.id);
        let planner = &mut self.seen.planner;
        planner.retain(|known| known.after.is_none_or(|after| after >= first));
        // It can also be in an answer that was on its way.
        if !planner.contains(&image) {
            planner.push(image);
        }
    }

    /// Whether a pane has images that agents opened.
    pub fn has_seen(&self, pane: Pane) -> bool {
        match (pane, self.view()) {
            (Pane::Planner, _) => !self.seen.planner.is_empty(),
            (Pane::Details, View::Review) => {
                let shown = self.reviewing().map(|one| one.review.assignment);
                shown.is_some_and(|work| self.seen.of_work(work).next().is_some())
            }
            (Pane::Details, View::Output) => {
                let mut entries = self.output.log().entries().iter();
                entries.any(|entry| match &entry.what {
                    What::Call(call) => !call.images.is_empty(),
                    _ => false,
                })
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests;
