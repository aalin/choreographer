//! A list in which the user chooses answers to one question or a few related ones. It knows
//! nothing about who asks, and `view/choice.rs` draws it.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::ops::Range;
use std::time::{Duration, Instant};

/// One of the questions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Topic {
    /// Markdown, like all other texts here.
    pub question: String,
    /// A recommendation that is about no single option.
    pub note: Option<Mark>,
    pub options: Vec<Item>,
    /// Several options can be chosen together.
    pub multiple: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Item {
    pub title: String,
    pub explanation: Option<String>,
    /// Who recommends this, and why. The list starts at the first option with the most weight.
    pub marks: Vec<Mark>,
}

/// A recommendation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub by: Adviser,
    pub reason: Option<String>,
    /// The mark with the highest weight is where the list starts.
    pub weight: u8,
}

/// Who recommends something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Adviser {
    Planner,
    Worker,
    /// The agent of an idea.
    Agent,
}

/// What was chosen for one topic.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chosen {
    /// The indexes of the options.
    pub options: BTreeSet<usize>,
    /// An answer in own words, if it counts.
    pub own: Option<String>,
    pub comment: String,
}

/// A text that the user writes in a box of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Writing {
    Own,
    Comment,
}

/// What the mouse can reach in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    /// An option, or the own answer after the last one.
    Row(usize),
    /// One of the answers in the overview.
    Topic(usize),
    /// A place in the row of all questions, with the overview after the last one.
    Place(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The key means nothing here.
    Ignored,
    /// The list did something, or has refused it on purpose.
    Done,
    /// The key came too soon after the question to be meant for it.
    TooSoon,
    /// Nothing is chosen yet.
    Nothing,
    /// The user wants to write this about the current topic.
    Write(Writing),
    /// All answers are complete and the user sends them.
    Send,
    /// The user does something else. What was chosen stays.
    Leave,
}

#[derive(Debug, Default)]
struct State {
    cursor: usize,
    options: BTreeSet<usize>,
    /// The own answer counts. The text stays when the user chooses something else.
    has_own: bool,
    own: String,
    comment: String,
}

impl State {
    fn is_answered(&self) -> bool {
        self.has_own || !self.options.is_empty()
    }
}

#[derive(Debug)]
pub struct Choice {
    topics: Vec<Topic>,
    states: Vec<State>,
    /// After the last topic comes the overview.
    current: usize,
    /// Since when the current topic is there.
    since: Instant,
    /// How far the question is scrolled, and the current option if it is higher than its place.
    /// Drawing limits both.
    pub question_scroll: Cell<usize>,
    pub option_scroll: Cell<usize>,
    /// The first visible line of the options.
    pub top: Cell<usize>,
    /// How far each of them can be scrolled. Drawing sets it.
    pub question_hidden: Cell<usize>,
    pub option_hidden: Cell<usize>,
    /// How many lines of each are visible, so that no step skips any.
    pub question_room: Cell<usize>,
    pub option_room: Cell<usize>,
    /// The lines of each option, one after another.
    pub option_lines: RefCell<Vec<Range<usize>>>,
}

impl Choice {
    pub fn new(topics: Vec<Topic>) -> Self {
        let states = topics.iter().map(|topic| State {
            cursor: start(topic),
            ..State::default()
        });
        Self {
            states: states.collect(),
            topics,
            current: 0,
            since: Instant::now(),
            question_scroll: Cell::new(0),
            option_scroll: Cell::new(0),
            top: Cell::new(0),
            question_hidden: Cell::new(0),
            option_hidden: Cell::new(0),
            question_room: Cell::new(0),
            option_room: Cell::new(0),
            option_lines: RefCell::default(),
        }
    }

    /// Shows newer texts for the same questions, such as a recommendation that came later. What
    /// was chosen stays, and the current option does not move under the user's fingers.
    pub fn update(&mut self, topics: Vec<Topic>) {
        let is_same = |old: &Topic, new: &Topic| old.options.len() == new.options.len();
        let mut pairs = self.topics.iter().zip(&topics);
        if topics.len() == self.topics.len() && pairs.all(|(old, new)| is_same(old, new)) {
            self.topics = topics;
        }
    }

    /// The list appears, so the next keys may be meant for what was there before.
    pub fn appear(&mut self) {
        self.since = Instant::now();
    }

