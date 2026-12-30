//! Finds the answers of the terminal among the keys.
//!
//! Crossterm 0.29 does not know them. It reports `ESC _` and `ESC ]` as alt+_ and alt+], `ESC \` as
//! alt+\, BEL as ctrl+g, and every other character as a key as well. An escape character at the end
//! of what it could read at once becomes the key esc.

use crate::graphics;
use choreographer_client::themes::is_bright;
use ratatui::crossterm::event::{Event, KeyCode, KeyModifiers};
use std::time::Duration;

/// Asks for the color of the background. A terminal that does not know it stays silent.
pub const ASK_BACKGROUND: &str = "\x1b]11;?\x1b\\";
/// How the answer begins, after `ESC ]`.
const BACKGROUND: &str = "11;";
/// Nobody types this after alt+], so it is never given back as keys.
const SURELY_BACKGROUND: &str = "11;rgb";

/// How long the rest of an answer may take.
pub const PATIENCE: Duration = Duration::from_millis(100);
/// Answers are shorter. More than that are keys.
const LONGEST: usize = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Whether the terminal knows placeholders for images.
    Previews(bool),
    /// Whether the background is light.
    Background(bool),
}

#[derive(Debug, Default)]
pub struct Answers {
    /// The keys that are or could be the start of an answer.
    held: Vec<Event>,
    /// Their characters after the start.
    text: String,
    is_background: bool,
}

/// What came out of an event.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Sorted {
    /// These were no answer, and mean what they always do.
    pub events: Vec<Event>,
    pub answer: Option<Answer>,
}

impl Answers {
    /// Whether something is held back that must not wait for longer than [`PATIENCE`].
    pub fn waits(&self) -> bool {
        !self.held.is_empty()
    }

    /// Takes the next event, or nothing if none has come in time.
    pub fn sort(&mut self, event: Option<Event>) -> Sorted {
        let Some(event) = event else {
            return Sorted {
                events: self.give_back(),
                answer: None,
            };
        };
        let Event::Key(key) = &event else {
            // The size of the window can change in between.
            return Sorted {
                events: vec![event],
                answer: None,
            };
        };
        let is_alt = key.modifiers == KeyModifiers::ALT;
        let is_control = key.modifiers == KeyModifiers::CONTROL;
        let is_plain = (key.modifiers - KeyModifiers::SHIFT).is_empty();
        if self.held.is_empty() {
            let KeyCode::Char(start @ ('_' | ']')) = key.code else {
                return Sorted {
                    events: vec![event],
                    answer: None,
                };
            };
            if !is_alt {
                return Sorted {
                    events: vec![event],
                    answer: None,
                };
            }
            self.is_background = start == ']';
            self.held.push(event);
            return Sorted::default();
        }
        let has_begun = match self.is_background {
            true => self.text.starts_with(BACKGROUND),
            false => self.held.len() > 1,
        };
        let is_cut = self.text.ends_with('\x1b');
        let character = match key.code {
            KeyCode::Char('\\') if has_begun && (is_alt || (is_plain && is_cut)) => {
                return self.finish();
            }
            KeyCode::Char('g') if has_begun && is_control && self.is_background => {
                return self.finish();
            }
            KeyCode::Esc if has_begun && is_plain && self.is_background && !is_cut => Some('\x1b'),
            KeyCode::Char(character) if is_plain && !is_cut && self.held.len() < LONGEST => {
                Some(character).filter(|_| has_begun || self.can_begin(character))
            }
            _ => None,
        };
        if let Some(character) = character {
            // The first character of an answer about images only says that it is one.
            if self.is_background || has_begun {
                self.text.push(character);
            }
            self.held.push(event);
            return Sorted::default();
        }
        // This key may be the start of an answer itself.
        let mut events = self.give_back();
        let sorted = self.sort(Some(event));
        events.extend(sorted.events);
        Sorted {
            events,
            answer: sorted.answer,
        }
    }

    fn can_begin(&self, character: char) -> bool {
        match self.is_background {
            true => BACKGROUND[self.text.len()..].starts_with(character),
            false => character == 'G',
        }
    }

    fn finish(&mut self) -> Sorted {
        self.held.clear();
        let text = std::mem::take(&mut self.text);
        let answer = match self.is_background {
            true => is_light(&text).map(Answer::Background),
            false => Some(Answer::Previews(graphics::knows_placeholders(&text))),
        };
        Sorted {
            events: Vec::new(),
            answer,
        }
    }

    /// What was held, unless it can only be an answer that was cut off.
    fn give_back(&mut self) -> Vec<Event> {
        let text = std::mem::take(&mut self.text);
        let mut held = std::mem::take(&mut self.held);
        if self.is_background && text.starts_with(SURELY_BACKGROUND) {
            // The key esc at its end can be from the user.
            let keys = usize::from(text.ends_with('\x1b'));
            held.drain(..held.len() - keys);
        }
        held
    }
}

