//! Text that the user is typing.

use choreographer_core::assignment::AssignmentId;
use choreographer_core::graph::ProposalId;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Purpose {
    Title,
    Description {
        title: String,
    },
    Answer {
        assignment: AssignmentId,
    },
    /// Something for the planner.
    Message,
    /// About the row of a review.
    Comment {
        assignment: AssignmentId,
        row: usize,
    },
    /// What the worker has to change in general.
    Changes {
        assignment: AssignmentId,
    },
    /// Why the user rejects a proposal.
    Rejection {
        proposal: ProposalId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form {
    pub purpose: Purpose,
    pub text: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Editing,
    Submitted,
    Closed,
}

impl Form {
    pub fn new(purpose: Purpose) -> Self {
        Self {
            purpose,
            text: String::new(),
        }
    }

    pub fn key(&mut self, key: KeyEvent) -> Outcome {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        match key.code {
            KeyCode::Esc => return Outcome::Closed,
            KeyCode::Enter if alt => self.insert("\n"),
            KeyCode::Enter => return Outcome::Submitted,
            KeyCode::Backspace => {
                self.text.pop();
            }
            KeyCode::Char('u') if control => self.text.clear(),
            KeyCode::Char('w') if control => {
                let kept = self.text.trim_end();
                let word = kept.rfind(char::is_whitespace).map_or(0, |space| space + 1);
                self.text.truncate(word);
            }
            KeyCode::Char(character) if !control => self.text.push(character),
            _ => {}
        }
        Outcome::Editing
    }

    /// Adds pasted text, which can have several lines.
    pub fn insert(&mut self, text: &str) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        if self.purpose == Purpose::Title {
            self.text.push_str(&text.replace('\n', " "));
        } else {
            self.text.push_str(&text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(purpose: Purpose, text: &str) -> Form {
        let mut form = Form::new(purpose);
        form.insert(text);
        form
    }

    #[test]
    fn a_title_stays_on_one_line() {
        assert_eq!(typed(Purpose::Title, "a\r\nb").text, "a b");
        let title = "t".into();
        assert_eq!(typed(Purpose::Description { title }, "a\r\nb").text, "a\nb");
    }

    #[test]
    fn control_w_removes_one_word() {
        let mut form = typed(Purpose::Title, "one zwei drei ");
        let key = KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL);
        form.key(key);
        assert_eq!(form.text, "one zwei ");
        form.key(key);
        form.key(key);
        assert_eq!(form.text, "");
    }
}
