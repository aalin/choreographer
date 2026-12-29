//! Keeps texts away from grammars that cannot handle them.
//!
//! Some grammars have code in C that keeps a stack, such as the indentation, and saves it in 1024
//! bytes. In Python, Ruby and YAML it can write a few bytes too many, and tree-sitter then ends the
//! whole program. That takes hundreds of levels, which nobody writes by hand, but somebody could do
//! it on purpose. So these functions find out whether a stack could get close to that. They were
//! written for the versions of the grammars in `Cargo.lock`.

use std::collections::HashSet;

/// Says if a grammar can parse a text safely.
pub type Guard = fn(&str) -> bool;

pub fn anything(_: &str) -> bool {
    true
}

/// The stack has the indentation of each open block, with two bytes for each, and up to 255
/// strings. Each block is deeper than the one around it.
pub fn python(text: &str) -> bool {
    const MAX_INDENT: usize = 350;
    let mut indent = 0;
    let mut before = ' ';
    for character in text.chars() {
        indent = match character {
            ' ' => indent + 1,
            '\t' => indent + 8,
            // The next line goes on with the indentation of this one.
            '\\' | '\r' => indent,
            '\n' if matches!(before, '\\' | '\r') => indent,
            _ => 0,
        };
        if indent > MAX_INDENT {
            return false;
        }
        before = character;
    }
    true
}

/// The stack has the words that end the open heredocs, and five bytes for each open string. There
/// are only strings inside others with `#{`.
pub fn ruby(text: &str) -> bool {
    const MAX_WORD: usize = 200;
    const MAX_WORDS: usize = 500;
    const MAX_NESTED: usize = 90;
    let mut words = 0;
    for (start, _) in text.match_indices("<<") {
        let rest = text[start + 2..].trim_start_matches(['~', '-']);
        let word = match rest.chars().next() {
            Some(quote @ ('"' | '\'' | '`')) => {
                let word = &rest[1..];
                word.find(quote).map_or(word, |end| &word[..end])
            }
            _ => {
                let end = rest.find(|c: char| !c.is_alphanumeric() && c != '_');
                end.map_or(rest, |end| &rest[..end])
            }
        };
        words += if word.is_empty() { 0 } else { word.len() + 4 };
        if word.len() > MAX_WORD || words > MAX_WORDS {
            return false;
        }
    }
    words == 0 || text.matches("#{").count() <= MAX_NESTED
}

/// The stack has the column of each open block, with four bytes for each and at most two for the
/// same column. A block starts where a word before a `:`, `-` or `?` starts.
pub fn yaml(text: &str) -> bool {
    const MAX_COLUMNS: usize = 110;
    let mut columns = HashSet::new();
    for line in text.split(['\r', '\n']) {
        let mut starts = Vec::new();
        let mut before = ' ';
        let mut characters = line.chars().enumerate().peekable();
        while let Some((column, character)) = characters.next() {
            if before.is_whitespace() && !character.is_whitespace() {
                starts.push(column);
            }
            let is_last = characters
                .peek()
                .is_none_or(|(_, next)| next.is_whitespace());
            if is_last && matches!(character, ':' | '-' | '?') {
                columns.extend(starts.drain(..));
                columns.insert(column);
            }
            before = character;
        }
        if columns.len() > MAX_COLUMNS {
            return false;
        }
    }
    true
}
