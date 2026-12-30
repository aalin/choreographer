//! Answering the question of a worker, of the planner or of the agent of an idea with the list of [`crate::choice`].

use super::decision::Decided;
use super::{Action, App, View, approach, page, scroll};
use crate::choice::{Choice, Item, Mark, Outcome, Spot, Topic, Writing};
use crate::form::Purpose;
use crate::mouse::{Area, Target};
use crate::panes::Pane;
use choreographer_core::assignment::{AssignmentId, AssignmentState, Question};
use choreographer_core::idea::IdeaId;
use choreographer_core::protocol::Command;
use choreographer_core::question::{self, Answer, Part, QuestionId};
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use std::borrow::Cow;

const OVER: &str = "This question does not wait for an answer any more";

/// How many characters of a question of the planner are its name.
const TITLE: usize = 60;

/// A question, and whose it is. Workers, the planner and each idea number theirs separately.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// The same work can ask again.
    Worker(AssignmentId, QuestionId),
    Planner(QuestionId),
    /// Of the agent of this idea.
    Idea(IdeaId, QuestionId),
    /// This version of an approach, whose approval needs the answers.
    Approach(AssignmentId, u32),
}

impl Asked {
    /// The work that waits for the answer.
    pub fn work(self) -> Option<AssignmentId> {
        match self {
            Self::Worker(work, _) | Self::Approach(work, _) => Some(work),
            Self::Planner(_) | Self::Idea(..) => None,
        }
    }

    fn target(self) -> Target {
        match self {
            Self::Worker(work, _) | Self::Approach(work, _) => Target::Decide(work),
            Self::Planner(question) => Target::Question(question),
            Self::Idea(idea, question) => Target::IdeaQuestion(idea, Some(question)),
        }
    }
}

/// How a question of the planner is called.
pub fn title(parts: &[Part]) -> String {
    let title = question::title(parts);
    match title.char_indices().nth(TITLE) {
        None => title,
        Some(_) => title.chars().take(TITLE - 1).chain(['\u{2026}']).collect(),
    }
}

/// What the user has chosen for one question, also while something else is shown.
#[derive(Debug)]
pub struct Kept {
    pub asked: Asked,
    pub choice: Choice,
    /// Why it cannot be sent any more. It stays open then, because the next keys would do
    /// something else otherwise.
    pub over: Option<&'static str>,
    is_sent: bool,
}

#[derive(Debug, Default)]
pub struct Choices {
    kept: Vec<Kept>,
    open: Option<Asked>,
}

impl Choices {
    fn get(&mut self, asked: Asked) -> Option<&mut Kept> {
        self.kept.iter_mut().find(|kept| kept.asked == asked)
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
pub fn topics(asked: Asked, question: &Question) -> Vec<Topic> {
    let asks = match asked {
        Asked::Worker(..) | Asked::Approach(..) => "The worker recommends",
        Asked::Planner(_) => "The planner recommends",
        Asked::Idea(..) => "The agent recommends",
    };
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
                marks.push(mark(asks, own, 1));
            }
            Item {
                title: option.title.clone(),
                explanation: option.explanation.clone(),
                marks,
            }
        });
        // It is about all parts, and the user reads them one after the other.
        let note = recommendation.filter(|_| !is_about_one && index == 0);
        Topic {
            question: part.question.clone(),
            note: note.map(|note| format!("**The planner recommends:**{}{note}", gap(note))),
            options: options.collect(),
            multiple: part.multiple,
        }
    });
    topics.collect()
}

/// What was chosen for the questions that have an answer.
pub(super) fn answers(choice: &Choice) -> Vec<Answer> {
    let answers = (0..choice.topics().len()).filter_map(|topic| {
        let chosen = choice.chosen(topic)?;
        Some(Answer {
            question: topic + 1,
            options: chosen.options.iter().map(|option| option + 1).collect(),
            own: chosen.own.unwrap_or_default(),
            comment: chosen.comment,
        })
    });
    answers.collect()
}

/// Something like a list has to start on a line of its own.
fn gap(text: &str) -> &'static str {
    if text.contains('\n') { "\n\n" } else { " " }
}

impl App {
    /// The list that is open. It gets the keys, unless a text box has them.
    pub fn choosing(&self) -> Option<&Kept> {
        let open = self.choices.open?;
        self.choices.kept.iter().find(|kept| kept.asked == open)
    }

