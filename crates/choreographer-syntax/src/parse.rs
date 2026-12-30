//! Parses a text and runs the queries of its grammar.

use crate::language::{Grammar, Language, Meaning, markdown_inline};
use crate::{Kind, Token};
use std::cell::Cell;
use std::ops::{ControlFlow, Range};
use std::time::{Duration, Instant};
use tree_sitter::{
    Node, ParseOptions, Parser, Point, Query, QueryCursor, QueryCursorOptions, StreamingIterator,
    Tree,
};

/// How deep languages can be inside each other, such as a style in HTML in Markdown.
const MAX_DEPTH: usize = 3;
/// How many matches a query may follow at the same time. Without a limit, deeply nested code takes
/// very long.
const MAX_MATCHES: u32 = 256;

/// A part of the text with a meaning. Captures are nested or apart from each other.
struct Capture {
    range: Range<usize>,
    /// Of two with the same range, the one with the higher number wins.
    priority: (usize, usize),
    meaning: Meaning,
}

/// Returns nothing if it takes too long.
pub fn tokens(
    language: Language,
    text: &str,
    enclosures: &[(&str, &str)],
    limit: &Limit,
) -> Option<Vec<Token>> {
    let grammar = language.load();
    let mut best = parse(grammar, text, &[], limit)?;
    let mut opened = None;
    let mut errors = count_errors(&best, limit)?;
    for (start, end) in enclosures {
        // Without its end, everything would be inside, which is rare.
        let Some(end) = text.find(end).filter(|_| errors > 0) else {
            continue;
        };
        if text.find(start).is_some_and(|start| start < end) {
            continue;
        }
        let candidate = format!("{start}\n{text}");
        let tree = parse(grammar, &candidate, &[], limit)?;
        let count = count_errors(&tree, limit)?;
        // Any part of a file has a few errors.
        if count * 2 < errors {
            (best, errors) = (tree, count);
            opened = Some((start.len() + 1, candidate));
        }
    }
    let (skipped, text) = match &opened {
        Some((skipped, candidate)) => (*skipped, &**candidate),
        None => (0, text),
    };
    let mut captures = Vec::new();
    collect(grammar, &best, text, 0, limit, &mut captures)?;
    let mut tokens = flatten(captures, text);
    tokens.retain_mut(|token| {
        token.range =
            token.range.start.saturating_sub(skipped)..token.range.end.saturating_sub(skipped);
        !token.range.is_empty()
    });
    Some(tokens)
}

/// Parses only the ranges, or everything if there are none. Returns nothing if it takes too long,
/// or if the grammar cannot handle the text.
pub fn parse(
    grammar: &Grammar,
    text: &str,
    ranges: &[tree_sitter::Range],
    limit: &Limit,
) -> Option<Tree> {
    let parts = ranges
        .iter()
        .map(|range| &text[range.start_byte..range.end_byte]);
    let is_safe = if ranges.is_empty() {
        (grammar.is_safe)(text)
    } else {
        (grammar.is_safe)(&parts.collect::<String>())
    };
    if !is_safe {
        return None;
    }
    let mut parser = Parser::new();
    parser.set_language(&grammar.language).ok()?;
    parser.set_included_ranges(ranges).ok()?;
    let bytes = text.as_bytes();
    let mut check = |_: &_| limit.check();
    parser.parse_with_options(
        &mut |offset, _| bytes.get(offset..).unwrap_or_default(),
        None,
        Some(ParseOptions::new().progress_callback(&mut check)),
    )
}

/// Stops when it takes too long.
pub struct Limit {
    deadline: Instant,
    checks: Cell<usize>,
    is_over: Cell<bool>,
}

impl Limit {
    /// So much work is always allowed, in calls of [`Limit::check`]. Otherwise, a computer that is
    /// busy with something else could leave a short text without colors.
    const MIN_CHECKS: usize = 5;

    pub fn new(time: Duration) -> Self {
        Self {
            deadline: Instant::now() + time,
            checks: Cell::new(0),
            is_over: Cell::new(false),
        }
    }

    pub fn check(&self) -> ControlFlow<()> {
        let checks = self.checks.get() + 1;
        self.checks.set(checks);
        if checks > Self::MIN_CHECKS && Instant::now() >= self.deadline {
            self.is_over.set(true);
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }
}

/// How many places of the text the parser did not understand.
fn count_errors(tree: &Tree, limit: &Limit) -> Option<usize> {
    let mut cursor = tree.walk();
    let mut count = 0;
    loop {
        let node = cursor.node();
        count += usize::from(node.is_error() || node.is_missing());
        if node.has_error() && cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return Some(count);
            }
        }
        if limit.check().is_break() {
            return None;
        }
    }
}

