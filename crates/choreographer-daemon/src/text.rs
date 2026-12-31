//! Makes the texts of agents and commands safe for a terminal, and short enough to send them to
//! clients. The files of a run keep everything.

use choreographer_core::activity::Output;
use std::collections::VecDeque;
use unicode_segmentation::UnicodeSegmentation;

/// How much of a result is kept, and how much of a changed file: lines and bytes at the start, and
/// the same at the end.
const START: (usize, usize) = (120, 10_000);
const END: (usize, usize) = (80, 6_000);
/// A longer line loses its middle. In bytes, with what is kept at its start and at its end.
const LINE: usize = 1000;
const LINE_START: usize = 700;
const LINE_END: usize = 200;
/// How much is kept of what a tool was used on, such as a long script. The same for errors.
const TARGET: [(usize, usize); 2] = [(40, 3_000), (10, 1_000)];
/// Characters of the name of a connected agent.
const MAX_NAME: usize = 60;
/// Only a mistake makes a message longer than this.
const MESSAGE: [(usize, usize); 2] = [(1_000, 40_000), (200, 10_000)];

/// The name of a connected agent as one short line, which cannot end the quotes around it. Empty
/// if it has none.
pub fn label(name: &str) -> String {
    let name = clean(name).replace('"', "'");
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    name.chars()
        .take(MAX_NAME)
        .collect::<String>()
        .trim()
        .into()
}

/// Removes everything that could control the terminal: escape sequences with their content, other
/// control characters, and those that change the direction of the text around them. Only line
/// breaks stay. Of a line that was written several times, such as a progress bar, the last version
/// stays.
pub fn clean(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    // Where the current line starts, and whether the next character replaces it.
    let (mut start, mut is_over) = (0, false);
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        let mut sequence = match character {
            '\n' => {
                result.push('\n');
                (start, is_over) = (result.len(), false);
                continue;
            }
            '\r' => {
                is_over = true;
                continue;
            }
            '\u{1b}' => match characters.next_if(|c| *c != '\n' && *c != '\u{1b}') {
                Some('[') => Sequence::Control,
                Some(']' | 'P' | 'X' | '^' | '_') => Sequence::Text,
                // Such as `ESC ( B`, which has more characters before its last one.
                Some(' '..='/') => Sequence::Short,
                _ => continue,
            },
            '\u{9b}' => Sequence::Control,
            '\u{90}' | '\u{98}' | '\u{9d}'..='\u{9f}' => Sequence::Text,
            '\t' => {
                replace_line(&mut result, start, &mut is_over);
                result.push_str("    ");
                continue;
            }
            character if is_unsafe(character) => continue,
            character => {
                replace_line(&mut result, start, &mut is_over);
                result.push(character);
                continue;
            }
        };
        // A sequence without an end must not hide everything after its line.
        while let Some(next) = characters.next_if(|c| *c != '\n') {
            if sequence.ends_with(next) {
                break;
            }
            if next == '\u{1b}' {
                // Either the first half of the end, or something new begins.
                if characters.next_if_eq(&'\\').is_some() {
                    break;
                }
                sequence = match characters.next_if(|c| *c != '\n') {
                    Some('[') => Sequence::Control,
                    Some(']' | 'P' | 'X' | '^' | '_') => Sequence::Text,
                    Some(' '..='/') => Sequence::Short,
                    _ => break,
                };
            }
        }
    }
    result
}

fn replace_line(result: &mut String, start: usize, is_over: &mut bool) {
    if std::mem::take(is_over) {
        result.truncate(start);
    }
}

/// What comes after the beginning of an escape sequence.
#[derive(Clone, Copy)]
enum Sequence {
    /// Parameters and a letter, such as a color.
    Control,
    /// A text for the terminal, such as a title, a link or something for the clipboard.
    Text,
    Short,
}

impl Sequence {
    fn ends_with(self, character: char) -> bool {
        match self {
            Self::Control => matches!(character, '@'..='~'),
            Self::Text => matches!(character, '\u{7}' | '\u{9c}'),
            Self::Short => matches!(character, '0'..='~'),
        }
    }
}

fn is_unsafe(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{61c}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{feff}' | '\u{2028}' | '\u{2029}'
        )
        || matches!(character, '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}')
}

/// Cleans the output of a tool or a command, and shortens it.
pub fn output(text: &str) -> Output {
    let text = clean(text);
    let text = text.trim_start_matches('\n').trim_end();
    if text.is_empty() {
        return Output::default();
    }
    let (start, left_out, end) = middle(text.split('\n').collect(), [START, END], |line| {
        line.len().min(LINE)
    });
    let cut = |lines: Vec<&str>| lines.into_iter().map(cut).collect();
    Output {
        start: cut(start),
        left_out,
        end: cut(end),
    }
}

