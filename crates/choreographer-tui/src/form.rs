//! Text that the user is writing, and what it is about.

use crate::app::choosing::Asked;
use crate::choice::Writing;
use crate::editor::Editor;
use choreographer_client::images::Draft;
use choreographer_core::assignment::AssignmentId;
use choreographer_core::graph::{ProposalId, TaskId};
use choreographer_core::idea::IdeaId;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// It says exactly what a text is about, so that it is never sent to anything else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Purpose {
    Title,
    Description {
        title: String,
    },
    Answer {
        asked: Asked,
        /// Which of the questions that were asked together.
        topic: usize,
        writing: Writing,
    },
    /// Something for the planner.
    Message,
    /// Something for the agent of an idea, or the first message of a new one.
    Idea(Option<IdeaId>),
    /// About the row of a review.
    Comment {
        assignment: AssignmentId,
        commit: String,
        row: usize,
        /// The file and the line. The rows above can change when the same commit is read again.
        place: String,
    },
    /// What the worker has to change in general.
    Changes {
        assignment: AssignmentId,
        commit: String,
    },
    /// What has to be different in this version of an approach.
    Approach {
        assignment: AssignmentId,
        version: u32,
    },
    /// Why the user rejects a proposal.
    Rejection {
        proposal: ProposalId,
    },
    /// Why the user puts a task on hold.
    Hold {
        task: TaskId,
    },
    /// Why the user pauses work that has begun.
    Pause {
        assignment: AssignmentId,
    },
    /// Why the user rejects finished work.
    RejectWork {
        assignment: AssignmentId,
    },
    /// A message to the worker of this work.
    Worker {
        assignment: AssignmentId,
    },
}

impl Purpose {
    /// Whether both are the same text. A new task is one text, first with its title.
    pub fn is_same(&self, other: &Self) -> bool {
        self == other || self.is_new_task() && other.is_new_task()
    }

    pub fn is_new_task(&self) -> bool {
        matches!(self, Self::Title | Self::Description { .. })
    }

    pub fn is_one_line(&self) -> bool {
        matches!(
            self,
            Self::Title | Self::Hold { .. } | Self::Pause { .. } | Self::RejectWork { .. }
        )
    }