    /// The question, if the user can answer it now.
    fn waiting_question(&self, asked: Asked) -> Option<Cow<'_, Question>> {
        let (question, id) = match asked {
            Asked::Worker(work, id) => {
                let mut works = self.assignments.iter();
                let work = works.find(|one| one.id == work)?;
                let waits = work.state == AssignmentState::NeedsInput;
                (work.question.as_ref().filter(|_| waits)?, id)
            }
            Asked::Planner(id) => (self.chat.questions.iter().find(|one| one.id == id)?, id),
            Asked::Idea(idea, id) => (self.ideas.question(idea, id)?, id),
            Asked::Approach(work, version) => {
                let approach = self.waiting_approach(work, version)?;
                return Some(Cow::Owned(approach::question(approach)));
            }
        };
        (question.id == id).then_some(Cow::Borrowed(question))
    }

    pub(super) fn answer_worker(&mut self, assignment: AssignmentId) {
        let mut works = self.assignments.iter();
        let work = works.find(|work| work.id == assignment);
        let question = work.and_then(|work| work.question.as_ref());
        if let Some(id) = question.map(|question| question.id) {
            self.answer(Asked::Worker(assignment, id));
        }
    }

    /// Opens the list for this question. Without options, it opens the text box.
    pub(super) fn answer(&mut self, asked: Asked) {
        let Some(question) = self.waiting_question(asked) else {
            return;
        };
        let topics = topics(asked, &question);
        self.leave();
        self.after = None;
        let is_text = topics.len() == 1 && topics[0].options.is_empty();
        if self.choices.get(asked).is_none() {
            self.choices.kept.push(Kept {
                asked,
                choice: Choice::new(topics),
                over: None,
                is_sent: false,
            });
        }
        // The output of a worker ends with its question, so it needs no list to show it.
        if !is_text || !matches!(asked, Asked::Worker(..)) {
            if let Asked::Idea(_, question) = asked {
                self.ideas.show_question(question);
            } else {
                self.as_graph = false;
                self.panes.focus(Pane::Details);
            }
            self.choices.open = Some(asked);
            self.choices.appear();
        }
        if is_text {
            self.open_form(Purpose::Answer {
                asked,
                topic: 0,
                writing: Writing::Own,
            });
        }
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
            Some(
                Area::Question
                    | Area::Options
                    | Area::Form
                    | Area::Settled
                    | Area::Pane(Pane::Details)
            )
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
        if matches!(key.code, KeyCode::PageUp | KeyCode::PageDown) {
            self.scroll_question_or_text(page(key.code));
            return Some(Vec::new());
        }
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
            KeyCode::Char('?' | 'q' | 'S' | 'P' | '<' | '>' | '+' | '-' | '=') => None,
            KeyCode::Tab | KeyCode::BackTab | KeyCode::Char('o' | 'b' | 'g' | 'm' | 'n') => {
                self.leave_choice();
                None
            }
            // The button for it stays visible beside the list.
            KeyCode::Char('i') if self.ideas.is_open() => {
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

    /// Scrolls the question, and after its end the approach below it.
    pub(super) fn scroll_question_or_text(&self, step: isize) {
        let Some(kept) = self.choosing() else {
            return;
        };
        let has_text = matches!(kept.asked, Asked::Approach(..)) && self.view() == View::Approach;
        if has_text && step < 0 && self.details_scroll.get() > 0 {
            return scroll(&self.details_scroll, step);
        }
        let place = || {
            let choice = &kept.choice;
            (choice.question_scroll.get(), choice.option_scroll.get())
        };
        let before = place();
        kept.choice.scroll(step);
        if has_text && step > 0 && place() == before {
            scroll(&self.details_scroll, step);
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

    pub(super) fn show_option_line(&mut self, line: usize) {
        if let Some(open) = self.choices.open
            && let Some(kept) = self.choices.get(open)
        {
            kept.choice.show_option_line(line);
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
    fn chosen(&mut self, asked: Asked, outcome: Outcome, follows: bool) -> Vec<Action> {
        let Some(kept) = self.choices.get(asked) else {
            return Vec::new();
        };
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
                asked,
                topic: position.unwrap_or_default(),
                writing,
            }),
            Outcome::Send => return self.send_answers(asked),
            Outcome::Leave => self.leave_choice(),
        }
        Vec::new()
    }

    /// Takes the text of the box.
    pub(super) fn answer_written(
        &mut self,
        asked: Asked,
        topic: usize,
        writing: Writing,
        text: &str,
    ) -> Vec<Action> {
        let Some(kept) = self.choices.get(asked) else {
            return Vec::new();
        };
        let outcome = kept.choice.write(topic, writing, text);
        // The key that closed the box must not send the rest.
        kept.choice.appear();
        self.chosen(asked, outcome, true)
    }

    /// What the user has written before in this place.
    pub(super) fn written(&self, asked: Asked, topic: usize, writing: Writing) -> &str {
        let mut kept = self.choices.kept.iter();
        let kept = kept.find(|kept| kept.asked == asked);
        kept.map_or("", |kept| kept.choice.text(topic, writing))
    }

    /// The texts for this question that the user has left without finishing them.
    pub fn unfinished(&self, kept: &Kept) -> Vec<(usize, Writing)> {
        let drafts = self.drafts.iter();
        let texts = drafts.filter_map(|draft| match draft.purpose {
            Purpose::Answer {
                asked,
                topic,
                writing,
            } if asked == kept.asked => Some((topic, writing)),
            _ => None,
        });
        texts.collect()
    }

    /// Whether something was chosen for the question of this work and not sent.
    pub fn has_choice(&self, work: AssignmentId) -> bool {
        self.has_chosen(|asked| asked.work() == Some(work))
    }

    /// The same for a single question.
    pub fn has_choice_for(&self, question: Asked) -> bool {
        self.has_chosen(|asked| asked == question)
    }

    fn has_chosen(&self, is_about: impl Fn(Asked) -> bool) -> bool {
        let mut kept = self.choices.kept.iter();
        kept.any(|kept| is_about(kept.asked) && !kept.is_sent && kept.choice.is_touched())
    }

    pub(super) fn has_choices(&self) -> bool {
        self.has_chosen(|_| true)
    }

    fn send_answers(&mut self, asked: Asked) -> Vec<Action> {
        let mut kept = self.choices.kept.iter();
        let Some(kept) = kept.find(|kept| kept.asked == asked) else {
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
        let answers = answers(&kept.choice);
        if let Asked::Approach(work, version) = asked
            && self.keeps_comment(work, version)
        {
            return Vec::new();
        }
        let sent = self.send(|path| match asked {
            Asked::Worker(assignment, question) => Command::Answer {
                assignment,
                question,
                answers,
            },
            Asked::Planner(question) => Command::AnswerPlanner {
                path,
                question,
                answers,
            },
            Asked::Idea(idea, question) => Command::AnswerIdea {
                path,
                idea,
                question,
                answers,
            },
            Asked::Approach(assignment, version) => Command::ApproveApproach {
                assignment,
                version,
                answers,
            },
        });
        if !sent.is_empty() {
            self.leave_choice();
            self.choice_sent(asked);
        }
        let decided = match asked {
            // The conversation shows the answer.
            Asked::Idea(..) => return sent,
            Asked::Approach(..) => Decided::ApproachApproved,
            Asked::Worker(..) | Asked::Planner(_) => Decided::Answered,
        };
        self.decided(decided, asked.target(), sent)
    }

    /// What was chosen for this question is on its way, so it is not lost.
    pub(super) fn choice_sent(&mut self, asked: Asked) {
        if let Some(kept) = self.choices.get(asked) {
            kept.is_sent = true;
        }
    }

    /// What the user has chosen for this question, also while the list is closed.
    pub(super) fn kept(&self, asked: Asked) -> Option<&Kept> {
        self.choices.kept.iter().find(|kept| kept.asked == asked)
    }

    /// Follows the questions: they change, are answered elsewhere, or are not visible any more.
    pub(super) fn check_choices(&mut self) {
        let here = self.work().map(|work| work.id);
        let is_here = |asked| match asked {
            Asked::Worker(work, _) | Asked::Approach(work, _) => {
                Some(work) == here && self.shown_question().is_none()
            }
            // It can be over while the user still writes.
            Asked::Planner(question) => self.open_question == Some(question),
            Asked::Idea(idea, _) => self.ideas.shows(idea),
        };
        let is_covered = self.as_graph || self.shown_proposal().is_some() || !self.shows_details();
        // An idea covers the panes itself.
        let is_covered = |asked| is_covered && !matches!(asked, Asked::Idea(..));
        let open = self.choosing().map(|kept| kept.asked);
        if open.is_none_or(|asked| !is_here(asked) || is_covered(asked)) {
            self.leave_choice();
        }
        let open = self.choices.open;
        for mut kept in std::mem::take(&mut self.choices.kept) {
            let is_open = open == Some(kept.asked);
            let over = self.answer_over(kept.asked).unwrap_or(OVER);
            if let Some(question) = self.waiting_question(kept.asked) {
                kept.choice.update(topics(kept.asked, &question));
            } else if is_open && (kept.asked.work().is_some() || self.form.is_some()) {
                if kept.over.is_none() {
                    self.notice = Some(over.into());
                }
                kept.over = Some(over);
            } else {
                if !kept.is_sent && kept.over.is_none() {
                    if kept.choice.is_touched() {
                        self.notice = Some(format!("{over}. Your choice was dropped"));
                    } else if is_open {
                        self.notice = Some(over.into());
                    }
                }
                if is_open {
                    self.leave_choice();
                }
                continue;
            }
            self.choices.kept.push(kept);
        }
        if self.choices.open.is_none() && self.shown_question().is_none() {
            self.open_question = None;
        }
    }

    /// Why an answer to this question cannot be sent any more.
    pub(super) fn answer_over(&self, asked: Asked) -> Option<&'static str> {
        match asked {
            Asked::Approach(work, version) => self.approach_over(work, version),
            Asked::Worker(..) | Asked::Planner(_) | Asked::Idea(..) => {
                self.waiting_question(asked).is_none().then_some(OVER)
            }
        }
    }
}

#[cfg(test)]
mod tests;
