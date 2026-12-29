//! Finding something by a few typed letters: what matches, how well, and which letters did it.
//! Nothing here knows the terminal or what the entries are.
//!
//! This is no crate, because those for fuzzy search accept letters that are spread over the text,
//! and neither correct a wrong letter nor know numbers and states.

use std::ops::Range;

/// Shorter words are too similar to others to guess what was meant.
const GUESSED: usize = 4;

/// Something that can be found.
#[derive(Debug)]
pub struct Entry<'a> {
    pub number: Option<i64>,
    pub title: &'a str,
    /// A longer text. Only the part of it that matches is shown.
    pub text: &'a str,
    /// The words for its state, as in the list given to [`Query::new`].
    pub states: &'a [&'static str],
}

/// How well something matches. The smallest is the best.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Rank {
    /// A typing mistake never comes before a real match.
    is_guess: bool,
    /// A state is only a word in the title.
    is_other_state: bool,
    /// The word that matches worst, and all of them together.
    worst: Quality,
    sum: usize,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Quality {
    #[default]
    Exact,
    /// The start of a word in the title.
    Start,
    /// Another part of the title, or the start of the number.
    Part,
    Text,
}

/// What matched. The ranges are bytes, at the borders of characters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub rank: Rank,
    pub number: bool,
    pub title: Vec<Range<usize>>,
    pub excerpt: Option<Excerpt>,
}

/// The line of a longer text that matches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Excerpt {
    pub text: String,
    pub marks: Vec<Range<usize>>,
}

