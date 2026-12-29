//! Pictures in the terminal, with the graphics protocol of kitty.
//!
//! A picture is shown by placeholders, which are normal text. Each cell has the character
//! U+10EEEE, and marks above it that say which part of which picture it is. So a picture scrolls
//! and disappears with the text around it. See "Unicode placeholders" in
//! <https://sw.kovidgoyal.net/kitty/graphics-protocol/>.
//!
//! The number of a picture for the terminal has 32 bits. The lower 24 are the color of the text and
//! the same for everything that this process shows, see [`color`]. The highest 8 are a mark in the
//! cell. So nothing that changes the colors of a cell can lead to another picture, and the color of
//! the underline, which the protocol could use as well, stays free for links.

use crate::links::END;
use crate::notify::base64;
use crate::theme::{self, Color};
use ratatui::crossterm::event::{Event, KeyCode, KeyModifiers};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

const PLACEHOLDER: char = '\u{10eeee}';

/// Asks whether the terminal knows placeholders, in two ways. Nothing is stored or shown.
///
/// The first one is the query for features, which only new versions of kitty know. The second one
/// is a placement that all of them refuse because of the placeholders: with a parent, there can be
/// none. The error says so. A terminal without placeholders only misses the picture.
pub const QUERY: &str = "\x1b_Ga=q,i=1,e=T,U=1\x1b\\\x1b_Ga=p,U=1,i=1,P=1,Q=1\x1b\\";
/// What is in the error for the second one, in kitty, Ghostty and Rex.
const REFUSED: &str = "virtual placement cannot refer to a parent";

/// The protocol wants the data in parts of at most this size.
const PART: usize = 4096;

/// The marks for the numbers from 0 to 255, as ranges. From `rowcolumn-diacritics.txt` of kitty.
const MARKS: [(char, char); 75] = [
    ('\u{305}', '\u{305}'),
    ('\u{30d}', '\u{30e}'),
    ('\u{310}', '\u{310}'),
    ('\u{312}', '\u{312}'),
    ('\u{33d}', '\u{33f}'),
    ('\u{346}', '\u{346}'),
    ('\u{34a}', '\u{34c}'),
    ('\u{350}', '\u{352}'),
    ('\u{357}', '\u{357}'),
    ('\u{35b}', '\u{35b}'),
    ('\u{363}', '\u{36f}'),
    ('\u{483}', '\u{487}'),
    ('\u{592}', '\u{595}'),
    ('\u{597}', '\u{599}'),
    ('\u{59c}', '\u{5a1}'),
    ('\u{5a8}', '\u{5a9}'),
    ('\u{5ab}', '\u{5ac}'),
    ('\u{5af}', '\u{5af}'),
    ('\u{5c4}', '\u{5c4}'),
    ('\u{610}', '\u{617}'),
    ('\u{657}', '\u{65b}'),
    ('\u{65d}', '\u{65e}'),
    ('\u{6d6}', '\u{6dc}'),
    ('\u{6df}', '\u{6e2}'),
    ('\u{6e4}', '\u{6e4}'),
    ('\u{6e7}', '\u{6e8}'),
    ('\u{6eb}', '\u{6ec}'),
    ('\u{730}', '\u{730}'),
    ('\u{732}', '\u{733}'),
    ('\u{735}', '\u{736}'),
    ('\u{73a}', '\u{73a}'),
    ('\u{73d}', '\u{73d}'),
    ('\u{73f}', '\u{741}'),
    ('\u{743}', '\u{743}'),
    ('\u{745}', '\u{745}'),
    ('\u{747}', '\u{747}'),
    ('\u{749}', '\u{74a}'),
    ('\u{7eb}', '\u{7f1}'),
    ('\u{7f3}', '\u{7f3}'),
    ('\u{816}', '\u{819}'),
    ('\u{81b}', '\u{823}'),
    ('\u{825}', '\u{827}'),
    ('\u{829}', '\u{82d}'),
    ('\u{951}', '\u{951}'),
    ('\u{953}', '\u{954}'),
    ('\u{f82}', '\u{f83}'),
    ('\u{f86}', '\u{f87}'),
    ('\u{135d}', '\u{135f}'),
    ('\u{17dd}', '\u{17dd}'),
    ('\u{193a}', '\u{193a}'),
    ('\u{1a17}', '\u{1a17}'),
    ('\u{1a75}', '\u{1a7c}'),
    ('\u{1b6b}', '\u{1b6b}'),
    ('\u{1b6d}', '\u{1b73}'),
    ('\u{1cd0}', '\u{1cd2}'),
    ('\u{1cda}', '\u{1cdb}'),
    ('\u{1ce0}', '\u{1ce0}'),
    ('\u{1dc0}', '\u{1dc1}'),
    ('\u{1dc3}', '\u{1dc9}'),
    ('\u{1dcb}', '\u{1dcc}'),
    ('\u{1dd1}', '\u{1de6}'),
    ('\u{1dfe}', '\u{1dfe}'),
    ('\u{20d0}', '\u{20d1}'),
    ('\u{20d4}', '\u{20d7}'),
    ('\u{20db}', '\u{20dc}'),
    ('\u{20e1}', '\u{20e1}'),
    ('\u{20e7}', '\u{20e7}'),
    ('\u{20e9}', '\u{20e9}'),
    ('\u{20f0}', '\u{20f0}'),
    ('\u{2cef}', '\u{2cf1}'),
    ('\u{2de0}', '\u{2dff}'),
    ('\u{a66f}', '\u{a66f}'),
    ('\u{a67c}', '\u{a67d}'),
    ('\u{a6f0}', '\u{a6f1}'),
    ('\u{a8e0}', '\u{a8e5}'),
];

