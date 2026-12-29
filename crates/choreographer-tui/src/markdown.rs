//! Formats Markdown for the terminal.
//!
//! [`Markdown::format`] turns a text and a width into lines, which any widget can draw. Links are
//! a part of their styles, see [`crate::links`]. Text without Markdown looks as it was written:
//! line breaks and empty lines stay.

pub mod addresses;
mod code;
pub mod growing;
mod layout;
mod open;

use crate::links::{Address, Links, is_unsafe};
use crate::selection::{decoration, is_decoration, is_line_break};
use crate::theme;
use choreographer_syntax::{Language, Lines, Token, highlight};
use layout::Spans;
use pulldown_cmark::{
    Alignment, CodeBlockKind, Event, HeadingLevel, LinkType, Options, Parser, Tag, TagEnd,
};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

/// Formats texts, and remembers the result as long as it is drawn.
#[derive(Debug, Default)]
pub struct Markdown {
    links: Links,
    /// By their width and their source.
    texts: RefCell<HashMap<usize, HashMap<String, Text>>>,
}

#[derive(Debug)]
struct Text {
    lines: Rc<[Line<'static>]>,
    /// For each line, the line of the source where it comes from. These numbers never fall.
    origins: Rc<[usize]>,
    /// The numbers of its links.
    links: Vec<u32>,
    /// It was needed since the last [`Markdown::start_frame`].
    is_used: bool,
}

impl Markdown {
    /// The addresses, for the backend that writes them to the terminal.
    pub fn links(&self) -> &Links {
        &self.links
    }

    /// Forgets what the last frame did not show. Call it before each frame.
    pub fn start_frame(&self) {
        let mut texts = self.texts.borrow_mut();
        for text in texts.values_mut().flat_map(HashMap::values_mut) {
            if !text.is_used {
                text.links.iter().for_each(|link| self.links.remove(*link));
            }
        }
        texts.retain(|_, texts| {
            texts.retain(|_, text| std::mem::take(&mut text.is_used));
            !texts.is_empty()
        });
    }

    /// Returns the lines of a text, each with at most `width` columns. Text without a color of its
    /// own gets the one of the place where it is drawn.
    pub fn format(&self, source: &str, width: usize) -> Rc<[Line<'static>]> {
        self.format_with_origins(source, width).0
    }

