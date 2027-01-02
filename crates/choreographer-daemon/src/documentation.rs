//! What agents can look up about Choreographer: its documentation for users, in passages.
//!
//! It is built in, so it belongs to this daemon and needs no files.

use crate::{Error, Result};
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// If passages fit equally well, the earlier document wins. So the README is last: it has only short
/// sections about what the others explain.
const DOCUMENTS: [(&str, &str); 5] = [
    ("docs/web.md", include_str!("../../../docs/web.md")),
    ("docs/tui.md", include_str!("../../../docs/tui.md")),
    (
        "docs/settings.md",
        include_str!("../../../docs/settings.md"),
    ),
    ("docs/mcp.md", include_str!("../../../docs/mcp.md")),
    ("README.md", include_str!("../../../README.md")),
];

/// How many characters a passage has at most.
const PASSAGE: usize = 4_000;
/// Up to this length, short paragraphs share a passage. The points of a longer list do not.
const TOGETHER: usize = 1_500;
/// How many passages a search returns, and how many characters of each.
const HITS: usize = 5;
const EXCERPT: usize = 300;

/// Words of a question that say nothing about its subject.
const FILLERS: [&str; 31] = [
    "a", "an", "and", "are", "be", "can", "do", "does", "for", "from", "how", "i", "if", "in",
    "is", "it", "me", "more", "my", "of", "on", "or", "the", "there", "to", "what", "when",
    "where", "which", "why", "with",
];

static PASSAGES: LazyLock<Vec<Passage>> = LazyLock::new(|| {
    let passages = DOCUMENTS.iter().flat_map(|(name, text)| split(name, text));
    passages.collect()
});

/// A part of a document. All of them together are the whole document.
struct Passage {
    document: &'static str,
    /// From the outermost to the innermost. The title of the document is only in its first part.
    headings: Vec<&'static str>,
    text: &'static str,
    words: Vec<Word>,
}

struct Word {
    text: String,
    lower: String,
    place: Place,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Text,
    Code,
    Heading,
    /// What the text is about: the name in code or in bold letters with which it begins, or a
    /// setting.
    Subject,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Heading,
    Paragraph,
    /// A point of a list, with everything that is indented below it.
    Point,
    /// A table or a block of code, which belongs to the text above it.
    Attached,
}

/// Answers a look into the documentation: one passage, a search, or all headings.
pub(crate) fn look_up(words: Option<&str>, passage: Option<usize>) -> Result<String> {
    let answer = match (words.map(str::trim), passage) {
        (_, Some(number)) => whole(number)?,
        (Some(words), None) if !words.is_empty() => search(words),
        _ => contents(),
    };
    let version = env!("CARGO_PKG_VERSION");
    Ok(format!(
        "Documentation of Choreographer {version}, the version of the daemon that runs.\n\n{answer}"
    ))
}

fn whole(number: usize) -> Result<String> {
    let found = number.checked_sub(1).and_then(|at| PASSAGES.get(at));
    let found = found.ok_or_else(|| {
        let count = PASSAGES.len();
        Error(format!(
            "there is no passage {number}, only 1 to {count}. Search with words to find one"
        ))
    })?;
    let is_near =
        |one: &&Passage| (one.document, &one.headings) == (found.document, &found.headings);
    let first = PASSAGES.iter().take_while(|one| !is_near(one)).count() + 1;
    let last = first + PASSAGES.iter().filter(is_near).count() - 1;
    let more = match last > first {
        true => format!("\n\n[The passages {first} to {last} are below the same heading.]"),
        false => String::new(),
    };
    let text = found.text.trim();
    Ok(format!("{}\n\n{text}{more}", found.name(number)))
}

fn contents() -> String {
    let mut lines = vec!["All headings, with the numbers of their passages:".to_owned()];
    let mut first = 0;
    for part in PASSAGES.chunk_by(|a, b| (a.document, &a.headings) == (b.document, &b.headings)) {
        let numbers = match part.len() {
            1 => format!("{}", first + 1),
            count => format!("{} to {}", first + 1, first + count),
        };
        lines.push(format!("- {}: {numbers}", part[0].place()));
        first += part.len();
    }
    lines.join("\n")
}