/// Shortens the lines of a changed file in the same way. They are clean already.
pub fn lines<T>(lines: Vec<T>, size: impl Fn(&T) -> usize) -> (Vec<T>, usize, Vec<T>) {
    middle(lines, [START, END], size)
}

/// Cleans what a tool was used on, or an error, and shortens it.
pub fn target(text: &str) -> String {
    joined(text, TARGET)
}

pub fn message(text: &str) -> String {
    joined(text, MESSAGE)
}

fn joined(text: &str, limits: [(usize, usize); 2]) -> String {
    let text = clean(text);
    let text = text.trim();
    let bytes = limits[0].1 + limits[1].1;
    if text.len() <= bytes.min(LINE) {
        return text.to_owned();
    }
    // Messages have long lines, because every paragraph is one.
    let is_message = limits == MESSAGE;
    let size = |line: &&str| {
        if is_message {
            line.len()
        } else {
            line.len().min(LINE)
        }
    };
    let (start, left_out, end) = middle(text.split('\n').collect(), limits, size);
    let note = (left_out > 0).then(|| format!("\u{2026} {left_out} lines left out \u{2026}"));
    let long = if is_message { bytes } else { LINE };
    let cut = |line: &str| match line.len() > long {
        true => cut(line),
        false => line.to_owned(),
    };
    let lines = start.into_iter().map(cut).chain(note);
    let lines: Vec<_> = lines.chain(end.into_iter().map(cut)).collect();
    lines.join("\n")
}

/// Leaves out lines in the middle if there are too many. Each limit has lines and bytes.
fn middle<T>(
    mut lines: Vec<T>,
    [start, end]: [(usize, usize); 2],
    size: impl Fn(&T) -> usize,
) -> (Vec<T>, usize, Vec<T>) {
    let bytes: usize = lines.iter().map(&size).sum();
    if lines.len() <= start.0 + end.0 && bytes <= start.1 + end.1 {
        return (lines, 0, Vec::new());
    }
    let count = |lines: &mut dyn Iterator<Item = &T>, limit: (usize, usize)| {
        let mut bytes = 0;
        let fits = lines.take(limit.0).take_while(|line| {
            bytes += size(line);
            bytes <= limit.1
        });
        fits.count()
    };
    // Something has to be visible, even if a single line is longer than the limit.
    let first = count(&mut lines.iter(), start).max(1);
    let last = count(&mut lines[first..].iter().rev(), end);
    let last = lines.split_off(lines.len() - last);
    let left_out = lines.len() - first;
    lines.truncate(first);
    (lines, left_out, last)
}

/// Leaves out the middle of a long line. Characters that belong together stay together.
pub fn cut(line: &str) -> String {
    if line.len() <= LINE {
        return line.to_owned();
    }
    let fits = |limit: usize| {
        let mut bytes = 0;
        move |part: &&str| {
            bytes += part.len();
            bytes <= limit
        }
    };
    let start = line.graphemes(true).take_while(fits(LINE_START));
    let start: usize = start.map(str::len).sum();
    let end = line[start..]
        .graphemes(true)
        .rev()
        .take_while(fits(LINE_END));
    let end = line.len() - end.map(str::len).sum::<usize>();
    let left_out = line[start..end].chars().count();
    format!(
        "{} \u{2026} {left_out} characters left out \u{2026} {}",
        &line[..start],
        &line[end..]
    )
}

/// Collects the output of a command line by line, and never keeps more than is shown.
#[derive(Default)]
pub struct Collected {
    start: Vec<String>,
    left_out: usize,
    end: VecDeque<String>,
}

impl Collected {
    pub fn push(&mut self, line: &str) {
        let line = cut(&clean(line));
        if self.start.len() < START.0 {
            self.start.push(line);
            return;
        }
        self.end.push_back(line);
        if self.end.len() > END.0 {
            self.end.pop_front();
            self.left_out += 1;
        }
    }

