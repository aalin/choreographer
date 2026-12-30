//! Finds keywords, strings, comments and more in code.
//!
//! It knows neither colors nor a terminal, so any client can use it. [`marks`] does the same for the
//! lines of a diff. The code can come from anybody and can be broken, so [`highlight`] gives up when a
//! text is too long or takes too much time.

mod definitions;
mod guard;
mod language;
pub mod marks;
mod parse;

pub use definitions::{Definition, DefinitionKind};
pub use language::Language;
use std::ops::Range;
use std::sync::mpsc;
use std::time::Duration;

/// Longer texts are not parsed, in bytes. Below it, a text needs some milliseconds.
pub const MAX_TEXT: usize = 100_000;
/// The same for [`definitions`]. It matters most in long files, and nobody waits for it.
pub const MAX_DEFINITIONS_TEXT: usize = 1_000_000;
/// Longer lines have no tokens, in bytes. They were mostly written by a program.
pub const MAX_LINE: usize = 2_000;
/// Broken code can take much longer than usual, so parsing it stops after this time.
pub const MAX_TIME: Duration = Duration::from_millis(50 * SLOWNESS);
/// Nobody waits longer than this. The parser only sometimes looks at the time, and a few signs that
/// make no sense can keep it busy for seconds until then.
pub const MAX_WAIT: Duration = Duration::from_millis(250 * SLOWNESS);
/// The same as [`MAX_TIME`] and [`MAX_WAIT`] for [`definitions`].
const DEFINITIONS_TIME: Duration = Duration::from_millis(1_000 * SLOWNESS);
const DEFINITIONS_WAIT: Duration = Duration::from_millis(2_000 * SLOWNESS);
/// Without optimization, the grammars need much longer. Tests also run while the computer is busy.
const SLOWNESS: u64 = if cfg!(debug_assertions) { 20 } else { 1 };

/// What a part of the code is. Everything else, such as variables and operators, has no kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Keyword,
    String,
    /// A number, or something else that stands for itself, such as `true`.
    Literal,
    Comment,
    Type,
    Function,
    /// A key in data, or a field.
    Property,
    /// The name of an HTML element.
    Tag,
    Attribute,
    Title,
}

/// Kinds with the same color, because few colors stay calm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    Keyword,
    Literal,
    Comment,
    Type,
    Name,
}

impl Kind {
    pub fn group(self) -> Group {
        match self {
            Self::Keyword | Self::Tag => Group::Keyword,
            Self::String | Self::Literal => Group::Literal,
            Self::Comment => Group::Comment,
            Self::Type | Self::Attribute => Group::Type,
            Self::Function | Self::Property | Self::Title => Group::Name,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// The bytes in the line. They never split a character.
    pub range: Range<usize>,
    pub kind: Kind,
}

/// The tokens of each line, in their order. They do not overlap.
pub type Lines = Vec<Vec<Token>>;

/// Finds the tokens of a complete text. Returns nothing if that would take too long.
pub fn highlight(language: Language, text: &str) -> Option<Lines> {
    find(language, text, &[], MAX_TIME)
}

/// Like [`highlight`], for some lines out of the middle of a file. They can start inside a comment
/// or a string. This is only noticed if it ends in these lines, and if they make more sense then.
pub fn highlight_part(language: Language, text: &str) -> Option<Lines> {
    find(language, text, language.enclosures(), MAX_TIME)
}

/// Finds the functions, methods and types of a complete text, in the order in which they start.
/// Broken code can have fewer. Returns nothing if that would take too long, or for a language in
/// which it does not know them, see [`Language::has_definitions`].
pub fn definitions(language: Language, text: &str) -> Option<Vec<Definition>> {
    if text.len() > MAX_DEFINITIONS_TEXT || !language.has_definitions() {
        return None;
    }
    let (time, wait) = (DEFINITIONS_TIME, DEFINITIONS_WAIT);
    in_time(language, text, time, wait, move |text, limit| {
        definitions::definitions(language, text, limit)
    })
}

fn find(
    language: Language,
    text: &str,
    enclosures: &'static [(&str, &str)],
    time: Duration,
) -> Option<Lines> {
    if text.len() > MAX_TEXT {
        return None;
    }
    in_time(
        language,
        text,
        time,
        MAX_WAIT.max(time),
        move |text, limit| {
            let tokens = parse::tokens(language, text, enclosures, limit)?;
            Some(by_line(text, &tokens))
        },
    )
}

/// Does something with a text in a thread, and gives up when it takes too long.
fn in_time<T: Send + 'static>(
    language: Language,
    text: &str,
    time: Duration,
    wait: Duration,
    work: impl FnOnce(&str, &parse::Limit) -> Option<T> + Send + 'static,
) -> Option<T> {
    // Loading a language takes time only once, so it does not count.
    language.load();
    let (sender, receiver) = mpsc::channel();
    let text = text.to_owned();
    let work = move || {
        // Nobody may wait for it any more.
        let _ = sender.send(work(&text, &parse::Limit::new(time)));
    };
    std::thread::Builder::new().spawn(work).ok()?;
    receiver.recv_timeout(wait).ok()?
}

fn by_line(text: &str, tokens: &[Token]) -> Lines {
    let mut lines = Lines::new();
    let mut start = 0;
    let mut first = 0;
    for line in text.split('\n') {
        let end = start + line.len();
        while tokens.get(first).is_some_and(|t| t.range.end <= start) {
            first += 1;
        }
        let inside = tokens[first..].iter().take_while(|t| t.range.start < end);
        let inside = inside
            .filter(|_| (1..=MAX_LINE).contains(&line.len()))
            .map(|token| Token {
                range: token.range.start.max(start) - start..token.range.end.min(end) - start,
                kind: token.kind,
            });
        lines.push(inside.collect());
        start = end + 1;
    }
    lines
}

#[cfg(test)]
mod tests;