fn search(text: &str) -> String {
    let wanted = wanted(text);
    // A word that is everywhere says less than a rare one.
    let weights = wanted.iter().map(|word| {
        let having = PASSAGES.iter().filter(|one| one.rank(word) > 0).count();
        (PASSAGES.len() as f64 / having.max(1) as f64).ln() + 0.1
    });
    let weights: Vec<f64> = weights.collect();
    let mut hits: Vec<(usize, f64, usize)> = (PASSAGES.iter().enumerate())
        .map(|(at, passage)| {
            let ranks: Vec<u32> = wanted.iter().map(|word| passage.rank(word)).collect();
            let count = ranks.iter().filter(|rank| **rank > 0).count();
            let scores = ranks.iter().zip(&weights);
            let score = scores.map(|(rank, weight)| f64::from(*rank) * weight).sum();
            (count, score, at)
        })
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
    let most = hits[0].0;
    if most == 0 {
        return "No passage has any of these words. Try other ones, or read the headings by \
                leaving out the words. If nothing fits, the documentation has no answer."
            .into();
    }
    hits.retain(|(count, ..)| *count == most);
    let all = hits.len();
    hits.truncate(HITS);
    let mut head = match most == wanted.len() {
        true => "These passages have all words".to_owned(),
        false => format!(
            "No passage has all words. These have the most, {most} of {}",
            wanted.len()
        ),
    };
    if all > hits.len() {
        head += &format!(", the best {} of {all}", hits.len());
    }
    let mut parts = vec![format!("{head}. Read one in full with its number:")];
    parts.extend(hits.iter().map(|(.., at)| {
        let passage = &PASSAGES[*at];
        format!("{}\n{}", passage.name(at + 1), passage.excerpt(&wanted))
    }));
    parts.join("\n\n")
}

/// The words to search for, each once, without fillers unless there is nothing else.
fn wanted(text: &str) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for word in words_in(text) {
        if !all.iter().any(|one| one == word) {
            all.push(word.to_owned());
        }
    }
    let is_filler = |word: &String| FILLERS.contains(&&*word.to_lowercase());
    if !all.iter().all(is_filler) {
        all.retain(|word| !is_filler(word));
    }
    all
}

/// Names such as `max_workers` stay whole.
fn words_in(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '\''))
        .map(|word| word.trim_matches('\''))
        .filter(|word| word.chars().any(char::is_alphanumeric))
}