#[derive(Debug)]
enum Term {
    Word(Vec<char>),
    /// A state limits the result to the entries that have it, and those with the word in the title.
    State(&'static str),
}

#[derive(Debug)]
pub struct Query(Vec<Term>);

impl Query {
    /// `states` are the words that mean a state, of one or two words in lower case.
    pub fn new(text: &str, states: &[&'static str]) -> Self {
        let folded = Folded::new(text).chars.into_iter().collect::<String>();
        let words: Vec<_> = folded.split_whitespace().collect();
        let mut terms = Vec::new();
        let mut index = 0;
        while index < words.len() {
            let state = |count: usize| {
                let words = words.get(index..index + count)?.join(" ");
                states.iter().find(|state| **state == words)
            };
            let (term, count) = match (state(2), state(1)) {
                (Some(state), _) => (Term::State(state), 2),
                (_, Some(state)) => (Term::State(state), 1),
                _ => {
                    let word = words[index];
                    // A task can be written as #12.
                    let number = word.strip_prefix('#').filter(|rest| is_number(rest));
                    (Term::Word(number.unwrap_or(word).chars().collect()), 1)
                }
            };
            terms.push(term);
            index += count;
        }
        Self(terms)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The first word that means a state.
    pub fn state(&self) -> Option<&'static str> {
        self.0.iter().find_map(|term| match term {
            Term::State(state) => Some(*state),
            Term::Word(_) => None,
        })
    }

    /// Every word has to match.
    pub fn find(&self, entry: &Entry<'_>) -> Option<Found> {
        let (title, text) = (Folded::new(entry.title), Folded::new(entry.text));
        let mut found = Found::default();
        let mut in_text = Vec::new();
        for term in &self.0 {
            let quality = match term {
                Term::State(state) => {
                    let (spots, is_start) = title.find(&state.chars().collect::<Vec<_>>());
                    let has_word = is_start && !spots.is_empty();
                    if has_word {
                        found.title.extend(spots);
                    }
                    if !entry.states.contains(state) {
                        if !has_word {
                            return None;
                        }
                        found.rank.is_other_state = true;
                    }
                    Quality::Exact
                }
                Term::Word(word) => {
                    let (spots, is_start) = title.find(word);
                    let is_in_title = !spots.is_empty();
                    found.title.extend(spots);
                    let digits: String = word.iter().collect();
                    let number = entry.number.map(|number| number.to_string());
                    let is_exact = number.as_ref() == Some(&digits);
                    let starts_number = number.is_some_and(|number| number.starts_with(&digits));
                    found.number |= starts_number;
                    if is_exact {
                        Quality::Exact
                    } else if is_in_title && is_start {
                        Quality::Start
                    } else if is_in_title || starts_number {
                        Quality::Part
                    } else {
                        let (spots, _) = text.find(word);
                        if spots.is_empty() {
                            found.title.push(title.guess(word)?);
                            found.rank.is_guess = true;
                            Quality::Start
                        } else {
                            in_text.extend(spots);
                            Quality::Text
                        }
                    }
                }
            };
            found.rank.worst = found.rank.worst.max(quality);
            found.rank.sum += quality as usize;
        }
        found.title = merged(found.title);
        found.excerpt = excerpt(entry.text, in_text);
        Some(found)
    }
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// A text without upper case and accents, and where each character comes from.
struct Folded {
    chars: Vec<char>,
    bytes: Vec<Range<usize>>,
}

impl Folded {
    fn new(text: &str) -> Self {
        let mut folded = Self {
            chars: Vec::with_capacity(text.len()),
            bytes: Vec::with_capacity(text.len()),
        };
        for (start, character) in text.char_indices() {
            let bytes = start..start + character.len_utf8();
            // An accent of its own belongs to the letter before.
            if ('\u{300}'..='\u{36f}').contains(&character) {
                if let Some(last) = folded.bytes.last_mut() {
                    last.end = bytes.end;
                }
                continue;
            }
            for lower in character.to_lowercase() {
                let plain = plain(lower);
                if plain.is_empty() {
                    // The lower case of some letters has an accent of its own.
                    if !('\u{300}'..='\u{36f}').contains(&lower) {
                        folded.chars.push(lower);
                        folded.bytes.push(bytes.clone());
                    }
                }
                for character in plain.chars() {
                    folded.chars.push(character);
                    folded.bytes.push(bytes.clone());
                }
            }
        }
        folded
    }

    /// Where a word is, and whether these places are starts of words. If there are any starts,
    /// other places do not matter.
    fn find(&self, word: &[char]) -> (Vec<Range<usize>>, bool) {
        if word.is_empty() || word.len() > self.chars.len() {
            return (Vec::new(), false);
        }
        let places = (0..=self.chars.len() - word.len())
            .filter(|&at| self.chars[at..at + word.len()] == *word);
        let (starts, others): (Vec<_>, Vec<_>) =
            places.partition(|&at| at == 0 || !self.is_letter(at - 1) || !self.is_letter(at));
        let is_start = !starts.is_empty();
        let places = if is_start { starts } else { others }.into_iter();
        let spots = places.map(|at| self.place(at..at + word.len()));
        (spots.collect(), is_start)
    }

    fn is_letter(&self, at: usize) -> bool {
        self.chars[at].is_alphanumeric()
    }

    fn place(&self, range: Range<usize>) -> Range<usize> {
        self.bytes[range.start].start..self.bytes[range.end - 1].end
    }

    /// The start of a word that differs by one typing mistake.
    fn guess(&self, word: &[char]) -> Option<Range<usize>> {
        if word.len() < GUESSED || word.iter().all(char::is_ascii_digit) {
            return None;
        }
        let mut start = 0;
        for letters in self.chars.split(|character| !character.is_alphanumeric()) {
            // The user may not have typed the end yet.
            let lengths = [word.len(), word.len() + 1, word.len() - 1].into_iter();
            let mut lengths = lengths.filter(|length| *length <= letters.len());
            if let Some(length) = lengths.find(|length| is_similar(word, &letters[..*length])) {
                return Some(self.place(start..start + length));
            }
            start += letters.len() + 1;
        }
        None
    }
}

/// Whether one letter is wrong, missing or too much, or two neighbors are swapped.
fn is_similar(one: &[char], other: &[char]) -> bool {
    let same = |(a, b): &(&char, &char)| a == b;
    let start = one.iter().zip(other).take_while(same).count();
    let (one, other) = (&one[start..], &other[start..]);
    let end = one.iter().rev().zip(other.iter().rev());
    let end = end.take_while(same).count();
    match (&one[..one.len() - end], &other[..other.len() - end]) {
        ([a, b], [c, d]) => a == d && b == c,
        (one, other) => one.len() <= 1 && other.len() <= 1,
    }
}

/// The letters without an accent of a Latin letter in lower case, or nothing for all others.
fn plain(letter: char) -> &'static str {
    match letter {
        'à'..='å' | 'ā' | 'ă' | 'ą' | 'ǎ' => "a",
        'æ' => "ae",
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
        'ď' | 'đ' => "d",
        'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
        'ĥ' | 'ħ' => "h",
        'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' | 'ǐ' => "i",
        'ĵ' => "j",
        'ķ' => "k",
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => "l",
        'ñ' | 'ń' | 'ņ' | 'ň' => "n",
        'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' | 'ǒ' => "o",
        'œ' => "oe",
        'ŕ' | 'ŗ' | 'ř' => "r",
        'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => "s",
        'ß' => "ss",
        'ţ' | 'ť' | 'ŧ' | 'ț' => "t",
        'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' | 'ǔ' => "u",
        'ŵ' => "w",
        'ý' | 'ÿ' | 'ŷ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        _ => "",
    }
}

/// Sorts places, and joins those that touch.
fn merged(mut places: Vec<Range<usize>>) -> Vec<Range<usize>> {
    places.sort_by_key(|place| place.start);
    let mut merged: Vec<Range<usize>> = Vec::new();
    for place in places {
        match merged.last_mut() {
            Some(last) if place.start <= last.end => last.end = last.end.max(place.end),
            _ => merged.push(place),
        }
    }
    merged
}

/// The line with the first place, and the other places in it.
fn excerpt(text: &str, places: Vec<Range<usize>>) -> Option<Excerpt> {
    let places = merged(places);
    let first = places.first()?;
    let start = text[..first.start].rfind('\n').map_or(0, |at| at + 1);
    let end = text[first.end..].find('\n');
    let end = end.map_or(text.len(), |at| first.end + at);
    let line = text[start..end].trim_end();
    let start = start + (line.len() - line.trim_start().len());
    let places = places.iter().take_while(|place| place.end <= end);
    Some(Excerpt {
        text: line.trim_start().into(),
        marks: places
            .map(|place| place.start - start..place.end - start)
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATES: [&str; 2] = ["running", "on hold"];

    /// The numbers of what is found, the best first.
    fn found(query: &str, entries: &[(i64, &str, &str, &[&'static str])]) -> Vec<i64> {
        let query = Query::new(query, &STATES);
        let found = entries.iter().filter_map(|&(number, title, text, states)| {
            let entry = Entry {
                number: Some(number),
                title,
                text,
                states,
            };
            Some((query.find(&entry)?.rank, number))
        });
        let mut found: Vec<_> = found.collect();
        found.sort_by_key(|(rank, _)| *rank);
        found.into_iter().map(|(_, number)| number).collect()
    }

    #[test]
    fn the_best_match_comes_first() {
        let entries: [(i64, &str, &str, &[&str]); 6] = [
            (1, "Steam engine", "", &[]),
            (2, "Colors", "The stream of 7 messages", &[]),
            (3, "Upstream changes", "", &[]),
            (4, "Show the stream", "", &[]),
            (7, "Colors of the board", "", &[]),
            (70, "Version 7 of the help", "", &[]),
        ];
        assert_eq!(found("stream", &entries), [4, 3, 2, 1]);
        assert_eq!(found("7", &entries), [7, 70, 2]);
        assert_eq!(found("#7", &entries), [7, 70, 2]);
        // All words count, in any order and with any case.
        assert_eq!(found("board COL", &entries), [7]);
        assert_eq!(found("board stream", &entries), [] as [i64; 0]);
        assert_eq!(found("", &entries).len(), 6);
    }

    #[test]
    fn one_typing_mistake_is_fine() {
        let entries: [(i64, &str, &str, &[&str]); 1] = [(1, "Keep the scrollbar", "", &[])];
        for query in [
            "scrolbar",
            "scorllbar",
            "scrollbarr",
            "sceoll",
            "keep scrll",
        ] {
            assert_eq!(found(query, &entries), [1], "{query}");
        }
        for query in ["scorlbra", "kep the xyz", "teh"] {
            assert!(found(query, &entries).is_empty(), "{query}");
        }
    }

    #[test]
    fn a_state_limits_the_result_but_not_titles_with_the_word() {
        let entries: [(i64, &str, &str, &[&str]); 4] = [
            (1, "Show the running time", "", &[]),
            (2, "Colors", "for what is running", &[]),
            (3, "Limit the time", "", &["running"]),
            (4, "Colors", "", &["on hold"]),
        ];
        assert_eq!(found("running", &entries), [3, 1]);
        assert_eq!(found("time Running", &entries), [3, 1]);
        assert_eq!(found("colors on hold", &entries), [4]);
        assert_eq!(found("runnin", &entries), [1, 2], "no state yet");
    }

    #[test]
    fn the_letters_that_match_are_marked_in_every_script() {
        let marked = |query: &str, title: &str, text: &str| {
            let entry = Entry {
                number: None,
                title,
                text,
                states: &[],
            };
            let found = Query::new(query, &STATES).find(&entry).unwrap();
            let marks = |text: &str, marks: &[Range<usize>]| -> Vec<String> {
                marks.iter().map(|mark| text[mark.clone()].into()).collect()
            };
            let excerpt = found.excerpt.map(|part| marks(&part.text, &part.marks));
            (marks(title, &found.title), excerpt.unwrap_or_default())
        };
        let title = |query, title| marked(query, title, "").0;
        assert_eq!(title("uber gross", "日本 Über Größe"), ["Über", "Größ"]);
        assert_eq!(title("cafe", "Das Cafe\u{301}s"), ["Cafe\u{301}"]);
        assert_eq!(title("本", "🦀 日本"), ["本"]);
        assert_eq!(title("istanbul", "İstanbul"), ["İstanbul"]);
        assert_eq!(title("ab bc", "xabc"), ["abc"], "they overlap");
        let text = "Größe\n  Die Übersicht, ä über\nüber";
        assert_eq!(marked("uber", "x", text).1, ["Über", "über"]);
    }
}
