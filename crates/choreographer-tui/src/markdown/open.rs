//! Prepares the end of a text that is still being written, so that its Markdown looks like it will
//! when it is complete: bold text is bold before its end arrives, and signs whose meaning is not
//! clear yet are left out. Everything appears in the end, because the whole text is formatted as it
//! is.

use std::borrow::Cow;

/// The fence of a block of code: its sign and how many of them there are.
pub type Fence = (char, usize);

/// What a line does to a block of code. Nothing if it does not begin or end one.
pub fn fence(line: &str, open: Option<Fence>) -> Option<Fence> {
    let mut line = line.trim();
    if open.is_none() {
        // A block can begin in a quote or in the first line of an item.
        line = content(line);
    }
    let sign = line.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let rest = line.trim_start_matches(sign);
    let count = line.len() - rest.len();
    let is_fence = match open {
        Some((expected, least)) => sign == expected && count >= least && rest.is_empty(),
        None => count >= 3 && !(sign == '`' && rest.contains('`')),
    };
    is_fence.then_some((sign, count))
}

/// A line without what makes it a quote, a heading or an item of a list.
fn content(line: &str) -> &str {
    let mut line = line.trim_start();
    loop {
        let digits = line.trim_start_matches(|c: char| c.is_ascii_digit());
        let rest = if let Some(rest) = line.strip_prefix('>') {
            Some(rest)
        } else if digits.len() < line.len() {
            digits.strip_prefix(['.', ')'])
        } else {
            let rest = line.trim_start_matches('#');
            match rest.len() < line.len() {
                true => Some(rest),
                false => line.strip_prefix(['-', '*', '+']),
            }
        };
        match rest {
            Some(rest) if rest.starts_with(' ') || line.starts_with('>') => {
                line = rest.trim_start();
            }
            _ => return line,
        }
    }
}

/// The text as it should be formatted now.
pub fn prepare(text: &str) -> Cow<'_, str> {
    let mut open = None;
    let mut block = 0;
    let mut start = 0;
    let mut last = 0;
    for line in text.split_inclusive('\n') {
        last = start;
        start += line.len();
        // The end of the text can still become something else.
        if !line.ends_with('\n') {
            break;
        }
        if let Some(found) = fence(line, open) {
            open = if open.is_some() { None } else { Some(found) };
            block = start;
        } else if open.is_none() && (line.trim().is_empty() || content(line) != line.trim_start()) {
            // An inline element cannot begin before a new paragraph or item.
            block = if line.trim().is_empty() { start } else { last };
        }
    }
    let is_complete = text.ends_with('\n') || text.is_empty();
    let line = if is_complete { "" } else { &text[last..] };
    if let Some((sign, _)) = open {
        // It may be the end of the block.
        let is_fence = !line.trim().is_empty() && line.trim().chars().all(|c| c == sign);
        return Cow::Borrowed(if is_fence { &text[..last] } else { text });
    }
    let mut end = text.len();
    if !line.is_empty() && (is_undecided(line) || line.trim_start().starts_with('|')) {
        // Only complete rows of a table are shown.
        end = last;
    } else if content(line) != line.trim_start() {
        block = last;
    }
    // The names of the columns look like text until the line below them is there.
    let text = &text[..end];
    let lines = text[block.min(end)..].trim_end_matches('\n');
    let above = lines.rfind('\n').map_or(0, |at| at + 1);
    let is_row = |line: &str| line.trim_start().starts_with('|');
    if is_row(&lines[above..]) && !lines[..above].lines().any(is_row) {
        let end = block + above;
        return Cow::Borrowed(&text[..end]);
    }
    let block = block.min(end);
    if is_row(&text[block..]) {
        return Cow::Borrowed(text);
    }
    match close(&text[block..]) {
        Cow::Borrowed(_) => Cow::Borrowed(text),
        Cow::Owned(closed) => Cow::Owned(format!("{}{closed}", &text[..block])),
    }
}

