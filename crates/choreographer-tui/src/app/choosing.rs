//! Answering the question of a worker with the list of [`crate::choice`].

use super::decision::Decided;
use super::{Action, App};
use crate::choice::{Choice, Item, Mark, Outcome, Spot, Topic, Writing};
use crate::form::Purpose;
use crate::mouse::{Area, Target};
use crate::panes::Pane;
use choreographer_core::assignment::{Assignment, AssignmentId, AssignmentState, Question};
use choreographer_core::protocol::Command;
use choreographer_core::question::{Answer, QuestionId};
use ratatui::crossterm::event::{KeyCode, KeyEvent};

const OVER: &str = "This question does not wait for an answer any more";

/// What the user has chosen for one question, also while something else is shown.
#[derive(Debug)]
pub struct Kept {
    pub assignment: AssignmentId,
    pub question: QuestionId,
    pub choice: Choice,
    /// Why it cannot be sent any more. It stays open then, because the next keys would do
    /// something else otherwise.
    pub over: Option<&'static str>,
    is_sent: bool,
}

#[derive(Debug, Default)]
pub struct Choices {
    kept: Vec<Kept>,
    open: Option<QuestionId>,
}

impl Choices {
    fn get(&mut self, question: QuestionId) -> Option<&mut Kept> {
        self.kept.iter_mut().find(|kept| kept.question == question)
    }

    /// The list was covered, so the next key may still be meant for what was there.
    pub fn appear(&mut self) {
        if let Some(kept) = self.open.and_then(|open| self.get(open)) {
            kept.choice.appear();
        }
    }
}

/// The parts of a question for the list. The recommendation of the planner has more weight,
/// because it has seen the one of the worker.
pub fn topics(question: &Question) -> Vec<Topic> {
    let recommendation = question.recommendation.as_deref();
    // With a single option, the words of the planner belong to it.
    let is_about_one = question.recommended.len() == 1 && question.parts.len() == 1;
    let parts = question.parts.iter().enumerate();
    let topics = parts.map(|(index, part)| {
        let options = part.options.iter().enumerate().map(|(row, option)| {
            let mut named = question.recommended.iter();
            let is_named = named.any(|one| (one.question, one.option) == (index + 1, row + 1));
            let reason = recommendation.filter(|_| is_about_one);
            let own = option.recommendation.as_deref();
            let mark = |who: &str, reason: Option<&str>, weight| Mark {
                text: match reason {
                    Some(reason) => format!("**{who}:**{}{reason}", gap(reason)),
                    None => format!("**{who} this**"),
                },
                weight,
            };
            let mut marks = Vec::new();
            if is_named {
                marks.push(mark("The planner recommends", reason, 2));
            }
            if own.is_some() {
                marks.push(mark("The worker recommends", own, 1));
            }
            Item {
                title: option.title.clone(),
                explanation: option.explanation.clone(),
                marks,
            }
        });
        let note = recommendation.filter(|_| !is_about_one);
        Topic {
            question: part.question.clone(),
            note: note.map(|note| format!("**The planner recommends:**{}{note}", gap(note))),
            options: options.collect(),
            multiple: part.multiple,
        }
    });
    topics.collect()
}

/// Something like a list has to start on a line of its own.
fn gap(text: &str) -> &'static str {
    if text.contains('\n') { "\n\n" } else { " " }
}

impl App {
    /// The list that is open. It gets the keys, unless a text box has them.
    pub fn choosing(&self) -> Option<&Kept> {
        let open = self.choices.open?;
        self.choices.kept.iter().find(|kept| kept.question == open)
    }

    /// The question of this work that the user can answer now.
    fn open_question(&self, assignment: AssignmentId) -> Option<&Question> {
        let mut works = self.assignments.iter();
        let work = works.find(|work| work.id == assignment)?;
        let waits = work.state == AssignmentState::NeedsInput;
        work.question.as_ref().filter(|_| waits)
    }

    /// Opens the list for the question of this work, or the text box if there are no options.
    pub(super) fn answer(&mut self, work: &Assignment) {
        let Some(question) = &work.question else {
            return;
        };
        self.leave();
        self.after = None;
        let topics = topics(question);
        let is_text = topics.len() == 1 && topics[0].options.is_empty();
        if self.choices.get(question.id).is_none() {
            self.choices.kept.push(Kept {
                assignment: work.id,
                question: question.id,
                choice: Choice::new(topics),
                over: None,
                is_sent: false,
            });
        }
        if is_text {
            self.open_form(Purpose::Answer {
                assignment: work.id,
                question: question.id,
                topic: 0,
                writing: Writing::Own,
            });
            return;
        }
        self.as_graph = false;
        self.panes.focus(Pane::Details);
        self.choices.open = Some(question.id);
        self.choices.appear();
    }

