//! Messages of the user to the architect, which begin with `@architect`. Every client shows who gets
//! a message with the same rules as the daemon.

/// What such a message begins with.
pub const PREFIX: &str = "@architect";

/// Why the architect gets no message without `[roles.architect]`, and what to do about it.
pub const NOT_SET_UP: &str = "there is no architect. To get one, add [roles.architect] with \
    provider = \"codex\" or \"claude\" to your config.toml, or to \
    choreographer.toml for this project only";
pub const NO_QUESTION: &str = "write your question after @architect";
pub const STILL_ASKED: &str =
    "the architect still has a question. Write again when that has an answer";

/// What the user asks the architect with this message, without the prefix. It can be empty. Nothing
/// if the message is for somebody else.
///
/// The prefix is a whole word in upper or lower case at the very beginning, where only spaces do
/// not count, because clients cut them off. A punctuation mark can follow it.
pub fn question(text: &str) -> Option<&str> {
    let text = text.trim();
    let end = text.find(char::is_whitespace).unwrap_or(text.len());
    let (word, rest) = text.split_at(end);
    let word = word.trim_end_matches([',', ':', ';', '.', '!', '?']);
    word.eq_ignore_ascii_case(PREFIX).then(|| rest.trim_start())
}

/// Why the architect cannot get this question now. `is_asked` says that another one in the same
/// conversation has no answer yet.
pub fn refusal(question: &str, has_architect: bool, is_asked: bool) -> Option<&'static str> {
    if !has_architect {
        Some(NOT_SET_UP)
    } else if question.is_empty() {
        Some(NO_QUESTION)
    } else {
        is_asked.then_some(STILL_ASKED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_whole_word_at_the_beginning_is_the_prefix() {
        for (text, expected) in [
            ("@architect Is this good?", Some("Is this good?")),
            (" @Architect\n\nIs\nthis good? ", Some("Is\nthis good?")),
            ("@ARCHITECT: why?", Some("why?")),
            ("@architect", Some("")),
            ("@architect @architect?", Some("@architect?")),
            ("@architects are expensive", None),
            ("@architect's plan", None),
            ("@architect.rs is long", None),
            ("architect, why?", None),
            ("Ask @architect", None),
            ("\u{e4}@architect", None),
            ("", None),
        ] {
            assert_eq!(question(text), expected, "{text:?}");
        }
    }
}