    /// As if the current topic had been there for this much longer.
    #[cfg(test)]
    pub fn pass(&mut self, time: Duration) {
        self.since -= time;
    }

    pub fn topics(&self) -> &[Topic] {
        &self.topics
    }

    /// The index of the current topic, and nothing in the overview.
    pub fn position(&self) -> Option<usize> {
        (self.current < self.topics.len()).then_some(self.current)
    }

    pub fn topic(&self) -> Option<&Topic> {
        self.topics.get(self.current)
    }

    /// The current row of the current topic. The own answer comes after the last option.
    pub fn cursor(&self) -> usize {
        self.states
            .get(self.current)
            .map_or(0, |state| state.cursor)
    }

    /// Whether this row of the current topic is chosen.
    pub fn is_chosen(&self, row: usize) -> bool {
        let (Some(topic), Some(state)) = (self.topic(), self.states.get(self.current)) else {
            return false;
        };
        state.options.contains(&row) || row == topic.options.len() && state.has_own
    }

    /// What the user has written about a topic, also if it does not count now.
    pub fn text(&self, topic: usize, writing: Writing) -> &str {
        let state = self.states.get(topic);
        state.map_or("", |state| match writing {
            Writing::Own => &state.own,
            Writing::Comment => &state.comment,
        })
    }

    /// What is chosen for a topic, if it is answered.
    pub fn chosen(&self, topic: usize) -> Option<Chosen> {
        let state = self.states.get(topic).filter(|state| state.is_answered())?;
        Some(Chosen {
            options: state.options.clone(),
            own: state.has_own.then(|| state.own.clone()),
            comment: state.comment.clone(),
        })
    }

    /// Whether something would be lost with the list.
    pub fn is_touched(&self) -> bool {
        let mut states = self.states.iter();
        states
            .any(|state| state.is_answered() || !state.own.is_empty() || !state.comment.is_empty())
    }

    /// Whether enter sends the answers, and does not only lead on.
    pub fn sends(&self) -> bool {
        self.topics.len() == 1 || self.position().is_none() && self.unanswered().is_none()
    }

    fn unanswered(&self) -> Option<usize> {
        self.states.iter().position(|state| !state.is_answered())
    }

    /// Reacts to a key. Those that send or lead on do nothing if the question has appeared less
    /// than `caution` ago. Choosing is harmless, because the user sees it before sending it.
    pub fn key(&mut self, key: KeyEvent, caution: Duration) -> Outcome {
        if !key.modifiers.difference(KeyModifiers::SHIFT).is_empty() {
            return Outcome::Ignored;
        }
        match key.code {
            KeyCode::Esc => return Outcome::Leave,
            KeyCode::Enter => {
                if self.since.elapsed() < caution {
                    // A key that is held down repeats itself.
                    self.appear();
                    return Outcome::TooSoon;
                }
                return self.enter();
            }
            KeyCode::PageDown => self.scroll(10),
            KeyCode::PageUp => self.scroll(-10),
            KeyCode::Left | KeyCode::Char('h') | KeyCode::Backspace => self.go_back(),
            KeyCode::Right | KeyCode::Char('l') if self.position().is_some() => {
                self.go_to((self.current + 1).min(self.last()));
            }
            KeyCode::Down | KeyCode::Char('j') => self.move_by(1),
            KeyCode::Up | KeyCode::Char('k') => self.move_by(-1),
            KeyCode::Char(' ') if self.position().is_some() => return self.choose(self.cursor()),
            KeyCode::Char('c') if self.position().is_some() => {
                return Outcome::Write(Writing::Comment);
            }
            KeyCode::Char(digit @ '1'..='9') => {
                let row = digit as usize - '1' as usize;
                return match self.position() {
                    Some(_) => self.choose(row),
                    None => self.click(Spot::Topic(row)),
                };
            }
            _ => return Outcome::Ignored,
        }
        Outcome::Done
    }

    pub fn click(&mut self, spot: Spot) -> Outcome {
        match spot {
            Spot::Row(row) => return self.choose(row),
            Spot::Topic(topic) if topic < self.topics.len() => self.go_to(topic),
            Spot::Place(place) if place <= self.last() => self.go_to(place),
            Spot::Topic(_) | Spot::Place(_) => {}
        }
        Outcome::Done
    }

    /// The last place that right leads to. One question needs no overview.
    fn last(&self) -> usize {
        match self.topics.len() {
            1 => 0,
            count => count,
        }
    }

