//! Finds keywords, strings, comments and more in code.
//!
//! It knows neither colors nor a terminal nor diffs, so any client can use it. The code can come
//! from anybody and can be broken, so [`highlight`] gives up when a text is too long or takes too
//! much time.

mod guard;
mod language;
mod parse;

pub use language::Language;
use std::ops::Range;
use std::sync::mpsc;
use std::time::Duration;

/// Longer texts are not parsed, in bytes. Below it, a text needs some milliseconds.
pub const MAX_TEXT: usize = 100_000;
/// Longer lines have no tokens, in bytes. They were mostly written by a program.
pub const MAX_LINE: usize = 2_000;
/// Broken code can take much longer than usual, so parsing it stops after this time.
pub const MAX_TIME: Duration = Duration::from_millis(50 * SLOWNESS);
/// Nobody waits longer than this. The parser only sometimes looks at the time, and a few signs that
/// make no sense can keep it busy for seconds until then.
pub const MAX_WAIT: Duration = Duration::from_millis(250 * SLOWNESS);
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

fn find(
    language: Language,
    text: &str,
    enclosures: &'static [(&str, &str)],
    time: Duration,
) -> Option<Lines> {
    if text.len() > MAX_TEXT {
        return None;
    }
    // Loading a language takes time only once, so it does not count.
    language.load();
    let (sender, receiver) = mpsc::channel();
    let text = text.to_owned();
    let work = move || {
        let limit = parse::Limit::new(time);
        let tokens = parse::tokens(language, &text, enclosures, &limit);
        // Nobody may wait for it any more.
        let _ = sender.send(tokens.map(|tokens| by_line(&text, &tokens)));
    };
    std::thread::Builder::new().spawn(work).ok()?;
    receiver.recv_timeout(MAX_WAIT.max(time)).ok()?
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
