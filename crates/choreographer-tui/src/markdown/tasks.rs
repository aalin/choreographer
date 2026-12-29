//! Finds the numbers of tasks in a text, such as `#85`, `task 85` and `tasks 84, 56 or 47`.

use choreographer_core::graph::TaskId;
use std::ops::Range;

/// The places of all numbers that name a task, in their order. Whether the tasks exist is not known
/// here.
pub fn find(text: &str) -> Vec<(Range<usize>, TaskId)> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(character) = text[at..].chars().next() {
        let start = at;
        at += character.len_utf8();
        if !matches!(character, '#' | 't' | 'T') || !is_start(&text[..start]) {
            continue;
        }
        let (mut rest, is_list) = match character {
            '#' => (&text[start..], false),
            _ => match after_word(&text[start..]) {
                Some(after) => after,
                None => continue,
            },
        };
        while let Some((length, task)) = number(rest, is_list) {
            let from = text.len() - rest.len();
            at = from + length;
            found.push((from..at, task));
            match separator(&text[at..]) {
                Some(next) if is_list => rest = next,
                _ => break,
            }
        }
    }
    found
}

/// Whether something new can start after this text, and not only another part of a word.
fn is_start(before: &str) -> bool {
    let word = before.trim_end_matches('_');
    !word.ends_with(char::is_alphanumeric) && !before.ends_with(['#', '/', '&', '-', '@'])
}

/// What follows "task" or "tasks" and the space after it, and whether it can be a list.
fn after_word(text: &str) -> Option<(&str, bool)> {
    let rest = strip_word(text, "task")?;
    match strip_word(rest, "s") {
        Some(rest) => Some((gap(rest)?, true)),
        None => Some((gap(rest)?, false)),
    }
}

fn strip_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let start = text.get(..word.len())?;
    let is_word = start.eq_ignore_ascii_case(word);
    is_word.then(|| &text[word.len()..])
}

/// The length of the number at the start of a text, with its sign.
fn number(text: &str, is_list: bool) -> Option<(usize, TaskId)> {
    let digits = text.strip_prefix('#').unwrap_or(text);
    let rest = digits.trim_start_matches(|c: char| c.is_ascii_digit());
    let digits = &digits[..digits.len() - rest.len()];
    if digits.starts_with('0') {
        return None;
    }
    let mut after = rest.trim_start_matches('_').chars();
    let (sign, next) = (after.next(), after.next());
    let goes_on = match sign {
        Some('.') => next.is_some_and(char::is_alphanumeric),
        Some(',') => !is_list && next.is_some_and(|c| c.is_ascii_digit()),
        Some('/' | ':') => next.is_some_and(|c| c.is_ascii_digit()),
        Some('%') => true,
        sign => sign.is_some_and(char::is_alphanumeric),
    };
    let task = TaskId(digits.parse().ok()?);
    (!goes_on).then_some((text.len() - rest.len(), task))
}

/// What follows a comma, "and" or "or" between two numbers.
fn separator(text: &str) -> Option<&str> {
    let text = without_marks(text);
    let after_comma = text.strip_prefix(',');
    let after_space = space(after_comma.unwrap_or(text));
    if let Some(rest) = after_space {
        let mut words = ["and", "or"].into_iter();
        let next = words.find_map(|word| gap(strip_word(rest, word)?));
        if next.is_some() {
            return next;
        }
    }
    after_comma.map(|rest| without_marks(after_space.unwrap_or(rest)))
}

/// What follows a space between two words, of which each can be bold or in italics.
fn gap(text: &str) -> Option<&str> {
    space(without_marks(text)).map(without_marks)
}

/// What follows a space or a line break. An empty line ends a sentence.
fn space(text: &str) -> Option<&str> {
    let rest = text.trim_start();
    let space = &text[..text.len() - rest.len()];
    (!space.is_empty() && space.matches('\n').count() <= 1).then_some(rest)
}

fn without_marks(text: &str) -> &str {
    text.trim_start_matches(['*', '_'])
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_numbers_of_tasks_are_found() {
        for (text, expected) in [
            ("#85", vec!["#85"]),
            ("See (#85), #7.", vec!["#85", "#7"]),
            ("task 85, Task 86 and TASK #87", vec!["85", "86", "#87"]),
            ("tasks 84 and 56", vec!["84", "56"]),
            ("Tasks 79, 87 and 89 wait", vec!["79", "87", "89"]),
            ("tasks 84, 56 or 47.", vec!["84", "56", "47"]),
            ("tasks #1,2, and #3", vec!["#1", "2", "#3"]),
            ("tasks 84\nand 56", vec!["84", "56"]),
            ("**task 85** _#7_", vec!["85", "#7"]),
            ("task **85**, tasks **1** and **2**", vec!["85", "1", "2"]),
            // Only the plural begins a list.
            ("task 84 and 56 files", vec!["84"]),
            ("85, 85 tasks, #84 and 56", vec!["#84"]),
            ("#85a abc#85 a_#85 #85_b ##85 # 85 &#85;", vec![]),
            ("task 8.5 #8.5 task 3/7 task 50% task 08", vec![]),
            ("subtask 85 sub-task 85 tasked 85 task85 taskś 8", vec![]),
            ("task\n\n85 task, 85 tasks and 85", vec![]),
            ("#99999999999999999999 task", vec![]),
        ] {
            let found: Vec<_> = super::find(text)
                .into_iter()
                .inspect(|(range, task)| {
                    let digits = text[range.clone()].trim_start_matches('#');
                    assert_eq!(digits, task.0.to_string());
                })
                .map(|(range, _)| &text[range])
                .collect();
            assert_eq!(found, expected, "{text:?}");
        }
    }
}