impl Passage {
    fn new(document: &'static str, headings: &[(usize, &'static str)], text: &'static str) -> Self {
        let headings: Vec<_> = headings.iter().map(|(_, heading)| *heading).collect();
        let mut words = Vec::new();
        let mut add = |text: &str, place| {
            for word in words_in(text) {
                // `max_workers` is also found with "workers".
                let parts = word.split('_').filter(|part| *part != word);
                words.extend([word].into_iter().chain(parts).map(|word| Word {
                    text: word.into(),
                    lower: word.to_lowercase(),
                    place,
                }));
            }
        };
        for heading in &headings {
            add(heading, Place::Heading);
        }
        let mut fence = Fence::default();
        let mut is_first = true;
        for line in text.lines() {
            if fence.has(line) {
                is_first = false;
                let (code, comment) = line.split_once('#').unwrap_or((line, ""));
                let (name, value) = code.split_once('=').unwrap_or(("", code));
                add(name, Place::Subject);
                add(value, Place::Code);
                add(comment, Place::Text);
                continue;
            }
            // Each row of a table has its own subject, and otherwise the first line says it.
            let (subject, line) = match is_first || line.starts_with('|') {
                true => subject(line),
                false => ("", line),
            };
            is_first &= line.trim().is_empty() || heading(line).is_some();
            add(subject, Place::Subject);
            for (at, part) in line.split('`').enumerate() {
                add(part, [Place::Text, Place::Code][at % 2]);
            }
        }
        Self {
            document,
            headings,
            text,
            words,
        }
    }

    fn place(&self) -> String {
        let parts = [self.document].into_iter();
        let parts = parts.chain(self.headings.iter().copied());
        parts.collect::<Vec<_>>().join(" > ")
    }

    fn name(&self, number: usize) -> String {
        format!("[{number}] {}", self.place())
    }

    /// How well the passage fits a word, or 0 if it does not have it.
    fn rank(&self, wanted: &str) -> u32 {
        let lower = wanted.to_lowercase();
        let ranks = self.words.iter().map(|word| rank(word, wanted, &lower));
        ranks.max().unwrap_or(0)
    }

    /// The place with the most words, from the start of a line or a sentence.
    fn excerpt(&self, wanted: &[String]) -> String {
        // The heading is in the name already.
        let first = self
            .text
            .lines()
            .next()
            .filter(|line| heading(line).is_some());
        let text = self.text[first.map_or(0, str::len)..].trim();
        let starts = text.match_indices(['\n', '.']).filter_map(|(at, sign)| {
            let next = &text[at + 1..];
            (sign == "\n" || next.starts_with(' ')).then_some(at + 1)
        });
        let starts: Vec<usize> = [0].into_iter().chain(starts).collect();
        let wanted: Vec<_> = wanted
            .iter()
            .map(|word| (word, word.to_lowercase()))
            .collect();
        let best = starts.iter().enumerate().min_by_key(|(at, start)| {
            let end = starts.get(at + 1).copied().unwrap_or(text.len());
            let part = Self::new(self.document, &[], &text[**start..end]);
            let ranks = wanted.iter().map(|(word, lower)| {
                let ranks = part.words.iter().map(|one| rank(one, word, lower));
                ranks.max().unwrap_or(0)
            });
            Reverse(ranks.sum::<u32>())
        });
        let start = best.map_or(0, |(_, start)| *start);
        let rest = text[start..].trim_start();
        let before = if start > 0 { "\u{2026} " } else { "" };
        match rest.char_indices().nth(EXCERPT) {
            None => format!("{before}{rest}"),
            Some((end, _)) => format!("{before}{}\u{2026}", rest[..end].trim_end()),
        }
    }
}

/// How well a word of a passage fits. Headings and names in code count more.
fn rank(word: &Word, wanted: &str, lower: &str) -> u32 {
    let is_whole = word.lower == lower;
    // The beginning of a word says nothing if it is a single letter, such as a key.
    if !is_whole && (lower.chars().nth(1).is_none() || !word.lower.starts_with(lower)) {
        return 0;
    }
    let place = match word.place {
        Place::Text => 0,
        Place::Code => 3,
        Place::Heading => 4,
        Place::Subject => 5,
    };
    // `p` and `P` are different keys.
    let is_name = matches!(word.place, Place::Code | Place::Subject);
    let is_key = is_name && word.text == wanted;
    1 + place + u32::from(is_whole) + u32::from(is_key)
}

/// Splits a line of text, a point or a row of a table after the name with which it begins.
fn subject(line: &str) -> (&str, &str) {
    let text = line.trim_start_matches([' ', '-', '|']);
    let found = ["`", "**"].into_iter().find_map(|sign| {
        let (name, rest) = text.strip_prefix(sign)?.split_once(sign)?;
        Some((name, rest))
    });
    found.unwrap_or(("", line))
}

