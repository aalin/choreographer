//! Turns Markdown into a small tree, which the page draws. Nothing in it is HTML: what looks like
//! HTML in the source is text.

use crate::messages::{Block, Inline, ListItem};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use std::collections::VecDeque;
use std::ops::Range;

/// What is nested deeper loses its form, but not its text. Nobody writes this on purpose, and the
/// page draws the tree with recursion.
const MAX_DEPTH: usize = 20;

/// Line breaks in the source stay, as `\n` in the texts. The options are those of the TUI.
pub fn parse(source: &str) -> Vec<Block> {
    let source = source.replace("\r\n", "\n").replace('\t', "    ");
    let source = source.replace(is_unsafe, "");
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let parser = Parser::new_ext(&source, options);
    let definitions = parser.reference_definitions().iter();
    let mut definitions: Vec<_> = definitions.map(|(_, found)| found.span.clone()).collect();
    definitions.sort_by_key(|span| span.start);
    let mut reader = Reader {
        source: &source,
        definitions: definitions.into(),
        open: vec![Open::default()],
        skipped: 0,
    };
    for (event, range) in parser.into_offset_iter() {
        reader.handle(event, &range);
    }
    reader.add_definitions(source.len());
    reader.open.remove(0).into_blocks()
}

/// A text that is not in Markdown.
pub fn plain(text: String) -> Vec<Block> {
    let content = vec![Inline::Text { text }];
    vec![Block::Paragraph { content }]
}