/// Whether the last line has only signs so far that can become a list, a heading, a line or a
/// fence. Some of them would even change the line above.
fn is_undecided(line: &str) -> bool {
    let line = line.trim();
    let rest = content(&format!("{line} ")).trim().to_owned();
    let is_sign = |c: char| "`~-=*_#+>".contains(c);
    let number = rest.trim_end_matches(['.', ')']);
    let is_number = !number.is_empty() && number.chars().all(|c| c.is_ascii_digit());
    // The name of a language can still become longer.
    let is_fence = fence(line, None).is_some();
    let is_box = matches!(
        rest.as_str(),
        "[" | "[ " | "[ ]" | "[x" | "[x]" | "[X" | "[X]"
    );
    rest.chars().all(is_sign) || is_number || is_fence || (is_box && rest != line)
}

/// Ends what is open in a paragraph, and leaves out signs at its end that say nothing yet.
fn close(text: &str) -> Cow<'_, str> {
    let mut result = String::with_capacity(text.len() + 8);
    let mut open: Vec<&str> = Vec::new();
    let mut previous = ' ';
    let mut has_changed = false;
    let mut rest = text;
    while let Some(sign) = rest.chars().next() {
        let run = rest.len() - rest.trim_start_matches(sign).len();
        let mut length = sign.len_utf8();
        match sign {
            '\\' => {
                let next = rest[1..].chars().next();
                length += next.map_or(0, char::len_utf8);
            }
            '`' => {
                let (ticks, code) = rest.split_at(run);
                if code.trim().is_empty() {
                    has_changed = true;
                    break;
                }
                match end_of_code(code, run) {
                    Some(end) => length = run + end,
                    None => {
                        // The last of these can be the first half of the end.
                        let code = code.trim_end().trim_end_matches('`');
                        result.push_str(ticks);
                        result.push_str(code);
                        result.push_str(ticks);
                        has_changed = true;
                        break;
                    }
                }
            }
            '*' | '_' | '~' => {
                length = run;
                let after = rest[run..].chars().next();
                let before = previous;
                let marks = &rest[..run];
                let ends_here = !before.is_whitespace() && open.last() == Some(&marks);
                if after.is_none_or(char::is_whitespace) && !ends_here {
                    if after.is_none() {
                        // It can become the begin or the end of something.
                        has_changed = true;
                        break;
                    }
                } else if ends_here {
                    open.pop();
                } else if after.is_some_and(|c| c.is_alphanumeric() || "`[(\"".contains(c))
                    && !before.is_alphanumeric()
                    && (sign != '~' || run == 2)
                    && run <= 3
                {
                    open.push(marks);
                }
            }
            '[' => match link(rest) {
                Link::Whole(end) => length = end,
                Link::None => {}
                Link::Open(text) => {
                    // Only its text is shown until the address is complete.
                    if result.ends_with('!') {
                        result.pop();
                    }
                    has_changed = true;
                    let is_decided = text.len() < rest.len() - 1;
                    rest = text;
                    if is_decided {
                        let text = close(text);
                        result.push_str(&text);
                        break;
                    }
                    continue;
                }
            },
            '<' if !rest.contains('>')
                && "https://".starts_with(rest[1..].get(..8).unwrap_or(&rest[1..])) =>
            {
                has_changed = true;
                rest = &rest[1..];
                continue;
            }
            _ => {}
        }
        result.push_str(&rest[..length]);
        previous = rest[..length].chars().next_back().unwrap_or(' ');
        rest = &rest[length..];
    }
    if open.is_empty() && !has_changed {
        return Cow::Borrowed(text);
    }
    let end = result.trim_end().len();
    result.truncate(end);
    for marks in open.into_iter().rev() {
        match result.strip_suffix(marks) {
            // There is nothing in it.
            Some(before) if before.is_empty() || before.ends_with(char::is_whitespace) => {
                result.truncate(before.len());
            }
            _ => result.push_str(marks),
        }
    }
    Cow::Owned(result)
}