    /// Leaves the list, which keeps what was chosen.
    pub(super) fn leave_choice(&mut self) {
        if self.choices.open.take().is_some() {
            // Nobody would see what is selected in the question.
            self.selecting.get_mut().clear_details();
        }
    }

    /// Closes the list if a click was about something else.
    pub(super) fn click_beside_choice(&mut self, area: Option<Area>, target: Option<Target>) {
        let is_inside = matches!(
            area,
            Some(Area::Question | Area::Options | Area::Form | Area::Pane(Pane::Details))
        );
        let is_key = matches!(target, Some(Target::Key(_)));
        if !is_inside && !is_key {
            self.leave_choice();
        }
    }

    /// Gives a key to the list. Returns nothing if the key does what it always does.
    pub(super) fn choice_key(&mut self, key: KeyEvent) -> Option<Vec<Action>> {
        let caution = self.caution;
        let open = self.choices.open?;
        let kept = self.choices.get(open)?;
        let outcome = match (kept.over, key.code) {
            (None, _) => kept.choice.key(key, caution),
            (Some(_), KeyCode::Esc | KeyCode::Enter) => Outcome::Leave,
            (Some(_), _) => Outcome::Ignored,
        };
        if outcome != Outcome::Ignored {
            let follows = key.code == KeyCode::Enter;
            return Some(self.chosen(open, outcome, follows));
        }
        match key.code {
            // These do not change what the pane shows.
            KeyCode::Char('?' | 'q' | 'S' | '<' | '>' | '+' | '-' | '=') => None,
            KeyCode::Tab | KeyCode::BackTab | KeyCode::Char('o' | 'b' | 'g' | 'm' | 'n') => {
                self.leave_choice();
                None
            }
            // Others could decide about something, and the user looks at the list.
            _ => Some(Vec::new()),
        }
    }

    /// Scrolls a question that is longer than its place.
    pub(super) fn scroll_question(&self, step: isize) {
        if let Some(kept) = self.choosing() {
            kept.choice.scroll(step);
        }
    }

    /// The current option has to stay visible, so the wheel moves it, like in the list of tasks.
    pub(super) fn wheel_over_options(&mut self, step: isize) {
        if let Some(open) = self.choices.open
            && let Some(kept) = self.choices.get(open)
            && step != 0
        {
            kept.choice.move_by(step.signum());
        }
    }

    pub(super) fn choice_click(&mut self, spot: Spot) -> Vec<Action> {
        let Some(open) = self.choices.open else {
            return Vec::new();
        };
        let kept = self.choices.get(open).filter(|kept| kept.over.is_none());
        let outcome = kept.map(|kept| kept.choice.click(spot));
        outcome.map_or(Vec::new(), |outcome| self.chosen(open, outcome, false))
    }

    /// Does what the list wants. After `follows`, a question without options opens its text box.
    fn chosen(&mut self, question: QuestionId, outcome: Outcome, follows: bool) -> Vec<Action> {
        let Some(kept) = self.choices.get(question) else {
            return Vec::new();
        };
        let assignment = kept.assignment;
        let position = kept.choice.position();
        let is_text = kept.choice.topic().is_some_and(|t| t.options.is_empty());
        let is_open = position.is_some_and(|topic| kept.choice.chosen(topic).is_none());
        let outcome = match outcome {
            Outcome::Done if follows && is_text && is_open => Outcome::Write(Writing::Own),
            outcome => outcome,
        };
        match outcome {
            Outcome::Ignored | Outcome::Done => {}
            Outcome::TooSoon => {
                let text = "This has just appeared. Read it, then press enter again";
                self.notice = Some(text.into());
            }
            Outcome::Nothing => {
                self.notice = Some("Choose something first, or write your own answer".into());
            }
            Outcome::Write(writing) => self.open_form(Purpose::Answer {
                assignment,
                question,
                topic: position.unwrap_or_default(),
                writing,
            }),
            Outcome::Send => return self.send_answers(question),
            Outcome::Leave => self.leave_choice(),
        }
        Vec::new()
    }