/// Control characters, and those that change the direction of the text around them.
pub fn is_unsafe(character: char) -> bool {
    character != '\n' && character.is_control()
        || matches!(character, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Only these become links, so none can run a script or open another program.
fn is_web_address(address: &str) -> bool {
    let address = address.to_ascii_lowercase();
    address.starts_with("http://") || address.starts_with("https://")
}

/// Something whose end was not reached yet, with what is in it so far. The first one is the whole
/// text.
#[derive(Default)]
struct Open {
    blocks: Vec<Block>,
    inlines: Vec<Inline>,
    items: Vec<ListItem>,
    /// The number of the next item of a list, or of this item.
    number: Option<u64>,
    cells: Vec<Vec<Inline>>,
    rows: Vec<Vec<Vec<Inline>>>,
    /// Where a link leads.
    address: Option<String>,
}

impl Open {
    fn text(&mut self, text: &str) {
        match self.inlines.last_mut() {
            _ if text.is_empty() => {}
            Some(Inline::Text { text: last }) => last.push_str(text),
            _ => self.inlines.push(Inline::Text { text: text.into() }),
        }
    }

    /// The items of a short list have text without a paragraph.
    fn end_paragraph(&mut self) {
        let mut content = std::mem::take(&mut self.inlines);
        if let Some(Inline::Text { text }) = content.last_mut() {
            text.truncate(text.trim_end().len());
        }
        content.retain(|one| !matches!(one, Inline::Text { text } if text.is_empty()));
        if !content.is_empty() {
            self.blocks.push(Block::Paragraph { content });
        }
    }

    fn into_blocks(mut self) -> Vec<Block> {
        self.end_paragraph();
        self.blocks
    }
}

struct Reader<'a> {
    source: &'a str,
    /// Definitions of links that were not reached yet. The parser leaves them out, but no text may
    /// disappear: `[Fast]: yes` is one.
    definitions: VecDeque<Range<usize>>,
    open: Vec<Open>,
    /// How many of the open parts are nested too deep.
    skipped: usize,
}

impl Reader<'_> {
    fn top(&mut self) -> &mut Open {
        self.open.last_mut().expect("the whole text stays open")
    }

    fn handle(&mut self, event: Event<'_>, range: &Range<usize>) {
        match event {
            Event::Start(tag) => self.start(&tag, range),
            Event::End(tag) => self.end(tag, range),
            Event::Code(text) => {
                let text = text.into_string();
                self.top().inlines.push(Inline::Code { text });
            }
            Event::SoftBreak | Event::HardBreak => self.top().text("\n"),
            Event::Rule => {
                self.add_definitions(range.start);
                self.add_block(Block::Rule {});
            }
            Event::TaskListMarker(is_done) => {
                self.top().text(if is_done { "[x] " } else { "[ ] " });
            }
            // Mathematics and footnotes are not enabled.
            Event::Text(text)
            | Event::Html(text)
            | Event::InlineHtml(text)
            | Event::InlineMath(text)
            | Event::DisplayMath(text)
            | Event::FootnoteReference(text) => self.top().text(&text),
        }
    }

    fn start(&mut self, tag: &Tag<'_>, range: &Range<usize>) {
        self.add_definitions(range.start);
        let is_nested = matches!(
            tag,
            Tag::BlockQuote(_)
                | Tag::List(_)
                | Tag::Emphasis
                | Tag::Strong
                | Tag::Strikethrough
                | Tag::Link { .. }
                | Tag::Image { .. }
        );
        if self.skipped > 0 || is_nested && self.open.len() > MAX_DEPTH {
            self.skipped += 1;
            return;
        }
        let mut open = Open::default();
        match tag {
            Tag::List(first) => open.number = *first,
            Tag::Item => {
                // Numbers that were left out were probably left out on purpose.
                let text = self.source[range.clone()].trim_start();
                let digits = text.find(|c: char| !c.is_ascii_digit()).unwrap_or(0);
                let written = text[..digits].parse().unwrap_or(0);
                if let Some(next) = &mut self.top().number {
                    let number = written.max(*next);
                    *next = number + 1;
                    open.number = Some(number);
                }
            }
            Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. } => {
                open.address = Some(dest_url.to_string());
            }
            _ => {}
        }
        self.open.push(open);
    }

    fn end(&mut self, tag: TagEnd, range: &Range<usize>) {
        if self.skipped > 0 {
            self.skipped -= 1;
            if matches!(tag, TagEnd::Paragraph | TagEnd::Item | TagEnd::CodeBlock) {
                self.top().text("\n");
            }
            return;
        }
        let Some(mut done) = self.open.pop() else {
            return;
        };
        match tag {
            TagEnd::Heading(level) => {
                let level = level as u8;
                let content = done.inlines;
                self.add_block(Block::Heading { level, content });
            }
            TagEnd::BlockQuote(_) => {
                let blocks = done.into_blocks();
                self.add_block(Block::Quote { blocks });
            }
            TagEnd::CodeBlock => {
                let texts = done.inlines.into_iter().map(|one| match one {
                    Inline::Text { text } => text,
                    _ => String::new(),
                });
                let text: String = texts.collect();
                let text = text.strip_suffix('\n').unwrap_or(&text).into();
                self.add_block(Block::Code { text });
            }
            TagEnd::List(_) => self.add_block(Block::List { items: done.items }),
            TagEnd::Item => {
                let number = done.number;
                let blocks = done.into_blocks();
                self.top().items.push(ListItem { number, blocks });
            }
            TagEnd::Table => {
                let mut rows = done.rows.into_iter();
                let head = rows.next().unwrap_or_default();
                let rows = rows.collect();
                self.add_block(Block::Table { head, rows });
            }
            TagEnd::TableHead | TagEnd::TableRow => self.top().rows.push(done.cells),
            TagEnd::TableCell => self.top().cells.push(done.inlines),
            TagEnd::Emphasis => self.add(Inline::Emphasis {
                content: done.inlines,
            }),
            TagEnd::Strong => self.add(Inline::Strong {
                content: done.inlines,
            }),
            TagEnd::Strikethrough if self.source[range.clone()].starts_with("~~") => {
                self.add(Inline::Strikethrough {
                    content: done.inlines,
                });
            }
            // Mostly it is something like `HEAD~1..HEAD~2`.
            TagEnd::Strikethrough => {
                self.top().text("~");
                self.add_all(done.inlines);
                self.top().text("~");
            }
            TagEnd::Link | TagEnd::Image => self.end_link(done),
            // A paragraph, or HTML.
            _ => {
                done.end_paragraph();
                let top = self.top();
                top.end_paragraph();
                top.blocks.append(&mut done.blocks);
            }
        }
    }

    fn end_link(&mut self, mut done: Open) {
        let address = done.address.take().unwrap_or_default();
        let is_empty = done.inlines.is_empty();
        if is_empty {
            done.text(&address);
        }
        let content = done.inlines;
        // An image can be a link, too.
        let is_inside = self.open.iter().any(|open| open.address.is_some());
        if is_web_address(&address) && !is_inside {
            return self.add(Inline::Link { address, content });
        }
        // Such as a file of the project.
        let is_said =
            is_empty || matches!(&content[..], [Inline::Text { text }] if *text == address);
        self.add_all(content);
        if !is_said && !address.is_empty() {
            self.top().text(&format!(" ({address})"));
        }
    }

    fn add(&mut self, inline: Inline) {
        self.top().inlines.push(inline);
    }

    /// Adds the content of something that has no form of its own.
    fn add_all(&mut self, inlines: Vec<Inline>) {
        for inline in inlines {
            match inline {
                Inline::Text { text } => self.top().text(&text),
                other => self.add(other),
            }
        }
    }

    fn add_block(&mut self, block: Block) {
        let top = self.top();
        top.end_paragraph();
        top.blocks.push(block);
    }

    /// Adds the definitions before this place, unless it is inside of something else.
    fn add_definitions(&mut self, end: usize) {
        while self.open.len() == 1
            && let Some(span) = self.definitions.pop_front_if(|span| span.start < end)
        {
            let source = self.source;
            self.top().text(source[span].trim_end());
            self.top().end_paragraph();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn parsed(source: &str) -> Value {
        serde_json::to_value(parse(source)).unwrap()
    }

    fn paragraph(content: Value) -> Value {
        json!([{ "type": "paragraph", "content": content }])
    }

    #[test]
    fn html_stays_text_and_only_web_addresses_become_links() {
        let html = "<img src=x onerror=alert(1)>\n<b>a</b>";
        let text = json!([{ "type": "text", "text": html }]);
        assert_eq!(parsed(html), paragraph(text));

        let source = "[a](javascript:alert(1)) <b>c</b> [d](https://e.example)";
        let expected = json!([
            { "type": "text", "text": "a (javascript:alert(1)) <b>c</b> " },
            {
                "type": "link", "address": "https://e.example",
                "content": [{ "type": "text", "text": "d" }],
            },
        ]);
        assert_eq!(parsed(source), paragraph(expected));
        for source in [
            "[a](JavaScript:b)",
            "<javascript:a>",
            "![a](data:b)",
            "[a](//b)",
        ] {
            assert!(!parsed(source).to_string().contains("link"), "{source}");
        }
    }

    #[test]
    fn blocks_keep_their_form_and_no_text_disappears() {
        let source = "One\ntwo\n\n2. a\n\n   ```rust\n   fn b() {}\n   ```\n5. c\n\n[Fast]: yes\n\n\
                      | d |\n|---|\n| e |";
        let text = |text: &str| json!([{ "type": "text", "text": text }]);
        let line = |line: &str| json!({ "type": "paragraph", "content": text(line) });
        let expected = json!([
            line("One\ntwo"),
            { "type": "list", "items": [
                { "number": 2, "blocks": [line("a"), { "type": "code", "text": "fn b() {}" }] },
                { "number": 5, "blocks": [line("c")] },
            ] },
            line("[Fast]: yes"),
            { "type": "table", "head": [text("d")], "rows": [[text("e")]] },
        ]);
        assert_eq!(parsed(source), expected);

        let deep = format!("{}deep", "> ".repeat(5_000));
        let deep = parsed(&deep).to_string();
        assert!(deep.contains("deep") && deep.matches("quote").count() <= MAX_DEPTH);
    }
}