fn mark(number: u8) -> char {
    let mut marks = MARKS.iter().flat_map(|(first, last)| *first..=*last);
    marks.nth(number.into()).expect("there are 256 marks")
}

/// Shows a part of a picture in one cell.
pub fn placeholder(number: u8, row: u16, column: u16) -> String {
    let place = |place: u16| mark(place.try_into().unwrap_or(u8::MAX));
    [PLACEHOLDER, place(row), place(column), mark(number)]
        .iter()
        .collect()
}

pub fn is_placeholder(symbol: &str) -> bool {
    symbol.starts_with(PLACEHOLDER)
}

/// The lower part of the numbers of all pictures. Programs in the same terminal share them, so
/// each process has its own.
fn base() -> u32 {
    let mixed = std::process::id().wrapping_mul(0x9e37_79b1) >> 8;
    mixed.max(1)
}

/// The color that the text of every placeholder needs.
pub fn color() -> Color {
    theme::picture(base())
}

fn id(number: u8) -> u32 {
    u32::from(number) << 24 | base()
}

/// A picture that is scaled already.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    /// Four bytes for each pixel.
    pub rgba: Vec<u8>,
}

/// Gives a picture to the terminal, which shows nothing until there are placeholders.
pub fn send(number: u8, pixels: &Pixels, columns: u16, rows: u16) -> String {
    let data = base64(&pixels.rgba);
    let mut parts = data.as_bytes().chunks(PART).peekable();
    let (id, width, height) = (id(number), pixels.width, pixels.height);
    // `q=2` keeps the terminal from answering, because the answer would arrive like keys.
    let mut keys = format!("a=T,U=1,i={id},f=32,s={width},v={height},c={columns},r={rows},q=2,");
    let mut text = String::with_capacity(data.len() + data.len() / 256 + keys.len());
    while let Some(part) = parts.next() {
        let goes_on = u8::from(parts.peek().is_some());
        text.push_str(&format!("\x1b_G{keys}m={goes_on};"));
        text.extend(part.iter().map(|byte| char::from(*byte)));
        text.push_str("\x1b\\");
        keys = "q=2,".into();
    }
    text
}

/// Removes a picture from the terminal, with its data.
pub fn remove(number: u8) -> String {
    format!("\x1b_Ga=d,d=I,i={},q=2\x1b\\", id(number))
}

/// The highest number that a picture has had. A crash can happen anywhere, so what removes all
/// pictures must not need a lock.
#[derive(Debug, Clone, Default)]
pub struct Used(Arc<AtomicU8>);

impl Used {
    pub fn add(&self, number: u8) {
        self.0.fetch_max(number, Ordering::Relaxed);
    }

    /// Removes everything that was ever sent. Empty if this was nothing.
    pub fn end(&self) -> String {
        let numbers = 1..=self.0.load(Ordering::Relaxed);
        let removed: String = numbers.map(remove).collect();
        match removed.is_empty() {
            true => removed,
            // Ends a sequence that was cut off, which would swallow the first command.
            false => format!("{END}{removed}"),
        }
    }
}

/// How long the rest of an answer may take.
pub const PATIENCE: Duration = Duration::from_millis(100);
/// Answers are shorter. More than that are keys.
const LONGEST: usize = 300;

/// Finds the answers of the terminal among the keys. Crossterm does not know them, and reports
/// `ESC _ G` as alt+_ and G, and every other character as a key as well.
#[derive(Debug, Default)]
pub struct Answers {
    /// The keys that are or could be the start of an answer.
    held: Vec<Event>,
    text: String,
}

/// What came out of an event.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Sorted {
    /// These were no answer, and mean what they always do.
    pub events: Vec<Event>,
    /// The terminal has said whether it knows placeholders.
    pub answer: Option<bool>,
}

impl Answers {
    /// Whether something is held back that must not wait for longer than [`PATIENCE`].
    pub fn waits(&self) -> bool {
        !self.held.is_empty()
    }