    /// Takes the text of the box.
    pub(super) fn answer_written(
        &mut self,
        question: QuestionId,
        topic: usize,
        writing: Writing,
        text: &str,
    ) -> Vec<Action> {
        let Some(kept) = self.choices.get(question) else {
            return Vec::new();
        };
        let outcome = kept.choice.write(topic, writing, text);
        // The key that closed the box must not send the rest.
        kept.choice.appear();
        self.chosen(question, outcome, true)
    }

    /// What the user has written before in this place.
    pub(super) fn written(&self, question: QuestionId, topic: usize, writing: Writing) -> &str {
        let mut kept = self.choices.kept.iter();
        let kept = kept.find(|kept| kept.question == question);
        kept.map_or("", |kept| kept.choice.text(topic, writing))
    }

    /// The texts for this question that the user has left without finishing them.
    pub fn unfinished(&self, kept: &Kept) -> Vec<(usize, Writing)> {
        let drafts = self.drafts.iter();
        let texts = drafts.filter_map(|draft| match draft.purpose {
            Purpose::Answer {
                question,
                topic,
                writing,
                ..
            } if question == kept.question => Some((topic, writing)),
            _ => None,
        });
        texts.collect()
    }

    /// Whether something was chosen for the question of this work and not sent.
    pub fn has_choice(&self, work: AssignmentId) -> bool {
        let mut kept = self.choices.kept.iter();
        kept.any(|kept| kept.assignment == work && !kept.is_sent && kept.choice.is_touched())
    }

    pub(super) fn has_choices(&self) -> bool {
        let mut kept = self.choices.kept.iter();
        kept.any(|kept| !kept.is_sent && kept.choice.is_touched())
    }

    fn send_answers(&mut self, question: QuestionId) -> Vec<Action> {
        let mut kept = self.choices.kept.iter();
        let Some(kept) = kept.find(|kept| kept.question == question) else {
            return Vec::new();
        };
        if let Some((topic, writing)) = self.unfinished(kept).first() {
            let what = match writing {
                Writing::Own => "your own answer",
                Writing::Comment => "your comment",
            };
            let mut text = format!("First finish {what}, or empty it with ctrl+u");
            if kept.choice.topics().len() > 1 {
                text += &format!(". It is about question {}", topic + 1);
            }
            self.notice = Some(text);
            return Vec::new();
        }
        let assignment = kept.assignment;
        let answers = (0..kept.choice.topics().len()).map(|topic| {
            let chosen = kept.choice.chosen(topic).unwrap_or_default();
            Answer {
                question: topic + 1,
                options: chosen.options.iter().map(|option| option + 1).collect(),
                own: chosen.own.unwrap_or_default(),
                comment: chosen.comment,
            }
        });
        let answers = answers.collect();
        let sent = self.send(|_| Command::Answer {
            assignment,
            question,
            answers,
        });
        if !sent.is_empty() {
            self.leave_choice();
            if let Some(kept) = self.choices.get(question) {
                kept.is_sent = true;
            }
        }
        self.decided(Decided::Answered, Target::Decide(assignment), sent)
    }

    /// Follows the questions: they change, are answered elsewhere, or are not visible any more.
    pub(super) fn check_choices(&mut self) {
        let here = self.work().map(|work| work.id);
        let is_covered = self.as_graph || self.shown_proposal().is_some() || !self.shows_details();
        let open = self.choosing().filter(|kept| Some(kept.assignment) == here);
        if open.is_none() || is_covered {
            self.leave_choice();
        }
        let open = self.choices.open;
        for mut kept in std::mem::take(&mut self.choices.kept) {
            let question = self.open_question(kept.assignment);
            let question = question.filter(|question| question.id == kept.question);
            if let Some(question) = question {
                kept.choice.update(topics(question));
            } else if open == Some(kept.question) {
                if kept.over.is_none() {
                    self.notice = Some(OVER.into());
                }
                kept.over = Some(OVER);
            } else {
                if !kept.is_sent && kept.over.is_none() && kept.choice.is_touched() {
                    self.notice = Some(format!("{OVER}. Your choice was dropped"));
                }
                continue;
            }
            self.choices.kept.push(kept);
        }
    }

    /// Why an answer to this question cannot be sent any more.
    pub(super) fn answer_over(
        &self,
        assignment: AssignmentId,
        question: QuestionId,
    ) -> Option<&'static str> {
        let open = self.open_question(assignment);
        let is_same = open.is_some_and(|open| open.id == question);
        (!is_same).then_some(OVER)
    }
}

#[cfg(test)]
mod tests;