    pub fn output(self) -> Output {
        let is_empty = |line: &String| line.trim().is_empty();
        if self.end.iter().chain(&self.start).all(is_empty) {
            return Output::default();
        }
        // There can still be too many bytes.
        let (mut start, more, rest) = middle(self.start, [START, (0, 0)], String::len);
        let (kept, others, end) = match (self.left_out + more, self.end) {
            (0, end) => (Vec::from(end), 0, Vec::new()),
            (_, end) => {
                let end = Vec::from(end);
                let mut bytes = 0;
                let fits = end.iter().rev().take_while(|line| {
                    bytes += line.len();
                    bytes <= END.1
                });
                let first = end.len() - fits.count();
                (Vec::new(), first, end[first..].to_vec())
            }
        };
        debug_assert!(rest.is_empty());
        start.extend(kept);
        Output {
            start,
            left_out: self.left_out + more + others,
            end,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_that_controls_the_terminal_stays() {
        for (text, expected) in [
            ("plain\nlines", "plain\nlines"),
            ("\u{1b}[1;31merror\u{1b}[0m: x", "error: x"),
            ("\u{9b}31mred", "red"),
            ("\u{1b}]0;title\u{7}after", "after"),
            (
                "\u{1b}]8;;https://a.example\u{1b}\\link\u{1b}]8;;\u{1b}\\!",
                "link!",
            ),
            ("\u{1b}]52;c;aGk=\u{9c}x", "x"),
            ("\u{9d}0;title\u{7}x", "x"),
            ("\u{1b}Pq#0\u{1b}\\x", "x"),
            ("\u{1b}(Bx\u{1b}=y\u{1b}7z", "xyz"),
            ("a\u{8}b\u{0}c\u{7f}d", "abcd"),
            ("a\r\nb\r\n", "a\nb\n"),
            (" 10%\r 50%\r100%\ndone", "100%\ndone"),
            ("a\tb", "a    b"),
            ("\u{202e}evil\u{2066}\u{200b}", "evil"),
            // The sequence has no end, but the next lines are still there.
            ("a\u{1b}]0;title\nb", "a\nb"),
            ("a\u{1b}[12\nb", "a\nb"),
            ("a\u{1b}", "a"),
            ("\u{1b}]0;a\u{1b}[31mred", "red"),
            ("e\u{301} 日本 👩\u{200d}💻", "e\u{301} 日本 👩\u{200d}💻"),
        ] {
            assert_eq!(clean(text), expected, "{text:?}");
        }
    }

    #[test]
    fn long_outputs_keep_their_start_and_end() {
        assert!(output(" \n\n").is_empty() && output("").is_empty());
        let few = output("\n  a\nb\n\n");
        assert_eq!(
            (few.start, few.left_out),
            (vec!["  a".into(), "b".into()], 0)
        );
        let text: Vec<_> = (1..=5000).map(|line| line.to_string()).collect();
        let many = output(&text.join("\n"));
        assert_eq!((many.start.len(), many.end.len()), (START.0, END.0));
        assert_eq!(many.left_out, 5000 - START.0 - END.0);
        assert_eq!(many.start[0], "1");
        assert_eq!(many.end.last().unwrap(), "5000");

        let mut collected = Collected::default();
        text.iter().for_each(|line| collected.push(line));
        assert_eq!(collected.output(), many, "it is the same line by line");
        let mut collected = Collected::default();
        collected.push("\u{1b}[32mok\u{1b}[0m");
        assert_eq!(collected.output().start, ["ok"]);
        assert!(Collected::default().output().is_empty());
    }

    #[test]
    fn nothing_is_larger_than_the_limits() {
        let size = |output: &Output| -> usize {
            let lines = output.start.iter().chain(&output.end);
            lines.map(String::len).sum()
        };
        for line in [
            "x".repeat(900),
            "日本".repeat(1_000),
            "e\u{301}".repeat(700),
        ] {
            let text = vec![line.as_str(); 300];
            let short = output(&text.join("\n"));
            assert!(size(&short) <= START.1 + END.1 + 200, "{}", size(&short));
            assert_eq!(short.start.len() + short.end.len() + short.left_out, 300);
            let mut collected = Collected::default();
            text.iter().for_each(|line| collected.push(line));
            let short = collected.output();
            assert!(size(&short) <= START.1 + END.1 + 200, "{}", size(&short));
            assert_eq!(short.start.len() + short.end.len() + short.left_out, 300);
        }
        assert!(target(&"x\n".repeat(10_000)).len() < 4_200);
        assert!(message(&"x".repeat(200_000)).len() <= LINE);
        let paragraph = "word ".repeat(1_000);
        assert_eq!(message(&paragraph), paragraph.trim());
    }

    #[test]
    fn a_long_line_is_not_cut_inside_a_character() {
        for part in ["日", "e\u{301}", "👩\u{200d}💻", "🇩🇪"] {
            let line = part.repeat(LINE);
            let short = cut(&line);
            assert!(short.len() <= LINE, "{}", short.len());
            let (start, rest) = short.split_once(" \u{2026} ").unwrap();
            let (_, end) = rest.split_once(" \u{2026} ").unwrap();
            for text in [start, end] {
                assert_eq!(text.replace(part, ""), "", "{part:?} was cut");
                assert!(!text.is_empty());
            }
        }
        // One character with endless marks cannot be shown at all.
        let endless = format!("a{}", "\u{301}".repeat(LINE));
        assert!(cut(&endless).len() < 100);
        assert_eq!(cut("short"), "short");
    }
}
