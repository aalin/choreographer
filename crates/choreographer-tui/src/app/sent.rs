//! Messages of the user on their way: they are in the conversation as soon as the user sends
//! them, until the daemon confirms them. And which messages of others the user has not seen.

use super::conversation::Conversation;
use super::{Action, App};
use choreographer_client::images::Draft;
use choreographer_core::protocol::{ChatMessage, Command, Speaker};
use choreographer_core::to_architect;

/// The numbers of these messages begin here. They come after all others, but before the message that
/// the planner writes now.
pub const FIRST: i64 = 1 << 62;

/// A message that the daemon has not confirmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    /// Its number in the conversation, until it gets its own one.
    pub id: i64,
    pub text: String,
    pub images: Vec<Draft>,
    /// Milliseconds since the Unix epoch.
    pub at: i64,
    /// Why it was not sent.
    pub problem: Option<String>,
    /// The newest message at that time.
    after: i64,
    /// The number of the request, for its answer.
    request: Option<u64>,
}

impl Sent {
    pub fn is_for_architect(&self) -> bool {
        to_architect::question(&self.text).is_some()
    }

    /// The text as it will be in the conversation.
    pub fn said(&self) -> &str {
        to_architect::question(&self.text).unwrap_or(&self.text)
    }
}

impl App {
    /// Sends a message to the planner, and shows it at once.
    pub(super) fn tell(&mut self, text: String, images: Vec<Draft>) -> Vec<Action> {
        self.chat.follow.reset();
        let actions = self.send(|path| Command::Tell {
            path,
            text: text.clone(),
            images: images.iter().map(Draft::to_send).collect(),
        });
        if !actions.is_empty() {
            self.chat.sends(text, images, (self.clock)());
        }
        actions
    }

    /// The oldest message without a request got this one, or could not be written to the daemon.
    pub fn requested(&mut self, request: Option<u64>) {
        let mut sent = self.talks_mut().flat_map(|talk| &mut talk.sent);
        let sent = sent.find(|sent| sent.request.is_none() && sent.problem.is_none());
        if let Some(sent) = sent {
            sent.request = request;
            if request.is_none() {
                sent.problem = Some("the daemon cannot be reached".into());
            }
        }
    }

    /// The daemon has answered a request. Returns whether it was one with a message.
    pub(super) fn answered(&mut self, request: u64, problem: Option<&str>) -> bool {
        self.talks_mut().any(|talk| talk.answered(request, problem))
    }
}

impl Conversation {
    /// The user has sent something. It is there until the daemon confirms it.
    pub(super) fn sends(&mut self, text: String, images: Vec<Draft>, at: i64) {
        self.sent_count += 1;
        self.sent.push(Sent {
            id: FIRST + self.sent_count,
            text,
            images,
            at,
            problem: None,
            after: self.messages.last().map_or(0, |message| message.id),
            request: None,
        });
    }

    /// Whether this is the request with one of the messages.
    pub(super) fn waits_for(&self, request: u64) -> bool {
        self.sent.iter().any(|sent| sent.request == Some(request))
    }

    fn answered(&mut self, request: u64, problem: Option<&str>) -> bool {
        let mut sent = self.sent.iter();
        let Some(index) = sent.position(|sent| sent.request == Some(request)) else {
            return false;
        };
        match problem {
            Some(problem) => {
                self.sent[index].problem = Some(problem.into());
                self.sent[index].request = None;
            }
            // The message itself always arrives before the answer.
            None => drop(self.sent.remove(index)),
        }
        true
    }

    /// Nobody knows yet whether these messages have arrived.
    pub(super) fn lose_sent(&mut self) {
        for sent in &mut self.sent {
            sent.request = None;
            let problem = || "the connection was lost".into();
            sent.problem.get_or_insert_with(problem);
        }
    }

    /// The message takes the place of the one that was shown until now. Returns both numbers.
    pub(super) fn confirm_sent(&mut self, message: &ChatMessage) -> Option<(i64, i64)> {
        if message.speaker != Speaker::User {
            return None;
        }
        let has_same = |sent: &Sent| {
            let sent = sent.images.iter().map(Draft::name);
            sent.eq(message.images.iter().map(|image| image.name.as_str()))
        };
        let is_same = |sent: &Sent| {
            sent.after < message.id
                && sent.said() == message.text
                && sent.is_for_architect() == message.for_architect
                && has_same(sent)
        };
        let waits = |sent: &Sent| sent.problem.is_none() && is_same(sent);
        let index = self.sent.iter().position(waits);
        let index = index.or_else(|| self.sent.iter().position(is_same))?;
        let sent = self.sent.remove(index);
        Some(self.rename(sent.id, message.id))
    }