/// Reads an answer such as `11;rgb:ffff/ffff/ffff`, with 1 to 4 digits for each color.
fn is_light(answer: &str) -> Option<bool> {
    let color = answer.trim_end_matches('\x1b').strip_prefix(BACKGROUND)?;
    // Some terminals add how opaque it is.
    let parts = color
        .strip_prefix("rgb:")
        .or_else(|| color.strip_prefix("rgba:"))?;
    let part = |text: &str| {
        let largest = match text.len() {
            digits @ 1..=4 => (1_u32 << (4 * digits)) - 1,
            _ => return None,
        };
        let value = u32::from_str_radix(text, 16).ok()?;
        Some(value as f32 / largest as f32)
    };
    let mut parts = parts.split('/').map(part);
    let mut next = || parts.next().flatten();
    Some(is_bright([next()?, next()?, next()?]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::KeyEvent;

    /// The events that crossterm makes of these bytes.
    fn typed(text: &str) -> Vec<Event> {
        let mut events = Vec::new();
        let mut modifiers = KeyModifiers::NONE;
        for mut character in text.chars() {
            if character == '\x1b' {
                modifiers = KeyModifiers::ALT;
                continue;
            }
            if character == '\x07' {
                character = 'g';
                modifiers |= KeyModifiers::CONTROL;
            }
            if character.is_uppercase() {
                modifiers |= KeyModifiers::SHIFT;
            }
            let key = KeyEvent::new(KeyCode::Char(character), modifiers);
            events.push(Event::Key(key));
            modifiers = KeyModifiers::NONE;
        }
        events
    }

    /// The keys that are left, and the answers.
    fn sort(events: Vec<Event>) -> (Vec<Event>, Vec<Answer>) {
        let (mut answers, mut left, mut found) = (Answers::default(), Vec::new(), Vec::new());
        for event in events.into_iter().map(Some).chain([None]) {
            let sorted = answers.sort(event);
            left.extend(sorted.events);
            found.extend(sorted.answer);
        }
        assert!(!answers.waits());
        (left, found)
    }

    #[test]
    fn an_answer_is_found_between_keys() {
        use Answer::{Background, Previews};
        // What Rex 1.0.1 answers. kitty has a few more words.
        let rex = "\x1b_Gi=1;EINVAL: virtual placement cannot refer to a parent\x1b\\";
        for (answer, expected) in [
            (rex, Previews(true)),
            ("\x1b_Gi=1,e=T,U=1;OK\x1b\\", Previews(true)),
            ("\x1b_Gi=1,e=T;OK\x1b\\", Previews(false)),
            (
                "\x1b_Gi=1;EINVAL: dimensions required\x1b\\",
                Previews(false),
            ),
            ("\x1b_Gi=1;ENOENT: image not found\x1b\\", Previews(false)),
            ("\x1b]11;rgb:1e1e/1e1e/2E2E\x1b\\", Background(false)),
            ("\x1b]11;rgb:efef/f1f1/f5f5\x07", Background(true)),
            ("\x1b]11;rgb:fb/f1/c7\x1b\\", Background(true)),
            ("\x1b]11;rgb:28/28/28\x07", Background(false)),
            ("\x1b]11;rgba:ffff/ffff/ffff/8080\x07", Background(true)),
        ] {
            let (keys, answers) = sort(typed(&format!("ab{answer}Cd")));
            assert_eq!((keys, answers), (typed("abCd"), vec![expected]), "{answer}");
        }
        let mut events = typed(rex);
        events.insert(9, Event::Resize(80, 24));
        let expected = (vec![Event::Resize(80, 24)], vec![Previews(true)]);
        assert_eq!(sort(events), expected);
    }

    #[test]
    fn keys_that_only_look_like_an_answer_are_not_lost() {
        let long = format!("\x1b_G{}", "a".repeat(2 * LONGEST));
        for text in [
            "\x1b_",
            "\x1b_x",
            "\x1b_G",
            "\x1b_Gi=1",
            "a\x1b\\b",
            &long,
            "\x1b]",
            "\x1b]x",
            "\x1b]11",
            "\x1b]11;a",
            "\x1b]\x07",
            "\x1b]\x1b\\",
        ] {
            assert_eq!(sort(typed(text)), (typed(text), Vec::new()), "{text:?}");
        }
        let mut events = typed("\x1b_Gi");
        events.push(Event::Key(KeyCode::Enter.into()));
        assert_eq!(sort(events.clone()), (events, Vec::new()));
        // The user presses alt+] just before the answer comes.
        let (keys, answers) = sort(typed("\x1b]\x1b]11;rgb:0/0/0\x07"));
        assert_eq!(keys, typed("\x1b]"));
        assert_eq!(answers, [Answer::Background(false)]);
    }

    #[test]
    fn an_answer_that_is_cut_off_never_becomes_keys() {
        let start = typed("\x1b]11;rgb:1e1e/1e");
        assert_eq!(sort(start.clone()), (Vec::new(), Vec::new()));
        let enter = Event::Key(KeyCode::Enter.into());
        let events = [start, vec![enter.clone()]].concat();
        assert_eq!(sort(events), (vec![enter], Vec::new()));
        // Crossterm has read everything up to the escape character at the end.
        let mut events = typed("\x1b]11;rgb:ff/ff/ff");
        events.push(Event::Key(KeyCode::Esc.into()));
        let esc = events.last().cloned().into_iter().collect::<Vec<_>>();
        assert_eq!(sort(events.clone()), (esc, Vec::new()));
        events.extend(typed("\\a"));
        assert_eq!(sort(events), (typed("a"), vec![Answer::Background(true)]));
    }
}