/// Where code ends that began with so many signs.
fn end_of_code(code: &str, count: usize) -> Option<usize> {
    let mut at = 0;
    while let Some(next) = code[at..].find('`') {
        let start = at + next;
        let run = code[start..].len() - code[start..].trim_start_matches('`').len();
        at = start + run;
        if run == count {
            return Some(at);
        }
    }
    None
}

enum Link<'a> {
    /// It ends here.
    Whole(usize),
    /// It has no end yet. This is its text.
    Open(&'a str),
    None,
}

fn link(text: &str) -> Link<'_> {
    let mut depth = 0;
    let end = text.char_indices().find_map(|(at, c)| {
        match c {
            '[' => depth += 1,
            ']' => depth -= 1,
            _ => {}
        }
        (depth == 0).then_some(at)
    });
    let Some(end) = end else {
        return Link::Open(&text[1..]);
    };
    let inside = &text[1..end];
    let Some(address) = text[end + 1..].strip_prefix('(') else {
        // The address can still follow.
        return match text.len() == end + 1 {
            true => Link::Open(inside),
            false => Link::None,
        };
    };
    let mut depth = 1;
    for (at, c) in address.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            '\n' => return Link::None,
            _ => {}
        }
        if depth == 0 {
            return Link::Whole(end + 2 + at + 1);
        }
    }
    Link::Open(inside)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_open_is_ended_and_what_is_unclear_is_left_out() {
        for (text, expected) in [
            ("plain text", "plain text"),
            ("a **bo", "a **bo**"),
            ("a **bold ", "a **bold**"),
            ("a **bold*", "a **bold**"),
            ("a **bold** b", "a **bold** b"),
            ("a **", "a"),
            ("a **b *c", "a **b *c***"),
            ("2 * 3, a_b, 5*3 = 15", "2 * 3, a_b, 5*3 = 15"),
            ("src/*.rs, HEAD~1", "src/*.rs, HEAD~1"),
            ("run `carg", "run `carg`"),
            ("run ``a ` b`", "run ``a ` b``"),
            ("run `", "run"),
            ("**run `x", "**run `x`**"),
            ("`a*b` c", "`a*b` c"),
            ("see [the do", "see the do"),
            ("see [the docs]", "see the docs"),
            ("see [the docs](https://a.exa", "see the docs"),
            ("see [a](b) c", "see [a](b) c"),
            ("see [1] and", "see [1] and"),
            ("![an im", "an im"),
            ("\\*a", "\\*a"),
            // The start of a line.
            ("Steps:\n-", "Steps:\n"),
            ("Steps:\n- **on", "Steps:\n- **on**"),
            ("- a **b\n- c", "- a **b\n- c"),
            ("a\n\n1", "a\n\n"),
            ("a\n\n1.", "a\n\n"),
            ("a\n\n##", "a\n\n"),
            ("a\n\n## T", "a\n\n## T"),
            ("- [", ""),
            ("- [x] do", "- [x] do"),
            // Blocks of code.
            ("a\n``", "a\n"),
            ("a\n```ru", "a\n"),
            ("a\n```rust\nlet **x", "a\n```rust\nlet **x"),
            ("```\nx\n``", "```\nx\n"),
            ("```\nx\n```\n**y", "```\nx\n```\n**y**"),
            // Tables.
            ("a\n\n| x", "a\n\n"),
            ("| x | y |\n", ""),
            ("| x | y |\n|--", ""),
            ("| x | y |\n|---|---|\n", "| x | y |\n|---|---|\n"),
            (
                "| x | y |\n|---|---|\n| 1 | 2 |\n| 3",
                "| x | y |\n|---|---|\n| 1 | 2 |\n",
            ),
        ] {
            assert_eq!(prepare(text), expected, "{text:?}");
        }
    }
}