    fn go_to(&mut self, place: usize) {
        if place != self.current {
            self.current = place;
            self.appear();
            for cell in [&self.question_scroll, &self.option_scroll, &self.top] {
                cell.set(0);
            }
        }
    }

    pub fn go_back(&mut self) {
        self.go_to(self.current.saturating_sub(1));
    }

    /// Moves to the option above or below.
    pub fn move_by(&mut self, step: isize) {
        let Some(topic) = self.topics.get(self.current) else {
            return self.scroll(step);
        };
        let last = topic.options.len();
        let state = &mut self.states[self.current];
        let moved = state.cursor.saturating_add_signed(step).min(last);
        if moved != state.cursor {
            state.cursor = moved;
            self.option_scroll.set(0);
        }
    }

    /// Scrolls the question, and then the current option if that is higher than its place.
    pub fn scroll(&self, step: isize) {
        let question = (
            &self.question_scroll,
            &self.question_hidden,
            &self.question_room,
        );
        let option = (&self.option_scroll, &self.option_hidden, &self.option_room);
        let order = if step > 0 {
            [question, option]
        } else {
            [option, question]
        };
        for (position, hidden, room) in order {
            let before = position.get();
            let most = room.get().max(1) as isize;
            let step = step.clamp(-most, most);
            position.set(before.saturating_add_signed(step).min(hidden.get()));
            if position.get() != before {
                return;
            }
        }
    }

    /// Shows a line of the options at the top. The current option stays visible, so another one
    /// becomes the current one if that has to be.
    pub fn show_option_line(&mut self, line: usize) {
        let Some(state) = self.states.get_mut(self.current) else {
            // The overview has no current row.
            self.option_scroll.set(line);
            return;
        };
        let lines = self.option_lines.borrow();
        let room = self.option_room.get().max(1);
        let count = lines.last().map_or(0, |last| last.end);
        let line = line.min(count.saturating_sub(room));
        let is_inside =
            |index: &usize| line <= lines[*index].start && lines[*index].end <= line + room;
        let inside = (0..lines.len()).filter(is_inside);
        let closest = inside.min_by_key(|index| index.abs_diff(state.cursor));
        let at = lines.partition_point(|lines| lines.end <= line);
        let (row, scroll) = match lines.get(at) {
            // Only a part of an option fits.
            Some(option) if line + room <= option.end && option.len() > room => {
                (at, line - option.start)
            }
            _ => (closest.unwrap_or(at + 1), 0),
        };
        if row < lines.len() {
            state.cursor = row;
        }
        self.option_scroll.set(scroll);
        self.top.set(line);
    }

    /// Chooses a row, or switches it on or off if several can be chosen.
    fn choose(&mut self, row: usize) -> Outcome {
        let Some(topic) = self.topics.get(self.current) else {
            return Outcome::Done;
        };
        if row > topic.options.len() {
            return Outcome::Done;
        }
        let state = &mut self.states[self.current];
        if state.cursor != row {
            state.cursor = row;
            self.option_scroll.set(0);
        }
        if row == topic.options.len() {
            return Outcome::Write(Writing::Own);
        }
        if !topic.multiple {
            state.options = [row].into();
            state.has_own = false;
        } else if !state.options.remove(&row) {
            state.options.insert(row);
        }
        Outcome::Done
    }

    fn enter(&mut self) -> Outcome {
        let Some(topic) = self.topics.get(self.current) else {
            return match self.unanswered() {
                None => Outcome::Send,
                Some(topic) => {
                    self.go_to(topic);
                    Outcome::Nothing
                }
            };
        };
        let state = &self.states[self.current];
        let is_own = state.cursor == topic.options.len();
        if topic.multiple {
            if !state.is_answered() {
                return match is_own {
                    true => Outcome::Write(Writing::Own),
                    false => Outcome::Nothing,
                };
            }
        } else if self.choose(self.cursor()) == Outcome::Write(Writing::Own) {
            return Outcome::Write(Writing::Own);
        }
        self.go_on()
    }

    /// Where enter leads as soon as the current question has an answer: to the next place, or to
    /// the overview if no other question is without an answer.
    pub fn next(&self) -> usize {
        let mut states = self.states.iter().enumerate();
        match states.all(|(index, state)| index == self.current || state.is_answered()) {
            true => self.topics.len(),
            false => self.current + 1,
        }
    }

