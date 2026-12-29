//! Puts text into the clipboard of the user.
//!
//! The terminal does it, with the sequence OSC 52. It is at the machine where the user sits, also
//! over SSH, where a program such as `pbcopy` would reach another clipboard. What each terminal
//! allows is in `docs/quirks.md`. No terminal says if it worked.
//!
//! Only `arrival.rs` reads the clipboard, and only when the user pastes an image.

use crate::links::is_unsafe;
use crate::notify::base64;

/// The most bytes that are copied. All terminals that we know take this in one piece.
pub const LIMIT: usize = 100_000;

/// The text without anything that could control a terminal or show text in another order. A line
/// break at the end would let a shell run the last command at once.
pub fn clean(text: &str) -> String {
    let marks = ['\u{61c}', '\u{200e}', '\u{200f}'];
    let is_removed = |c| (is_unsafe(c) && !matches!(c, '\n' | '\t')) || marks.contains(&c);
    let text = text.replace(is_removed, "");
    text.trim_end_matches('\n').into()
}

/// What tells the terminal to copy a text that is clean.
pub fn sequence(text: &str) -> String {
    format!("\x1b]52;c;{}\x1b\\", base64(text.as_bytes()))
}

/// How much a text is, such as "3 lines".
pub fn size(text: &str) -> String {
    let (count, unit) = match text.lines().count() {
        0 | 1 => (text.chars().count(), "character"),
        lines => (lines, "line"),
    };
    let end = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{end}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sequence_sets_the_clipboard_and_never_reads_it() {
        assert_eq!(sequence("a\n\tb"), "\x1b]52;c;YQoJYg==\x1b\\");
        assert_eq!(sequence("日本"), "\x1b]52;c;5pel5pys\x1b\\");
        // A question mark alone would ask for the content.
        assert_eq!(sequence("?"), "\x1b]52;c;Pw==\x1b\\");
    }

    #[test]
    fn what_could_do_harm_is_removed() {
        let text = "a\x1b[31mb\x07\r\n\tc\u{9b}d\u{202e}e\u{2066}f\u{200f}g\u{7f}\0\n\n";
        assert_eq!(clean(text), "a[31mb\n\tcdefg");
        assert_eq!(clean("👩\u{200d}👧 日本 é"), "👩\u{200d}👧 日本 é");
        assert_eq!(clean("\n\n"), "");
    }

    #[test]
    fn the_size_is_counted_in_what_the_user_sees() {
        assert_eq!(size("é"), "1 character");
        assert_eq!(size("cargo"), "5 characters");
        assert_eq!(size("a\n\nb"), "3 lines");
    }
}
