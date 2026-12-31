//! Cleaning texts that can contain anything.

/// Characters that could send commands to the terminal, or that show text in another order.
pub fn is_unsafe(character: char) -> bool {
    character.is_control() || matches!(character, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// The text without anything that could control a terminal or show text in another order. A line
/// break at the end would let a shell run the last command at once.
pub fn clean(text: &str) -> String {
    let marks = ['\u{61c}', '\u{200e}', '\u{200f}'];
    let is_removed = |c| (is_unsafe(c) && !matches!(c, '\n' | '\t')) || marks.contains(&c);
    let text = text.replace(is_removed, "");
    text.trim_end_matches('\n').into()
}

/// The text in one line, for places that are not ours, such as a notification. If it is longer than
/// `most` characters, the rest is cut off.
pub fn printable(text: &str, most: usize) -> String {
    let text = text.replace(is_unsafe, " ");
    let words: Vec<_> = text.split_whitespace().collect();
    let text = words.join(" ");
    match text.char_indices().nth(most) {
        None => text,
        Some(_) => text.chars().take(most - 1).chain(['\u{2026}']).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_could_do_harm_is_removed() {
        let text = "a\x1b[31mb\x07\r\n\tc\u{9b}d\u{202e}e\u{2066}f\u{200f}g\u{7f}\0\n\n";
        assert_eq!(clean(text), "a[31mb\n\tcdefg");
        assert_eq!(clean("👩\u{200d}👧 日本 é"), "👩\u{200d}👧 日本 é");
        assert_eq!(clean("\n\n"), "");
    }

    #[test]
    fn a_printable_text_is_one_short_line() {
        let evil = "a\x1b]0;x\x07b\x1b\\c\u{9c}d\u{9d}e\r\nf\tg\u{202e}h\x7f";
        assert_eq!(printable(evil, 80), "a ]0;x b \\c d e f g h");
        let long = printable(&"\u{e4}".repeat(500), 80);
        assert_eq!(long.chars().count(), 80);
        assert!(long.ends_with('\u{2026}'));
        assert_eq!(printable(&"x".repeat(80), 80), "x".repeat(80));
    }
}