    /// Like [`Markdown::format`]. The numbers say from which line of the source each line comes.
    pub fn format_with_origins(
        &self,
        source: &str,
        width: usize,
    ) -> (Rc<[Line<'static>]>, Rc<[usize]>) {
        let mut texts = self.texts.borrow_mut();
        let texts = texts.entry(width).or_default();
        if let Some(text) = texts.get_mut(source) {
            text.is_used = true;
            return (text.lines.clone(), text.origins.clone());
        }
        let text = format(source, width, &self.links);
        let result = (text.lines.clone(), text.origins.clone());
        texts.insert(source.to_owned(), text);
        result
    }
}

/// The lines of a text that are visible when it is formatted. Others, such as the fence of a code
/// block, only say how something looks.
pub fn visible_lines(source: &str) -> Vec<usize> {
    // Which lines these are does not depend on the width.
    let mut lines = format(source, 80, &Links::default()).origins.to_vec();
    lines.dedup();
    lines
}

/// The code of the last block in a text, as it was written.
pub fn last_code(source: &str) -> Option<Rc<str>> {
    let links = Links::default();
    let text = format(source, 80, &links);
    let mut numbers = text.links.iter().rev();
    numbers.find_map(|number| links.code(theme::mark(*number).underline_color?))
}

fn format(source: &str, width: usize, links: &Links) -> Text {
    let written = source;
    let source = source.replace("\r\n", "\n").replace('\t', "    ");
    let source = source.replace(|c| c != '\n' && is_unsafe(c), "");
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let parser = Parser::new_ext(&source, options);
    let definitions = parser.reference_definitions().iter();
    let mut definitions: Vec<_> = definitions.map(|(_, found)| found.span.clone()).collect();
    definitions.sort_by_key(|span| std::cmp::Reverse(span.start));
    let mut formatter = Formatter {
        written,
        source: &source,
        breaks: source.match_indices('\n').map(|(at, _)| at).collect(),
        width,
        links,
        numbers: Vec::new(),
        lines: Vec::new(),
        origins: Vec::new(),
        current: Vec::new(),
        current_line: 0,
        position: 0,
        styles: Vec::new(),
        containers: Vec::new(),
        lists: Vec::new(),
        open_links: Vec::new(),
        addresses: addresses::find(&source),
        address_end: 0,
        definitions,
        code: None,
        has_slow_code: false,
        table: None,
    };
    for (event, range) in parser.into_offset_iter() {
        formatter.handle(event, range);
    }
    formatter.flush();
    formatter.add_definitions(source.len());
    Text {
        lines: formatter.lines.into(),
        origins: formatter.origins.into(),
        links: formatter.numbers,
        is_used: true,
    }
}

/// A line of code in its colors.
fn code_spans(line: &str, tokens: &[Token]) -> Spans {
    let style = Style::new().fg(theme::TEXT);
    let mut spans = Spans::new();
    let mut end = 0;
    for token in tokens {
        spans.push(Span::styled(line[end..token.range.start].to_owned(), style));
        let text = line[token.range.clone()].to_owned();
        spans.push(text.fg(theme::syntax(token.kind)));
        end = token.range.end;
    }
    spans.push(Span::styled(line[end..].to_owned(), style));
    spans
}

/// What gives all lines inside it something at their start.
enum Container {
    Quote,
    Item {
        /// Until its first line is there.
        marker: Option<String>,
        width: usize,
    },
}

const BAR: &str = "\u{2502} ";
const QUOTE: &str = "\u{2503} ";

struct OpenLink {
    address: String,
    /// It has an address that may be opened.
    is_link: bool,
    text: String,
}

struct Code {
    first_line: usize,
    language: Option<Language>,
    text: String,
}

struct Table {
    alignments: Vec<Alignment>,
    rows: Vec<Vec<Spans>>,
}

struct Formatter<'a> {
    /// Before anything was replaced. It has the same lines.
    written: &'a str,
    source: &'a str,
    /// Where its lines end.
    breaks: Vec<usize>,
    width: usize,
    links: &'a Links,
    numbers: Vec<u32>,
    lines: Vec<Line<'static>>,
    origins: Vec<usize>,
    /// The text since the last line break.
    current: Spans,
    /// The line of the source where it starts.
    current_line: usize,
    /// Where the source continues after what is in the lines and in `current`.
    position: usize,
    styles: Vec<Style>,
    containers: Vec<Container>,
    /// The number of the next item in each open list. Nothing if it has bullets.
    lists: Vec<Option<u64>>,
    open_links: Vec<OpenLink>,
    /// Addresses in the text without any Markdown, and the end of the last one that was added.
    addresses: Vec<Range<usize>>,
    address_end: usize,
    /// Definitions of links that were not reached yet, from the last to the first. The parser
    /// leaves them out, but no text may disappear.
    definitions: Vec<Range<usize>>,
    code: Option<Code>,
    /// The code of a block took too long, so the next ones are not tried any more.
    has_slow_code: bool,
    table: Option<Table>,
}

impl Formatter<'_> {
    fn handle(&mut self, event: Event<'_>, range: Range<usize>) {
        match event {
            Event::Start(tag) => self.start(tag, range),
            Event::End(tag) => self.end(tag, range),
            Event::Text(text) => match &mut self.code {
                Some(code) => code.text.push_str(&text),
                None => self.text(&text, range),
            },
            Event::Code(code) => {
                let addresses = addresses::find(&code);
                let is_address = addresses.first() == Some(&(0..code.len()));
                let link = if is_address { self.link(&code) } else { None };
                let style = link.unwrap_or(Style::new().fg(theme::CODE));
                self.push(&code, style, range);
            }
            Event::Html(text) | Event::InlineHtml(text) => {
                if *text == self.source[range.clone()] {
                    self.raw(range);
                } else {
                    self.text(&text, range);
                }
            }
            Event::SoftBreak | Event::HardBreak => self.flush(),
            Event::Rule => {
                self.flush();
                self.reach(range.start);
                let line = decoration("\u{2500}".repeat(self.room()).fg(theme::SECONDARY));
                self.add(vec![(self.line_at(range.start), vec![line])]);
                self.finish(range);
            }
            Event::TaskListMarker(is_done) => {
                let mark = if is_done { "[x] " } else { "[ ] " };
                match self.containers.last_mut() {
                    Some(Container::Item {
                        marker: Some(marker),
                        width,
                    }) if marker == "\u{2022} " => (*marker, *width) = (mark.into(), mark.len()),
                    _ => self.push(mark, Style::new(), range),
                }
            }
            // These are not enabled.
            Event::InlineMath(text) | Event::DisplayMath(text) | Event::FootnoteReference(text) => {
                self.text(&text, range);
            }
        }
    }

