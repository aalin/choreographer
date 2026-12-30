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
}