    /// Takes the next event, or nothing if none has come in time.
    pub fn sort(&mut self, event: Option<Event>) -> Sorted {
        let Some(event) = event else {
            return self.give_back(None);
        };
        let Event::Key(key) = &event else {
            // The size of the window can change in between.
            return Sorted {
                events: vec![event],
                answer: None,
            };
        };
        let is_alt = key.modifiers == KeyModifiers::ALT;
        let is_plain = (key.modifiers - KeyModifiers::SHIFT).is_empty();
        match (self.held.len(), key.code) {
            (0, KeyCode::Char('_')) if is_alt => self.held.push(event),
            (0, _) => return self.give_back(Some(event)),
            (1, KeyCode::Char('G')) if is_plain => self.held.push(event),
            (2.., KeyCode::Char('\\')) if is_alt => {
                self.held.clear();
                let text = std::mem::take(&mut self.text);
                return Sorted {
                    events: Vec::new(),
                    answer: Some(knows_placeholders(&text)),
                };
            }
            (2..LONGEST, KeyCode::Char(character)) if is_plain => {
                self.text.push(character);
                self.held.push(event);
            }
            _ => return self.give_back(Some(event)),
        }
        Sorted::default()
    }

    fn give_back(&mut self, event: Option<Event>) -> Sorted {
        self.text.clear();
        let mut events = std::mem::take(&mut self.held);
        events.extend(event);
        Sorted {
            events,
            answer: None,
        }
    }
}

fn knows_placeholders(answer: &str) -> bool {
    let (keys, message) = answer.split_once(';').unwrap_or((answer, ""));
    let has = |wanted: &str| keys.split(',').any(|key| key == wanted);
    message.contains(REFUSED) || (message == "OK" && has("e=T") && has("U=1"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::KeyEvent;
    use ratatui::text::Span;

    /// The events that crossterm makes of these bytes.
    fn typed(text: &str) -> Vec<Event> {
        let mut events = Vec::new();
        let mut modifiers = KeyModifiers::NONE;
        for character in text.chars() {
            if character == '\x1b' {
                modifiers = KeyModifiers::ALT;
                continue;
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
    fn sort(events: Vec<Event>) -> (Vec<Event>, Vec<bool>) {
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
        // What Rex 1.0.1 answers. kitty has a few more words.
        let rex = "\x1b_Gi=1;EINVAL: virtual placement cannot refer to a parent\x1b\\";
        for (answer, expected) in [
            (rex, true),
            ("\x1b_Gi=1,e=T,U=1;OK\x1b\\", true),
            ("\x1b_Gi=1,e=T;OK\x1b\\", false),
            ("\x1b_Gi=1;EINVAL: dimensions required\x1b\\", false),
            ("\x1b_Gi=1;ENOENT: image not found\x1b\\", false),
        ] {
            let (keys, answers) = sort(typed(&format!("ab{answer}Cd")));
            assert_eq!((keys, answers), (typed("abCd"), vec![expected]), "{answer}");
        }
        let mut events = typed(rex);
        events.insert(9, Event::Resize(80, 24));
        assert_eq!(sort(events), (vec![Event::Resize(80, 24)], vec![true]));
    }

    #[test]
    fn keys_that_only_look_like_an_answer_are_not_lost() {
        let long = format!("\x1b_G{}", "a".repeat(2 * LONGEST));
        for text in ["\x1b_", "\x1b_x", "\x1b_G", "\x1b_Gi=1", "a\x1b\\b", &long] {
            assert_eq!(sort(typed(text)), (typed(text), Vec::new()), "{text:?}");
        }
        let mut events = typed("\x1b_Gi");
        events.push(Event::Key(KeyCode::Enter.into()));
        assert_eq!(sort(events.clone()), (events, Vec::new()));
    }

    #[test]
    fn a_picture_is_sent_in_parts_and_removed_at_the_end() {
        let used = Used::default();
        assert_eq!(used.end(), "", "other terminals never get a command");
        let pixels = Pixels {
            width: 40,
            height: 30,
            rgba: vec![7; 40 * 30 * 4],
        };
        used.add(2);
        let sent = send(2, &pixels, 5, 2);
        let parts: Vec<_> = sent.split_terminator("\x1b\\").collect();
        let id = 2 << 24 | base();
        let start = format!("\x1b_Ga=T,U=1,i={id},f=32,s=40,v=30,c=5,r=2,q=2,m=1;");
        assert!(parts[0].starts_with(&start), "{}", parts[0]);
        assert_eq!(parts.len(), 2);
        assert!(parts[1].starts_with("\x1b_Gq=2,m=0;"));
        let data = parts.iter().map(|part| part.split_once(';').unwrap().1);
        let data: Vec<_> = data.collect();
        assert_eq!(data[0].len(), PART);
        assert_eq!(data.concat(), base64(&pixels.rgba));
        assert!(
            used.end()
                .contains(&format!("\x1b_Ga=d,d=I,i={id},q=2\x1b\\"))
        );
    }

    #[test]
    fn a_placeholder_is_one_cell_for_every_picture() {
        let count = MARKS.iter().map(|(first, last)| (*first..=*last).count());
        assert_eq!(count.sum::<usize>(), 256);
        for number in [1, 2, 255] {
            let symbol = placeholder(number, 7, 29);
            assert_eq!(Span::raw(&symbol).width(), 1);
            assert_eq!(Span::raw(&symbol).styled_graphemes(color()).count(), 1);
            assert_eq!(symbol.chars().count(), 4);
        }
        assert_eq!(placeholder(2, 0, 1), "\u{10eeee}\u{305}\u{30d}\u{30e}");
    }
}