    fn start(&mut self, tag: Tag<'_>, range: Range<usize>) {
        match tag {
            Tag::Paragraph | Tag::HtmlBlock => self.flush(),
            Tag::Heading { level, .. } => {
                self.flush();
                self.styles.push(match level {
                    HeadingLevel::H1 | HeadingLevel::H2 => Style::new().fg(theme::HEADING).bold(),
                    _ => Style::new().bold(),
                });
            }
            Tag::BlockQuote(_) => {
                self.flush();
                self.reach(range.start);
                self.containers.push(Container::Quote);
                self.styles.push(Style::new().fg(theme::SECONDARY));
            }
            Tag::CodeBlock(kind) => {
                self.flush();
                self.reach(range.start);
                let line = self.line_at(range.start);
                let (first_line, language) = match &kind {
                    // More can follow the name, such as in `rust,ignore`.
                    CodeBlockKind::Fenced(info) => {
                        let name = info.split([' ', ',', '{']).next().unwrap_or_default();
                        (line + 1, Language::from_name(name))
                    }
                    CodeBlockKind::Indented => (line, None),
                };
                self.code = Some(Code {
                    first_line,
                    language,
                    text: String::new(),
                });
            }
            Tag::List(first) => {
                self.flush();
                self.lists.push(first);
            }
            Tag::Item => {
                self.flush();
                self.reach(range.start);
                let marker = match self.lists.last_mut() {
                    Some(Some(number)) => {
                        // Numbers that were left out were probably left out on purpose.
                        let text = self.source[range].trim_start();
                        let digits = text.find(|c: char| !c.is_ascii_digit()).unwrap_or(0);
                        let written = text[..digits].parse().unwrap_or(0);
                        let shown = written.max(*number);
                        *number = shown + 1;
                        let end = if text[digits..].starts_with(')') {
                            ')'
                        } else {
                            '.'
                        };
                        format!("{shown}{end} ")
                    }
                    _ => "\u{2022} ".into(),
                };
                let width = marker.chars().count();
                let marker = Some(marker);
                self.containers.push(Container::Item { marker, width });
            }
            Tag::Table(alignments) => {
                self.flush();
                self.reach(range.start);
                let rows = Vec::new();
                self.table = Some(Table { alignments, rows });
            }
            Tag::TableHead | Tag::TableRow => {
                if let Some(table) = &mut self.table {
                    table.rows.push(Vec::new());
                }
            }
            Tag::Emphasis => self.styles.push(Style::new().italic()),
            Tag::Strong => self.styles.push(Style::new().bold()),
            Tag::Strikethrough => {
                if self.source[range.clone()].starts_with("~~") {
                    self.styles.push(Style::new().crossed_out());
                } else {
                    // Mostly it is something like `HEAD~1..HEAD~2`.
                    self.push("~", Style::new(), range.start..range.start + 1);
                    self.styles.push(Style::new());
                }
            }
            Tag::Link {
                link_type,
                dest_url,
                ..
            } => {
                let address = match link_type {
                    LinkType::Email => format!("mailto:{dest_url}"),
                    _ => dest_url.into_string(),
                };
                self.open_link(address);
            }
            Tag::Image { dest_url, .. } => self.open_link(dest_url.into_string()),
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd, range: Range<usize>) {
        match tag {
            TagEnd::Paragraph | TagEnd::HtmlBlock => self.flush(),
            TagEnd::Heading(_) => {
                self.flush();
                self.styles.pop();
                self.finish(range);
            }
            TagEnd::BlockQuote(_) => {
                self.flush();
                self.styles.pop();
                self.containers.pop();
            }
            TagEnd::CodeBlock => {
                let Some(block) = self.code.take() else {
                    return;
                };
                let code = block.text.replace(|c| c != '\n' && is_unsafe(c), "");
                let room = self.room().saturating_sub(BAR.chars().count());
                let code = code.strip_suffix('\n').unwrap_or(&code);
                let tokens = self.tokens(block.language, code);
                let mut lines = Vec::new();
                if !code.trim().is_empty() {
                    let code = code::as_written(self.written, block.first_line, code);
                    let (style, number) = self.links.add_code(&code);
                    self.numbers.push(number);
                    lines.push((block.first_line, code::button(style, room)));
                }
                for (index, line) in code.split('\n').enumerate() {
                    let tokens = tokens.get(index).map_or(&[][..], Vec::as_slice);
                    for mut spans in layout::wrap_code(&code_spans(line, tokens), room) {
                        spans.insert(0, decoration(BAR.fg(theme::CODE)));
                        lines.push((block.first_line + index, spans));
                    }
                }
                self.add(lines);
                self.finish(range);
            }
            TagEnd::List(_) => {
                self.flush();
                self.lists.pop();
            }
            TagEnd::Item => {
                self.flush();
                // It is empty.
                if let Some(Container::Item {
                    marker: Some(_), ..
                }) = self.containers.last()
                {
                    self.add(vec![(self.line_at(range.start), Vec::new())]);
                    self.finish(range);
                }
                self.containers.pop();
            }
            TagEnd::Table => {
                if let Some(table) = self.table.take() {
                    let room = self.room();
                    let first = self.line_at(range.start);
                    let lines = layout::table(&table.alignments, table.rows, room).into_iter();
                    // Below the names is a line that only says how the columns look.
                    let lines = lines.map(|(row, line)| (first + row + usize::from(row > 0), line));
                    self.add(lines.collect());
                }
                self.finish(range);
            }
            TagEnd::TableCell => {
                let cell = std::mem::take(&mut self.current);
                let row = self.table.as_mut().and_then(|table| table.rows.last_mut());
                if let Some(row) = row {
                    row.push(cell);
                }
            }
            TagEnd::Emphasis | TagEnd::Strong => drop(self.styles.pop()),
            TagEnd::Strikethrough => {
                self.styles.pop();
                if !self.source[range.clone()].starts_with("~~") {
                    self.push("~", Style::new(), range.end - 1..range.end);
                }
            }
            TagEnd::Link | TagEnd::Image => self.close_link(range),
            _ => {}
        }
    }

    fn tokens(&mut self, language: Option<Language>, code: &str) -> Lines {
        let Some(language) = language.filter(|_| !self.has_slow_code) else {
            return Lines::new();
        };
        let tokens = highlight(language, code);
        self.has_slow_code = tokens.is_none();
        tokens.unwrap_or_default()
    }

    /// Returns the style of a new link, if the address may be opened.
    fn link(&mut self, address: &str) -> Option<Style> {
        if self.open_links.iter().any(|link| link.is_link) {
            return None;
        }
        let (style, number) = self.links.add(Address::new(address)?);
        self.numbers.push(number);
        Some(style)
    }

    fn open_link(&mut self, address: String) {
        let style = self.link(&address);
        self.styles.push(style.unwrap_or_default());
        self.open_links.push(OpenLink {
            address,
            is_link: style.is_some(),
            text: String::new(),
        });
    }

    fn close_link(&mut self, range: Range<usize>) {
        let Some(link) = self.open_links.last() else {
            return;
        };
        let (address, is_empty) = (link.address.clone(), link.text.trim().is_empty());
        if is_empty {
            self.push(&address, Style::new(), range.clone());
        }
        self.styles.pop();
        let Some(link) = self.open_links.pop() else {
            return;
        };
        if let Some(outer) = self.open_links.last_mut() {
            outer.text.push_str(&link.text);
        } else if !link.is_link && !address.is_empty() && link.text != address {
            // Such as a file of the project. The terminal cannot show where it leads.
            self.push(&format!(" ({address})"), Style::new(), range);
        }
    }

    /// Adds text, and turns addresses in it into links.
    fn text(&mut self, text: &str, range: Range<usize>) {
        let source = self.source;
        if text != &source[range.clone()] {
            // An entity such as `&amp;` can be a part of an address.
            if range.start >= self.address_end {
                self.push(text, Style::new(), range);
            }
            return;
        }
        let mut start = range.start.max(self.address_end.min(range.end));
        while self.open_links.is_empty() {
            let next = self.addresses.partition_point(|a| a.start < start);
            let next = self.addresses.get(next).cloned();
            let Some(address) = next.filter(|address| address.start < range.end) else {
                break;
            };
            let before = start..address.start;
            self.push(&source[before.clone()], Style::new(), before);
            let text = &source[address.clone()];
            let style = self.link(text).unwrap_or_default();
            self.push(text, style, address.clone());
            // The parser can take a part of it for Markdown, and tells about that later.
            self.address_end = address.end;
            start = address.end.min(range.end);
        }
        self.push(&source[start..range.end], Style::new(), start..range.end);
    }

    /// Adds a part of the source as it is.
    fn raw(&mut self, range: Range<usize>) {
        let mut start = range.start;
        for (index, line) in self.source[range].split('\n').enumerate() {
            if index > 0 {
                self.flush();
            }
            if !line.trim().is_empty() {
                self.text(line, start..start + line.len());
            }
            start += line.len() + 1;
        }
    }

    /// Adds text to the current line. All text goes through here or is code.
    fn push(&mut self, text: &str, style: Style, range: Range<usize>) {
        let text = text.replace(is_unsafe, "");
        if text.is_empty() {
            return;
        }
        if self.current.is_empty() && self.table.is_none() {
            self.reach(range.start);
            self.current_line = self.line_at(range.start);
            if self.containers.is_empty() {
                let line = self.source[..range.start]
                    .rfind('\n')
                    .map_or(0, |at| at + 1);
                let line = &self.source[line..range.start];
                let spaces = line.len() - line.trim_start_matches(' ').len();
                if spaces > 0 {
                    self.current.push(" ".repeat(spaces).into());
                }
            }
        }
        self.position = self.position.max(range.end);
        if let Some(link) = self.open_links.last_mut() {
            link.text.push_str(&text);
        }
        let base = self
            .styles
            .iter()
            .fold(Style::new(), |all, s| all.patch(*s));
        self.current.push(Span::styled(text, base.patch(style)));
    }

    /// Ends the current line.
    fn flush(&mut self) {
        if !self.current.is_empty() && self.table.is_none() {
            let current = std::mem::take(&mut self.current);
            let lines = layout::wrap(&current, self.room()).into_iter();
            self.add(lines.map(|line| (self.current_line, line)).collect());
        }
    }

    /// Adds what comes before a place in the source and is not in any event: definitions of links
    /// and empty lines.
    fn reach(&mut self, offset: usize) {
        self.add_definitions(offset);
        let between = self.source.get(self.position..offset).unwrap_or_default();
        let breaks = between.matches('\n').count();
        if !self.lines.is_empty() {
            let first = self.line_at(self.position) + 1;
            let empty = (first..).take(breaks.saturating_sub(1));
            self.add(empty.map(|line| (line, Vec::new())).collect());
        }
        self.position = self.position.max(offset);
    }

    fn add_definitions(&mut self, before: usize) {
        while let Some(definition) = self.definitions.pop_if(|next| next.start < before) {
            self.raw(definition);
            self.flush();
        }
    }

    /// A block ends here.
    fn finish(&mut self, range: Range<usize>) {
        let length = self.source[range.clone()].trim_end().len();
        self.position = self.position.max(range.start + length);
    }

    /// The number of the line with this place in the source.
    fn line_at(&self, offset: usize) -> usize {
        self.breaks.partition_point(|end| *end < offset)
    }

    /// Adds finished lines with their origins, and with what the containers put before them.
    fn add(&mut self, lines: Vec<(usize, Spans)>) {
        let hidden = self.hidden_containers();
        let mut goes_on = false;
        for (origin, line) in lines {
            // Below a line that was broken, and before code, the space is not a part of the text.
            let is_text = !goes_on && !line.first().is_some_and(is_decoration);
            goes_on = line.iter().any(is_line_break);
            let last = self.origins.last().copied().unwrap_or(0);
            self.origins.push(origin.max(last));
            let mut spans = Vec::new();
            for (index, container) in self.containers.iter_mut().enumerate() {
                let start = match container {
                    Container::Quote => decoration(QUOTE.fg(theme::SECONDARY)),
                    Container::Item { marker, width } => match marker.take() {
                        Some(marker) => marker.fg(theme::SECONDARY),
                        None if is_text => " ".repeat(*width).into(),
                        None => decoration(" ".repeat(*width)),
                    },
                };
                if index >= hidden {
                    spans.push(start);
                }
            }
            spans.extend(line);
            self.lines.push(spans.into());
        }
    }

    /// How many of the outer containers are not shown, so that at least half of the width is left
    /// for the text.
    fn hidden_containers(&self) -> usize {
        let mut used = 0;
        let shown = self.containers.iter().rev().take_while(|container| {
            used += container.width();
            used <= self.width / 2
        });
        self.containers.len() - shown.count()
    }

    /// The columns that the containers leave.
    fn room(&self) -> usize {
        let shown = self.containers[self.hidden_containers()..].iter();
        let used: usize = shown.map(Container::width).sum();
        self.width - used
    }
}

impl Container {
    fn width(&self) -> usize {
        match self {
            Self::Quote => QUOTE.chars().count(),
            Self::Item { width, .. } => *width,
        }
    }
}

#[cfg(test)]
mod tests;
