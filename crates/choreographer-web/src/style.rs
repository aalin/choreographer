//! Colors for the output of `choreographer web`. Only the 16 colors of the terminal are used, so
//! that they fit light and dark themes, except for the black and white of a QR code.

use std::ffi::OsStr;
use std::io::{IsTerminal, stderr, stdout};

/// Whether the output gets colors. Each function returns its text unchanged when they are off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    on: bool,
}

impl Style {
    /// Colors for standard output, if it is a terminal.
    pub fn for_stdout() -> Self {
        Self::new(stdout().is_terminal())
    }

    /// Colors for standard error, if it is a terminal.
    pub fn for_stderr() -> Self {
        Self::new(stderr().is_terminal())
    }

    /// No colors at all.
    pub fn plain() -> Self {
        Self { on: false }
    }

    /// Colors, whatever the terminal is.
    #[cfg(test)]
    pub fn with_colors() -> Self {
        Self { on: true }
    }

    /// Whether the output has colors. A QR code is only drawn then, because it is made of colors.
    pub fn has_colors(self) -> bool {
        self.on
    }

    fn new(terminal: bool) -> Self {
        let no_color = std::env::var_os("NO_COLOR");
        let term = std::env::var_os("TERM");
        Self {
            on: colors_on(terminal, no_color.as_deref(), term.as_deref()),
        }
    }

    /// The code to enter on the page: bold and green.
    pub fn code(self, text: &str) -> String {
        self.paint("1;32", text)
    }

    /// An address, such as `http://localhost:7433`: cyan, so that it can be clicked.
    pub fn address(self, text: &str) -> String {
        self.paint("36", text)
    }

    /// A command to copy: cyan.
    pub fn command(self, text: &str) -> String {
        self.paint("36", text)
    }

    /// An explanation: dim.
    pub fn dim(self, text: &str) -> String {
        self.paint("2", text)
    }

    /// The prefix of an error: red.
    pub fn error(self, text: &str) -> String {
        self.paint("31", text)
    }

    /// A row of a QR code: white modules on black, in every theme, because 231 and 16 are the
    /// fixed colors of the 256. This is the inverse of the standard, so some scanners may not read
    /// it. The colors end with the row.
    pub fn qr_row(self, row: &str) -> String {
        if self.on {
            format!("\x1b[38;5;231m\x1b[48;5;16m{row}\x1b[0m")
        } else {
            row.to_string()
        }
    }

    fn paint(self, codes: &str, text: &str) -> String {
        if self.on {
            format!("\x1b[{codes}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }
}

/// Colors are on for a terminal, unless `NO_COLOR` is set to a value that is not empty, or `TERM`
/// is `dumb`.
fn colors_on(terminal: bool, no_color: Option<&OsStr>, term: Option<&OsStr>) -> bool {
    let no_color_set = no_color.is_some_and(|value| !value.is_empty());
    let dumb = term.is_some_and(|value| value == "dumb");
    terminal && !no_color_set && !dumb
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Removes the escape codes, so that a test can compare the words.
    fn strip(text: &str) -> String {
        let mut plain = String::new();
        let mut chars = text.chars();
        while let Some(character) = chars.next() {
            if character == '\x1b' {
                chars.by_ref().find(|&c| c == 'm');
            } else {
                plain.push(character);
            }
        }
        plain
    }

    #[test]
    fn colors_need_a_terminal_and_no_opt_out() {
        let xterm = Some(OsStr::new("xterm-256color"));
        assert!(colors_on(true, None, xterm));
        assert!(colors_on(true, Some(OsStr::new("")), xterm));
        assert!(!colors_on(false, None, xterm));
        assert!(!colors_on(true, Some(OsStr::new("1")), xterm));
        assert!(!colors_on(true, None, Some(OsStr::new("dumb"))));
    }

    #[test]
    fn plain_text_is_unchanged_and_styled_text_has_the_same_words() {
        let text = "Open the page on your device and enter this code: 123456";
        let plain = Style::plain();
        let on = Style { on: true };
        for styled in [
            plain.code(text),
            plain.address(text),
            plain.command(text),
            plain.dim(text),
            plain.error(text),
        ] {
            assert_eq!(styled, text);
        }
        let styled = [
            on.code(text),
            on.address(text),
            on.command(text),
            on.dim(text),
            on.error(text),
        ];
        for text_with_codes in styled {
            assert_ne!(text_with_codes, text);
            assert_eq!(strip(&text_with_codes), text);
        }
    }
}