    /// Leaves the current question, which has an answer now.
    fn go_on(&mut self) -> Outcome {
        if self.topics.len() == 1 {
            return Outcome::Send;
        }
        self.go_to(self.next());
        Outcome::Done
    }

    /// Takes a text from the box. An empty one removes what was there.
    pub fn write(&mut self, topic: usize, writing: Writing, text: &str) -> Outcome {
        let text = text.trim();
        let (Some(about), Some(state)) = (self.topics.get(topic), self.states.get_mut(topic))
        else {
            return Outcome::Done;
        };
        match writing {
            Writing::Comment => {
                text.clone_into(&mut state.comment);
                return Outcome::Done;
            }
            Writing::Own => text.clone_into(&mut state.own),
        }
        state.has_own = !text.is_empty();
        state.cursor = about.options.len();
        if about.multiple || text.is_empty() {
            return Outcome::Done;
        }
        state.options.clear();
        self.go_to(topic);
        self.go_on()
    }
}

/// Where the list starts: at what is recommended with the most weight.
fn start(topic: &Topic) -> usize {
    let mut best = (0, 0);
    for (index, option) in topic.options.iter().enumerate() {
        let weight = option.marks.iter().map(|mark| mark.weight).max();
        if weight.unwrap_or(0) > best.0 {
            best = (weight.unwrap_or(0), index);
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn topic(options: &[&str], multiple: bool) -> Topic {
        let options = options.iter().map(|title| Item {
            title: (*title).into(),
            ..Item::default()
        });
        Topic {
            question: "Which?".into(),
            options: options.collect(),
            multiple,
            ..Topic::default()
        }
    }

    fn press(choice: &mut Choice, code: KeyCode) -> Outcome {
        choice.key(code.into(), Duration::ZERO)
    }

    fn options(choice: &Choice, topic: usize) -> Vec<usize> {
        let chosen = choice.chosen(topic).unwrap_or_default();
        chosen.options.into_iter().collect()
    }

    #[test]
    fn arrows_move_numbers_choose_and_only_enter_sends() {
        let mut choice = Choice::new(vec![topic(&["a", "b", "c"], false)]);
        assert_eq!(press(&mut choice, KeyCode::Up), Outcome::Done);
        assert_eq!(press(&mut choice, KeyCode::Down), Outcome::Done);
        assert_eq!((choice.cursor(), choice.chosen(0)), (1, None));
        assert_eq!(press(&mut choice, KeyCode::Char('3')), Outcome::Done);
        assert_eq!((choice.cursor(), options(&choice, 0)), (2, vec![2]));
        assert_eq!(press(&mut choice, KeyCode::Char('9')), Outcome::Done);
        assert_eq!(options(&choice, 0), [2]);
        assert_eq!(choice.click(Spot::Row(0)), Outcome::Done);
        assert_eq!(press(&mut choice, KeyCode::Down), Outcome::Done);
        assert_eq!(press(&mut choice, KeyCode::Enter), Outcome::Send);
        assert_eq!(options(&choice, 0), [1], "enter takes the current one");
        assert_eq!(press(&mut choice, KeyCode::Esc), Outcome::Leave);
        assert_eq!(options(&choice, 0), [1]);
        assert_eq!(press(&mut choice, KeyCode::Char('x')), Outcome::Ignored);
    }

    #[test]
    fn enter_does_nothing_just_after_the_question_has_appeared() {
        let mut choice = Choice::new(vec![topic(&["a"], false), topic(&["b"], false)]);
        // Longer than any test takes.
        let caution = Duration::from_secs(3600);
        for _ in 0..3 {
            assert_eq!(choice.key(KeyCode::Enter.into(), caution), Outcome::TooSoon);
            choice.pass(caution / 2);
        }
        assert_eq!(choice.chosen(0), None);
        choice.pass(caution);
        assert_eq!(choice.key(KeyCode::Enter.into(), caution), Outcome::Done);
        // The next question has just appeared, too.
        assert_eq!(choice.key(KeyCode::Enter.into(), caution), Outcome::TooSoon);
        assert_eq!((choice.position(), choice.chosen(1)), (Some(1), None));
    }

    #[test]
    fn several_options_are_switched_on_and_off() {
        let mut choice = Choice::new(vec![topic(&["a", "b"], true)]);
        assert_eq!(press(&mut choice, KeyCode::Enter), Outcome::Nothing);
        press(&mut choice, KeyCode::Char(' '));
        press(&mut choice, KeyCode::Char('2'));
        assert_eq!(options(&choice, 0), [0, 1]);
        choice.click(Spot::Row(0));
        assert_eq!(options(&choice, 0), [1]);
        let own = Outcome::Write(Writing::Own);
        assert_eq!(press(&mut choice, KeyCode::Char('3')), own);
        assert_eq!(choice.write(0, Writing::Own, " c "), Outcome::Done);
        assert_eq!(choice.chosen(0).unwrap().own.as_deref(), Some("c"));
        assert_eq!(options(&choice, 0), [1], "both count");
        assert_eq!(press(&mut choice, KeyCode::Enter), Outcome::Send);
        choice.write(0, Writing::Own, "");
        assert_eq!(choice.chosen(0).unwrap().own, None);
    }

    #[test]
    fn an_own_answer_replaces_the_option_and_the_other_way_round() {
        let mut choice = Choice::new(vec![topic(&["a"], false)]);
        press(&mut choice, KeyCode::Char('1'));
        press(&mut choice, KeyCode::Down);
        let own = Outcome::Write(Writing::Own);
        assert_eq!(press(&mut choice, KeyCode::Enter), own);
        assert_eq!(choice.write(0, Writing::Own, "mine"), Outcome::Send);
        let chosen = choice.chosen(0).unwrap();
        assert_eq!((chosen.options.len(), chosen.own), (0, Some("mine".into())));
        press(&mut choice, KeyCode::Char('1'));
        assert_eq!(choice.chosen(0).unwrap().own, None);
        assert_eq!(choice.text(0, Writing::Own), "mine", "it is not lost");
    }

    #[test]
    fn several_questions_end_with_an_overview() {
        let topics = vec![
            topic(&["a", "b"], false),
            topic(&["c"], true),
            topic(&[], false),
        ];
        let mut choice = Choice::new(topics);
        assert!(!choice.sends());
        press(&mut choice, KeyCode::Char('2'));
        let comment = Outcome::Write(Writing::Comment);
        assert_eq!(press(&mut choice, KeyCode::Char('c')), comment);
        choice.write(0, Writing::Comment, "soon");
        press(&mut choice, KeyCode::Enter);
        assert_eq!(choice.position(), Some(1));
        press(&mut choice, KeyCode::Left);
        assert_eq!((choice.position(), choice.cursor()), (Some(0), 1));
        // The overview is there before all is answered, but does not send.
        for _ in 0..5 {
            press(&mut choice, KeyCode::Right);
        }
        assert_eq!((choice.position(), choice.sends()), (None, false));
        assert_eq!(press(&mut choice, KeyCode::Enter), Outcome::Nothing);
        assert_eq!(choice.position(), Some(1));
        press(&mut choice, KeyCode::Char('1'));
        press(&mut choice, KeyCode::Enter);
        let own = Outcome::Write(Writing::Own);
        assert_eq!(press(&mut choice, KeyCode::Enter), own);
        assert_eq!(choice.write(2, Writing::Own, "x"), Outcome::Done);
        assert_eq!((choice.position(), choice.sends()), (None, true));
        // A change leads back at once, because everything else is answered.
        press(&mut choice, KeyCode::Char('1'));
        assert_eq!(choice.position(), Some(0));
        press(&mut choice, KeyCode::Enter);
        assert_eq!(choice.position(), None);
        assert_eq!(press(&mut choice, KeyCode::Enter), Outcome::Send);
        assert_eq!(choice.chosen(0).unwrap().comment, "soon");
    }

    #[test]
    fn the_list_starts_at_what_is_recommended_and_stays_there() {
        let mark = |weight| Mark {
            by: Adviser::Worker,
            reason: Some("Good".into()),
            weight,
        };
        let mut topic = topic(&["a", "b", "c"], false);
        topic.options[1].marks.push(mark(1));
        let mut choice = Choice::new(vec![topic.clone()]);
        assert_eq!((choice.cursor(), choice.is_touched()), (1, false));
        topic.options[2].marks.push(mark(2));
        choice.update(vec![topic.clone()]);
        assert_eq!(choice.cursor(), 1, "it does not move under the fingers");
        assert_eq!(choice.topics()[0], topic);
        assert_eq!(Choice::new(vec![topic]).cursor(), 2);
    }
}