/// Runs a query, and calls `handle` with the number of the pattern and the captures of each match.
/// Returns nothing if it takes too long.
fn run<'tree>(
    query: &Query,
    tree: &'tree Tree,
    text: &str,
    limit: &Limit,
    mut handle: impl FnMut(usize, &[tree_sitter::QueryCapture<'tree>]),
) -> Option<()> {
    let mut check = |_: &_| limit.check();
    let mut cursor = QueryCursor::new();
    cursor.set_match_limit(MAX_MATCHES);
    let options = QueryCursorOptions::new().progress_callback(&mut check);
    let mut matches =
        cursor.matches_with_options(query, tree.root_node(), text.as_bytes(), options);
    while let Some(found) = matches.next() {
        handle(found.pattern_index, found.captures());
    }
    // The query just ends when it is stopped.
    (!limit.is_over.get()).then_some(())
}

fn collect(
    grammar: &Grammar,
    tree: &Tree,
    text: &str,
    depth: usize,
    limit: &Limit,
    captures: &mut Vec<Capture>,
) -> Option<()> {
    run(&grammar.highlights, tree, text, limit, |pattern, found| {
        for capture in found {
            if let Some(meaning) = grammar.meanings[capture.index as usize] {
                captures.push(Capture {
                    range: capture.node.byte_range(),
                    priority: (depth, pattern),
                    meaning,
                });
            }
        }
    })?;
    let Some(query) = grammar.injections.as_ref().filter(|_| depth < MAX_DEPTH) else {
        return Some(());
    };
    let index = |name| query.capture_index_for_name(name);
    let (content, name) = (index("injection.content"), index("injection.language"));
    let mut inside = Vec::new();
    run(query, tree, text, limit, |pattern, found| {
        let node = |index: Option<u32>| {
            let mut found = found.iter();
            found.find(|c| Some(c.index) == index).map(|c| c.node)
        };
        let mut settings = query.property_settings(pattern).iter();
        let fixed = settings.find(|setting| &*setting.key == "injection.language");
        let language = match fixed {
            Some(setting) => setting.value.as_deref(),
            None => node(name).and_then(|name| text.get(name.byte_range())),
        };
        let grammar = match language {
            Some("markdown_inline") => Some(markdown_inline()),
            Some(name) => Language::from_name(name).map(Language::load),
            None => None,
        };
        inside.extend(grammar.zip(node(content)));
    })?;
    for (grammar, node) in inside {
        let ranges = without_children(node);
        // Without any range, it would parse everything.
        if !ranges.is_empty() {
            let tree = parse(grammar, text, &ranges, limit)?;
            collect(grammar, &tree, text, depth + 1, limit, captures)?;
        }
    }
    Some(())
}

/// The text of a node that does not belong to its named children, such as a paragraph without the
/// `>` of a quote.
fn without_children(node: Node<'_>) -> Vec<tree_sitter::Range> {
    let mut ranges = Vec::new();
    let mut start: (usize, Point) = (node.start_byte(), node.start_position());
    let mut add = |start: (usize, Point), end: (usize, Point)| {
        if start.0 < end.0 {
            ranges.push(tree_sitter::Range {
                start_byte: start.0,
                end_byte: end.0,
                start_point: start.1,
                end_point: end.1,
            });
        }
    };
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        add(start, (child.start_byte(), child.start_position()));
        start = (child.end_byte(), child.end_position());
    }
    add(start, (node.end_byte(), node.end_position()));
    ranges
}

/// Turns nested captures into tokens next to each other. The innermost capture decides.
fn flatten(mut captures: Vec<Capture>, text: &str) -> Vec<Token> {
    captures.sort_by_key(|c| (c.range.start, std::cmp::Reverse(c.range.end), c.priority));
    let mut tokens: Vec<Token> = Vec::new();
    let mut position = 0;
    let mut advance = |to: usize, meaning: Option<Kind>| {
        // The grammars only see bytes, and a broken one must not cause a panic later.
        let range = position..to;
        if range.is_empty() || !text.is_char_boundary(to) {
            return;
        }
        position = to;
        let Some(kind) = meaning else {
            return;
        };
        match tokens.last_mut() {
            Some(last) if last.kind == kind && last.range.end == range.start => {
                last.range.end = range.end;
            }
            _ => tokens.push(Token { range, kind }),
        }
    };
    let mut open: Vec<(usize, Meaning)> = Vec::new();
    for capture in captures {
        while let Some((end, meaning)) = open.pop_if(|(end, _)| *end <= capture.range.start) {
            advance(end, meaning);
        }
        let outer = open.last();
        advance(capture.range.start, outer.and_then(|(_, meaning)| *meaning));
        let end = outer.map_or(text.len(), |(end, _)| *end);
        open.push((capture.range.end.min(end), capture.meaning));
    }
    while let Some((end, meaning)) = open.pop() {
        advance(end, meaning);
    }
    tokens
}