/// Follows the blocks of code from line to line.
#[derive(Default)]
struct Fence(Option<&'static str>);

impl Fence {
    /// Whether the line belongs to a block of code, also as its first or last line.
    fn has(&mut self, line: &str) -> bool {
        let line = line.trim();
        match self.0 {
            Some(end) => {
                if line == end {
                    self.0 = None;
                }
                true
            }
            None => {
                self.0 = ["```", "~~~"]
                    .into_iter()
                    .find(|start| line.starts_with(start));
                self.0.is_some()
            }
        }
    }
}

/// A heading with its level.
fn heading(line: &'static str) -> Option<(usize, &'static str)> {
    let text = line.trim_start_matches('#');
    let level = line.len() - text.len();
    ((1..=6).contains(&level) && text.starts_with(' ')).then(|| (level, text.trim()))
}

fn is_point(line: &str) -> bool {
    let rest = line.trim_start_matches(|c: char| c.is_ascii_digit());
    match rest.len() == line.len() {
        true => line.starts_with("- ") || line.starts_with("* "),
        false => rest.starts_with(". "),
    }
}

/// The blocks of a document with everything up to the next one, so that no text is lost.
fn blocks(text: &'static str) -> Vec<(Kind, &'static str)> {
    let mut starts: Vec<(Kind, usize)> = Vec::new();
    let mut fence = Fence::default();
    let (mut at, mut is_after_gap, mut was_code) = (0, true, false);
    for line in text.split_inclusive('\n') {
        let is_code = fence.has(line);
        let is_indented = line.starts_with([' ', '\t']);
        let last = starts.last().map(|(kind, _)| *kind);
        let is_new = is_after_gap || last == Some(Kind::Heading);
        let goes_on = (is_code && was_code) || (is_indented && last == Some(Kind::Point));
        let kind = if line.trim().is_empty() || goes_on {
            None
        } else if is_code {
            Some(Kind::Attached)
        } else if heading(line).is_some() {
            Some(Kind::Heading)
        } else if is_point(line) {
            Some(Kind::Point)
        } else if !is_new {
            None
        } else if line.starts_with('|') {
            Some(Kind::Attached)
        } else {
            Some(Kind::Paragraph)
        };
        // It stays in the block above it, so only its start matters.
        let is_bound =
            kind == Some(Kind::Attached) && last.is_some_and(|last| last != Kind::Heading);
        starts.extend(kind.filter(|_| !is_bound).map(|kind| (kind, at)));
        is_after_gap = line.trim().is_empty();
        was_code = is_code;
        at += line.len();
    }
    let ends = starts.iter().skip(1).map(|(_, at)| *at).chain([at]);
    let blocks = starts.iter().zip(ends);
    blocks
        .map(|((kind, start), end)| (*kind, &text[*start..end]))
        .collect()
}

fn split(document: &'static str, text: &'static str) -> Vec<Passage> {
    let blocks = blocks(text);
    let count = |text: &str| text.chars().count();
    // How long the list is that a point belongs to.
    let mut lists = BTreeMap::new();
    let mut first = 0;
    for part in blocks.chunk_by(|a, b| (a.0, b.0) == (Kind::Point, Kind::Point)) {
        let length: usize = part.iter().map(|(_, text)| count(text)).sum();
        lists.extend((first..first + part.len()).map(|at| (at, length)));
        first += part.len();
    }
    let mut passages = Vec::new();
    let mut headings: Vec<(usize, &str)> = Vec::new();
    let (mut start, mut end) = (0, 0);
    let mut last = None;
    for (at, (kind, block)) in blocks.iter().enumerate() {
        let current = &text[start..end];
        let length = count(current) + count(block);
        let is_alone = |at: usize, kind| kind == Kind::Point && lists[&at] > TOGETHER;
        let is_introduced = current.trim_end().ends_with(':');
        let joins = match (last, kind) {
            (None, _) | (_, Kind::Heading) => false,
            (Some(Kind::Heading), _) => true,
            _ if is_alone(at, *kind) => false,
            (Some(before), _) if is_alone(at - 1, before) => false,
            _ => length <= TOGETHER || (is_introduced && length <= PASSAGE),
        };
        if !joins {
            add(&mut passages, document, &headings, current);
            start = end;
        }
        if let Some((level, name)) = heading(block.lines().next().unwrap_or_default())
            && *kind == Kind::Heading
        {
            headings.retain(|(above, _)| *above < level && *above > 1);
            headings.push((level, name));
        }
        end += block.len();
        last = Some(*kind);
    }
    add(&mut passages, document, &headings, &text[start..end]);
    passages
}

/// Adds the text as one passage, or as several if it is too long.
fn add(
    passages: &mut Vec<Passage>,
    document: &'static str,
    headings: &[(usize, &'static str)],
    mut text: &'static str,
) {
    while let Some((most, _)) = text.char_indices().nth(PASSAGE) {
        let end = ['\n', ' ']
            .iter()
            .find_map(|sign| text[..most].rfind(*sign));
        let (part, rest) = text.split_at(end.map_or(most, |end| end + 1));
        passages.push(Passage::new(document, headings, part));
        text = rest;
    }
    if !text.is_empty() {
        passages.push(Passage::new(document, headings, text));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text of the first passage that a search finds.
    fn first(words: &str) -> &'static str {
        let answer = search(words);
        let (_, rest) = answer.split_once("\n\n[").expect(&answer);
        let number: usize = rest.split(']').next().unwrap().parse().unwrap();
        PASSAGES[number - 1].text
    }

    #[test]
    fn the_passages_are_short_and_lose_nothing() {
        for (name, text) in DOCUMENTS {
            let passages = split(name, text);
            let all: String = passages.iter().map(|passage| passage.text).collect();
            assert!(all == text, "{name} is not complete");
            for passage in passages {
                let length = passage.text.chars().count();
                assert!(length <= PASSAGE, "{}: {length}", passage.place());
            }
        }
        // Also if nothing can be cut well.
        let long: &str = "\u{e4}".repeat(2 * PASSAGE + 1).leak();
        assert_eq!(split("x", long).len(), 3);
    }

    #[test]
    fn code_has_no_headings_and_stays_with_its_text() {
        let text = "# A\n\nRun this:\n\n```sh\n# not one\n\nx\n```\n\n## B\n\n- c\n\n  ```\n  # d\n# e\n  ```\n";
        let passages = split("x", text);
        let found: Vec<_> = passages.iter().map(Passage::place).collect();
        assert_eq!(found, ["x > A", "x > B"]);
        for passage in PASSAGES.iter() {
            for heading in &passage.headings {
                assert!(!heading.starts_with("..."), "{heading}");
            }
        }
    }

    #[test]
    fn a_few_words_find_the_right_passage() {
        for (words, expected) in [
            ("max_workers", "max_workers = "),
            ("how do I run more workers?", "max_workers = "),
            ("more workers", "max_workers = "),
            ("what does H do?", "- `H`, or the button in the details"),
            ("HOLD task h", "- `H`, or the button in the details"),
            ("how do I promote merged work?", "until you promote it"),
            ("promote", "until you promote it"),
            ("copy text", "- Drag over text to select it"),
            ("clipboard tmux", "`set -g set-clipboard on`"),
            ("zoom the graph", "the picture of the graph"),
            ("idle_min", "idle_minutes = 60"),
            (
                "how do I open the web app on my phone?",
                "`choreographer web` serves a page for your phone",
            ),
            (
                "phone web",
                "`choreographer web` serves a page for your phone",
            ),
            ("approve_work permission", "`approve_work`"),
            ("my own themes", "based_on = \"gruvbox-dark\""),
            (
                "notifications on my phone",
                "The page can notify you on your phone",
            ),
            (
                "web app",
                "`choreographer web` serves a page for your phone",
            ),
        ] {
            let found = first(words);
            assert!(found.contains(expected), "{words}: {found}");
        }
    }

    #[test]
    fn an_answer_says_if_words_are_missing() {
        let answer = look_up(Some("max_workers zeppelin"), None).unwrap();
        assert!(answer.contains(env!("CARGO_PKG_VERSION")));
        assert!(answer.contains("No passage has all words"), "{answer}");
        assert!(search("zeppelin").contains("any of these words"));
        assert!(contents().contains("docs/settings.md > Color theme > Your own themes: "));
        assert!(look_up(None, Some(0)).is_err());
        assert!(look_up(None, Some(PASSAGES.len())).is_ok());
    }
}