    /// The newest message that was not sent, to try it again. It leaves the conversation.
    pub(super) fn take_unsent(&mut self) -> Option<Sent> {
        let mut sent = self.sent.iter();
        let index = sent.rposition(|sent| sent.problem.is_some())?;
        Some(self.sent.remove(index))
    }

    pub fn has_unsent(&self) -> bool {
        self.sent.iter().any(|sent| sent.problem.is_some())
    }

    /// What others have written since the user was last at the end of the conversation, and what
    /// was not visible since then. Events do not count.
    pub fn new_messages(&self) -> impl Iterator<Item = &ChatMessage> {
        let seen = self.seen.get();
        let start = self.messages.partition_point(|message| message.id <= seen);
        let messages = self.messages[start..].iter();
        messages.filter(|message| !matches!(message.speaker, Speaker::User | Speaker::Event))
    }

    /// Goes to the first new message, or to the end if there is at most one.
    pub(super) fn show_newest(&self) {
        let mut new = self.new_messages().map(|message| message.id);
        match (new.next(), new.next()) {
            (Some(first), Some(_)) => self.follow.go_to(first, 0),
            _ => self.follow.reset(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Message;
    use crate::app::tests::{event, opened, press, respond, says};
    use choreographer_core::project::ProjectState;
    use choreographer_core::protocol::{Event, Reply};
    use ratatui::crossterm::event::KeyCode;

    fn write(app: &mut App, text: &str, request: u64) {
        press(app, 'm');
        app.update(Message::Paste(text.into()));
        let actions = app.update(Message::Key(KeyCode::Enter.into()));
        assert_eq!(actions.len(), 1);
        app.requested(Some(request));
    }

    fn waiting(app: &App) -> Vec<(&str, Option<&str>)> {
        let sent = app.chat.sent.iter();
        sent.map(|sent| (sent.text.as_str(), sent.problem.as_deref()))
            .collect()
    }

    #[test]
    fn a_message_that_was_refused_keeps_its_text() {
        let mut app = opened(ProjectState::Active, &[]);
        write(&mut app, "Hello", 5);
        write(&mut app, "Hello", 6);
        assert_eq!(waiting(&app), [("Hello", None); 2]);
        let message = "disk full".to_owned();
        respond(&mut app, 5, Reply::Error { message });
        says(&mut app, 1, Speaker::User, "Hello");
        respond(&mut app, 6, Reply::Done);
        assert_eq!(waiting(&app), [("Hello", Some("disk full"))]);
        assert!(app.has_unsent());
        press(&mut app, 'm');
        assert_eq!(app.form.as_ref().unwrap().text(), "Hello");
        assert_eq!(waiting(&app), []);
    }

    #[test]
    fn a_lost_connection_does_not_repeat_what_has_arrived() {
        let mut app = opened(ProjectState::Active, &[]);
        says(&mut app, 1, Speaker::User, "Second");
        write(&mut app, "First", 5);
        write(&mut app, "Second", 6);
        app.update(Message::Disconnected);
        let lost = Some("the connection was lost");
        assert_eq!(waiting(&app), [("First", lost), ("Second", lost)]);
        app.update(Message::Connected);
        let mut before = app.chat.messages[0].clone();
        let mut reply = crate::app::tests::nothing_yet(app.project.clone().unwrap());
        reply.chat.push(before.clone());
        (before.id, before.text) = (2, "First".into());
        reply.chat.push(before);
        respond(&mut app, 1, Reply::Opened(Box::new(reply)));
        // The other one is older than what was sent.
        assert_eq!(waiting(&app), [("Second", lost)]);
        assert_eq!(app.chat.messages.len(), 2);
    }

    #[test]
    fn what_the_planner_has_read_never_goes_back() {
        let mut app = opened(ProjectState::Active, &[]);
        for message in [4, 2] {
            event(&mut app, Event::PlannerRead { message });
        }
        assert_eq!(app.chat.read, 4);
    }
}