    /// The work that it is about.
    pub fn assignment(&self) -> Option<AssignmentId> {
        match self {
            Self::Answer { asked, .. } => asked.work(),
            Self::Comment { assignment, .. }
            | Self::Changes { assignment, .. }
            | Self::Approach { assignment, .. }
            | Self::Pause { assignment }
            | Self::RejectWork { assignment }
            | Self::Worker { assignment } => Some(*assignment),
            Self::Title
            | Self::Description { .. }
            | Self::Message
            | Self::Idea(_)
            | Self::Rejection { .. }
            | Self::Hold { .. } => None,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Form {
    pub purpose: Purpose,
    pub editor: Editor,
    /// Only a message can have them.
    pub images: Vec<Draft>,
    /// Why it cannot be sent any more. It stays open, because the next keys would do something
    /// else otherwise.
    pub over: Option<&'static str>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Editing,
    Submitted,
    /// The user does something else. The text is kept.
    Left,
}

impl Form {
    pub fn new(purpose: Purpose, text: &str) -> Self {
        Self {
            purpose,
            editor: Editor::new(text),
            images: Vec::new(),
            over: None,
        }
    }

    pub fn text(&self) -> String {
        self.editor.text()
    }

    pub fn is_empty(&self) -> bool {
        self.text().trim().is_empty() && self.images.is_empty()
    }

    pub fn key(&mut self, key: KeyEvent) -> Outcome {
        let has = |modifier| key.modifiers.contains(modifier);
        match key.code {
            KeyCode::Esc => return Outcome::Left,
            KeyCode::Enter if has(KeyModifiers::ALT) || has(KeyModifiers::SHIFT) => {
                self.new_line();
            }
            KeyCode::Char('j') if has(KeyModifiers::CONTROL) => self.new_line(),
            KeyCode::Enter => return Outcome::Submitted,
            // The images are in front of the text.
            KeyCode::Backspace if self.editor.is_at_start() => drop(self.images.pop()),
            KeyCode::Char('u') if has(KeyModifiers::CONTROL) => {
                self.images.clear();
                self.editor.key(key);
            }
            _ => self.editor.key(key),
        }
        Outcome::Editing
    }

    fn new_line(&mut self) {
        if !self.purpose.is_one_line() {
            self.editor.insert("\n");
        }
    }

    /// Adds pasted text, which can have several lines.
    pub fn insert(&mut self, text: &str) {
        let mut text = text.replace("\r\n", "\n").replace('\r', "\n");
        if self.purpose.is_one_line() {
            text = text.replace('\n', " ");
        }
        self.editor.insert(&text);
    }

    /// Takes the text from the user's own editor.
    pub fn replace(&mut self, text: &str) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        self.editor.replace(&text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEW_LINE: [(KeyCode, KeyModifiers); 3] = [
        (KeyCode::Char('j'), KeyModifiers::CONTROL),
        (KeyCode::Enter, KeyModifiers::ALT),
        (KeyCode::Enter, KeyModifiers::SHIFT),
    ];

    fn typed(purpose: Purpose, text: &str) -> Form {
        let mut form = Form::new(purpose, "");
        form.insert(text);
        form
    }

    #[test]
    fn a_title_and_a_reason_stay_on_one_line() {
        for purpose in [Purpose::Title, Purpose::Hold { task: TaskId(1) }] {
            let mut form = typed(purpose, "a\r\nb");
            for (code, modifiers) in NEW_LINE {
                assert_eq!(form.key(KeyEvent::new(code, modifiers)), Outcome::Editing);
            }
            assert_eq!(form.text(), "a b");
        }
        let title = "t".into();
        let description = typed(Purpose::Description { title }, "a\r\nb\rc");
        assert_eq!(description.text(), "a\nb\nc");
    }

    #[test]
    fn three_keys_start_a_new_line_and_enter_sends() {
        let mut form = typed(Purpose::Message, "a");
        for (code, modifiers) in NEW_LINE {
            assert_eq!(form.key(KeyEvent::new(code, modifiers)), Outcome::Editing);
        }
        assert_eq!(form.text(), "a\n\n\n");
        assert_eq!(form.key(KeyCode::Enter.into()), Outcome::Submitted);
        assert_eq!(form.key(KeyCode::Esc.into()), Outcome::Left);
        assert_eq!(form.text(), "a\n\n\n");
    }

    #[test]
    fn pasted_text_replaces_the_selection() {
        let mut form = typed(Purpose::Message, "one two");
        let left = KeyModifiers::ALT | KeyModifiers::SHIFT;
        form.key(KeyEvent::new(KeyCode::Left, left));
        form.insert("a\r\nb");
        assert_eq!(form.text(), "one a\nb");
    }

    #[test]
    fn a_text_from_the_own_editor_is_one_step_for_undo() {
        let control = |form: &mut Form, key| {
            form.key(KeyEvent::new(KeyCode::Char(key), KeyModifiers::CONTROL));
            form.text()
        };
        let mut form = typed(Purpose::Message, "one\ntwo");
        form.key(KeyCode::Char('!').into());
        form.replace("one\ntwo!");
        assert_eq!(control(&mut form, 'z'), "one\ntwo", "it had not changed");
        form.replace("a\r\nb");
        form.key(KeyCode::Char('c').into());
        assert_eq!(form.text(), "a\nbc", "the cursor is at the end");
        assert_eq!(control(&mut form, 'z'), "a\nb");
        assert_eq!(control(&mut form, 'z'), "one\ntwo");
        assert_eq!(control(&mut form, 'y'), "a\nb");
        assert_eq!(control(&mut form, 'y'), "a\nbc");
        form.replace("");
        assert_eq!(control(&mut form, 'z'), "a\nbc");
        form.key(KeyCode::Char('d').into());
        assert_eq!(control(&mut form, 'y'), "a\nbcd");
    }
}
