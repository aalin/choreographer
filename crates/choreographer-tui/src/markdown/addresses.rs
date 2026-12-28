//! Finds web addresses that stand in a text without any Markdown.

use std::ops::Range;

/// The places of all addresses, in their order.
pub fn find(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut end = 0;
    let mut previous = ' ';
    for (start, character) in text.char_indices() {
        let is_start = matches!(character, 'h' | 'H' | 'm' | 'M') && !previous.is_alphanumeric();
        previous = character;
        if start < end || !is_start {
            continue;
        }
        if let Some(length) = length(&text[start..]) {
            end = start + length;
            found.push(start..end);
        }
    }
    found
}

/// The length of the address at the start of a text.
fn length(text: &str) -> Option<usize> {
    let schemes = ["https://", "http://", "mailto:"];
    let scheme = schemes.into_iter().find(|scheme| {
        let start = text.get(..scheme.len());
        start.is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    })?;
    let rest = &text[scheme.len()..];
    // Brackets are only a part of it around a number of a host, such as `[::1]`. Otherwise they
    // belong to Markdown.
    let host = match rest.starts_with('[') {
        true => rest.find(']')? + 1,
        false => 0,
    };
    let ends = |c: char| match c {
        '<' | '>' | '"' | '`' | '|' | '\\' | '^' | '{' | '}' | '[' | ']' => true,
        c if c.is_ascii() => !c.is_ascii_graphic(),
        c => !c.is_alphanumeric(),
    };
    if rest[..host].contains(char::is_whitespace) {
        return None;
    }
    let end = rest[host..].find(ends).map_or(rest.len(), |end| host + end);
    let mut address = &rest[..end];
    // What follows a word in a sentence, or marks it in Markdown, is no part of it.
    let count = |text: &str, bracket| text.matches(bracket).count();
    let mut open = count(address, '(');
    let mut closed = count(address, ')');
    while let Some(last) = address[host..].chars().next_back() {
        match last {
            ')' if closed > open => closed -= 1,
            '(' => open -= 1,
            '.' | ',' | ':' | ';' | '!' | '?' | '\'' | '*' | '_' | '~' => {}
            _ => break,
        }
        address = &address[..address.len() - last.len_utf8()];
    }
    let is_complete = match scheme {
        "mailto:" => address.contains('@'),
        _ => address.starts_with(|c: char| c.is_alphanumeric() || c == '['),
    };
    is_complete.then_some(scheme.len() + address.len())
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_address_ends_where_a_reader_expects_it() {
        for (text, expected) in [
            ("see https://a.example.", vec!["https://a.example"]),
            ("(https://a.example/x)", vec!["https://a.example/x"]),
            (
                "https://a.example/x_(y), z",
                vec!["https://a.example/x_(y)"],
            ),
            ("**https://a.example/a_b**:", vec!["https://a.example/a_b"]),
            ("http://[::1]:80/a](b)", vec!["http://[::1]:80/a"]),
            ("HTTPS://a.example/日本。x", vec!["HTTPS://a.example/日本"]),
            ("http://a.example|https://b.example?c=d&e#f", {
                vec!["http://a.example", "https://b.example?c=d&e#f"]
            }),
            ("mailto:a@b.example mailto: x", vec!["mailto:a@b.example"]),
            ("xhttps://a.example https:// https://. http", vec![]),
            ("javascript:https", vec![]),
            ("http://[ a]", vec![]),
        ] {
            let found: Vec<_> = super::find(text).into_iter().map(|r| &text[r]).collect();
            assert_eq!(found, expected, "{text}");
        }
    }
}
