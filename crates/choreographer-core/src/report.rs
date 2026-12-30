//! What the daemon reports in the conversation with the planner, in one line.

use std::ops::Range;

/// Reports are cut, so that they do not hide what was said.
const LENGTH: usize = 90;
/// Of the title of a task, so that there is room for what happened.
const TITLE_LENGTH: usize = 48;

/// What a report says about a task, and where these words are in its text.
pub struct Outcome {
    pub title: Range<usize>,
    pub words: Range<usize>,
    pub symbol: &'static str,
}

/// Finds how work ended in what the daemon says about it, such as `Task 7 (Title) is merged`. A
/// title can contain the same words, so only what follows it counts.
pub fn outcome(text: &str) -> Option<Outcome> {
    const OUTCOMES: [(&str, &str); 6] = [
        ("is merged", "\u{2713}"),
        ("is finished", "\u{2713}"),
        ("needed no change", "\u{2713}"),
        ("failed", "\u{2717}"),
        ("asks", "?"),
        ("was cancelled", "\u{2013}"),
    ];
    let rest = text.strip_prefix("The worker on task ");
    let rest = rest.or_else(|| text.strip_prefix("Task "))?;
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    let start = text.len() - rest.strip_prefix(" (")?.len();
    let mut open = 1;
    let length = text[start..].find(|character| {
        match character {
            '(' => open += 1,
            ')' => open -= 1,
            _ => {}
        }
        open == 0
    })?;
    let title = start..start + length;
    let rest = text[title.end..].strip_prefix(") ")?;
    let start = text.len() - rest.len();
    let mut outcomes = OUTCOMES.into_iter();
    let (words, symbol) = outcomes.find(|(words, _)| rest.starts_with(words))?;
    Some(Outcome {
        title,
        words: start..start + words.len(),
        symbol,
    })
}

/// The first line of a report, short enough to be read at a glance. `cut` makes a text as short as
/// it says, and puts `…` at its end then.
pub fn short(text: &str, cut: impl Fn(&str, usize) -> String) -> String {
    let mut text = text.lines().next().unwrap_or_default().to_owned();
    if let Some(outcome) = outcome(&text) {
        let title = cut(&text[outcome.title.clone()], TITLE_LENGTH);
        text.replace_range(outcome.title, &title);
    }
    let text = cut(&text, LENGTH);
    match text.strip_suffix('\u{2026}') {
        // Half of a number would lead to another task.
        Some(start) => format!("{}\u{2026}", start.trim_end_matches(char::is_numeric)),
        None => text,
    }
}
