//! Messages to the worker of an assignment. Their text stays until the daemon has taken it.

use super::{Action, App};
use crate::form::{Form, Purpose};
use choreographer_core::assignment::{Assignment, AssignmentId, AssignmentState};
use choreographer_core::graph::Author;
use choreographer_core::protocol::Command;

/// A message that the daemon has not confirmed.
#[derive(Debug)]
struct Sent {
    assignment: AssignmentId,
    text: String,
    /// How many messages the work had at that time.
    before: usize,
    /// The number of the request, for its answer.
    request: Option<u64>,
    /// The connection ended first, so nobody knows yet whether it has arrived.
    is_lost: bool,
}

#[derive(Debug, Default)]
pub struct Steering {
    sent: Vec<Sent>,
    /// The user knows already that the text about this work cannot be sent now.
    told: Option<AssignmentId>,
}

impl Steering {
    pub fn is_empty(&self) -> bool {
        self.sent.is_empty()
    }
}

impl App {
    fn assignment(&self, id: AssignmentId) -> Option<&Assignment> {
        self.assignments.iter().find(|work| work.id == id)
    }

    /// The selected work whose worker can get a message now. The user has to see that it is
    /// selected.
    pub fn writable(&self) -> Option<AssignmentId> {
        let work = self.begun()?;
        work.may_get_message().is_ok().then_some(work.id)
    }

    /// What happens with a message to this worker, or why there cannot be one now.
    pub fn message_outlook(&self, id: AssignmentId) -> Result<&'static str, String> {
        let Some(work) = self.assignment(id) else {
            return Err("this work is not there any more. Plan a new task instead".into());
        };
        work.may_get_message()?;
        Ok(match work.state {
            _ if work.pause.is_some() => "It reads this when the work is resumed.",
            AssignmentState::Failed => "It reads this when you try the work again.",
            AssignmentState::Running => "It stops what it is doing now, reads this and goes on.",
            _ => "It reads this when its next turn begins.",
        })
    }

    /// The unsent message to the selected worker. If there cannot be one, it is a message about
    /// work that was cancelled, because nobody can select that any more.
    pub fn unsent_to_worker(&self) -> Option<&Form> {
        let work = self.work().map(|work| work.id);
        let own = work.and_then(|assignment| self.draft(&Purpose::Worker { assignment }));
        own.or_else(|| {
            let is_gone = |id| {
                let work = self.assignment(id);
                work.is_none_or(|work| work.state == AssignmentState::Cancelled)
            };
            let mut drafts = self.drafts.iter().filter(|_| self.writable().is_none());
            drafts.find(|draft| match draft.purpose {
                Purpose::Worker { assignment } => is_gone(assignment),
                _ => false,
            })
        })
    }

    /// Opens the box for a message to the selected worker, or says why there is none.
    pub(super) fn write_to_worker(&mut self) {
        // The user needs the text, also if it cannot be sent any more.
        let unsent = self.unsent_to_worker().map(|form| form.purpose.clone());
        let unsent = unsent.filter(|_| self.shows_details());
        let new = || {
            let assignment = self.writable()?;
            Some(Purpose::Worker { assignment })
        };
        if let Some(purpose) = unsent.or_else(new) {
            return self.open_form(purpose);
        }
        let why = self.begun().and_then(|work| work.may_get_message().err());
        self.notice = Some(match why {
            Some(why) => format!("You cannot write to this worker now: {why}"),
            None if self.holdable().is_some() => {
                "This task has not started, so it has no worker yet. Write to the planner instead"
                    .into()
            }
            None => "Select a task that a worker has, to write to its worker".into(),
        });
    }

    /// Says once that the text in the box cannot be sent any more, and what to do instead.
    pub(super) fn check_message_to_worker(&mut self) {
        let written = self.form.as_ref().map(|form| &form.purpose);
        let blocked = match written {
            Some(Purpose::Worker { assignment }) => {
                let why = self.message_outlook(*assignment).err();
                why.map(|why| (*assignment, why))
            }
            _ => None,
        };
        let told = blocked.as_ref().map(|(id, _)| *id);
        if let Some((_, why)) = blocked.filter(|_| told != self.steering.told) {
            self.notice = Some(not_now(&why));
        }
        self.steering.told = told;
    }

    /// Why the message cannot be sent now. It stays in its box.
    pub(super) fn message_problem(&self, id: AssignmentId) -> Option<String> {
        self.message_outlook(id).err().map(|why| not_now(&why))
    }

    pub(super) fn message_worker(&mut self, id: AssignmentId, text: String) -> Vec<Action> {
        if text.is_empty() {
            return Vec::new();
        }
        let actions = self.send(|_| Command::MessageWorker {
            assignment: id,
            text: text.clone(),
        });
        if !actions.is_empty() {
            let before = self.assignment(id).map_or(0, |work| work.messages.len());
            self.steering.sent.push(Sent {
                assignment: id,
                text,
                before,
                request: None,
                is_lost: false,
            });
        }
        actions
    }

    /// The oldest message without a request got this one, or could not be written to the daemon.
    pub fn message_requested(&mut self, request: Option<u64>) {
        let mut sent = self.steering.sent.iter_mut();
        let waits = |sent: &Sent| sent.request.is_none() && !sent.is_lost;
        let Some(index) = sent.position(|sent| waits(sent)) else {
            return;
        };
        self.steering.sent[index].request = request;
        if request.is_none() {
            self.keep_message(index, "the daemon cannot be reached");
        }
    }

    /// The daemon has answered a request. Returns whether it was one with a message to a worker.
    pub(super) fn message_answered(&mut self, request: u64, problem: Option<&str>) -> bool {
        let mut sent = self.steering.sent.iter();
        let Some(index) = sent.position(|sent| sent.request == Some(request)) else {
            return false;
        };
        match problem {
            Some(problem) => self.keep_message(index, problem),
            None => drop(self.steering.sent.remove(index)),
        }
        true
    }

    pub(super) fn lose_messages(&mut self) {
        for sent in &mut self.steering.sent {
            sent.request = None;
            sent.is_lost = true;
        }
    }

    /// After a new connection, the work says which messages have arrived.
    pub(super) fn find_lost_messages(&mut self) {
        while let Some(index) = self.steering.sent.iter().position(|sent| sent.is_lost) {
            let sent = &self.steering.sent[index];
            let work = self.assignment(sent.assignment);
            let new = work.and_then(|work| work.messages.get(sent.before..));
            let mut new = new.unwrap_or_default().iter();
            if new.any(|new| new.by == Author::User && new.text == sent.text) {
                self.steering.sent.remove(index);
            } else {
                self.keep_message(index, "the connection was lost");
            }
        }
    }

    /// Makes a message that was not sent a draft again, before what the user has written since.
    fn keep_message(&mut self, index: usize, problem: &str) {
        let Sent {
            assignment, text, ..
        } = self.steering.sent.remove(index);
        let purpose = Purpose::Worker { assignment };
        let mut forms = self.form.iter_mut().chain(&mut self.drafts);
        match forms.find(|form| form.purpose == purpose) {
            Some(form) if form.is_empty() => form.replace(&text),
            Some(form) => form.replace(&format!("{text}\n\n{}", form.text())),
            None => self.drafts.push(Form::new(purpose, &text)),
        }
        let name = self.name(assignment);
        self.notice = Some(format!(
            "Your message to the worker of {name} was not sent, but its text is kept: {problem}"
        ));
    }
}

fn not_now(why: &str) -> String {
    format!("This cannot be sent now, but your text is kept: {why}")
}

#[cfg(test)]
mod tests;
