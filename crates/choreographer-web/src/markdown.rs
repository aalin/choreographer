//! Turns Markdown into a small tree, which the page draws. Nothing in it is HTML: what looks like
//! HTML in the source is text.

use crate::images::decode_name;
use crate::messages::{Block, Inline, ListItem};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;

/// What is nested deeper loses its form, but not its text. Nobody writes this on purpose, and the
/// page draws the tree with recursion.
const MAX_DEPTH: usize = 20;

/// Line breaks in the source stay, as `\n` in the texts. The options are those of the TUI.
pub fn parse(source: &str) -> Vec<Block> {
    read(source, None)
}

/// The content of a file. Its links can lead to other files and to its headings, and its images are
/// those of the repository. Nothing from the internet becomes an image. A line break is only a space
/// there, because many files have short lines.
pub fn parse_file(source: &str, path: &str, files: &HashSet<String>) -> Vec<Block> {
    let headings = HashMap::new();
    let file = InFile {
        path,
        files,
        headings,
    };
    read(source, Some(file))
}

fn read(source: &str, file: Option<InFile<'_>>) -> Vec<Block> {
    let source = source.replace("\r\n", "\n").replace('\t', "    ");
    let source = source.replace(is_unsafe, "");
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let parser = Parser::new_ext(&source, options);
    let definitions = parser.reference_definitions().iter();
    let mut definitions: Vec<_> = definitions.map(|(_, found)| found.span.clone()).collect();
    if file.is_some() {
        // The source shows them.
        definitions.clear();
    }
    let file = file.map(|file| InFile {
        headings: headings(Parser::new_ext(&source, options)),
        ..file
    });
    definitions.sort_by_key(|span| span.start);
    let mut reader = Reader {
        source: &source,
        definitions: definitions.into(),
        open: vec![Open::default()],
        skipped: 0,
        file,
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
    file: Option<InFile<'a>>,
}

/// Where a text is from.
struct InFile<'a> {
    path: &'a str,
    /// The paths of all files.
    files: &'a HashSet<String>,
    /// Their IDs, by where they begin.
    headings: HashMap<usize, String>,
}

impl InFile<'_> {
    /// The path of the file that this address leads to, and the heading that it names.
    fn find<'b>(&self, address: &'b str) -> Option<(String, Option<&'b str>)> {
        let (path, heading) = match address.split_once('#') {
            Some((path, heading)) => (path, Some(heading)),
            None => (address, None),
        };
        let path = match path {
            "" => self.path.to_owned(),
            _ => resolve(self.path, path)?,
        };
        self.files.contains(&path).then_some((path, heading))
    }

    /// The link to a file or a heading with this address.
    fn link(&self, address: &str, content: &[Inline]) -> Option<Inline> {
        let (path, heading) = self.find(address)?;
        let content = content.to_vec();
        let Some(heading) = heading.filter(|_| path == self.path) else {
            return Some(Inline::File { path, content });
        };
        let id = decode_name(heading).to_lowercase();
        let is_there = self.headings.values().any(|one| *one == id);
        is_there.then_some(Inline::Place { id, content })
    }
}

/// The path that an address in this file means, like on GitHub. One that begins with `/` starts at
/// the root of the repository. Nothing if it leads out of it.
fn resolve(file: &str, address: &str) -> Option<String> {
    if address.starts_with("//") {
        return None;
    }
    let address = decode_name(address.split('?').next()?);
    let mut parts: Vec<_> = match address.starts_with('/') {
        true => Vec::new(),
        false => file.split('/').collect(),
    };
    // The name of the file itself.
    parts.pop();
    for part in address.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// The IDs of all headings by where they begin. They are those of GitHub, because the links were
/// written for it.
fn headings(parser: Parser<'_>) -> HashMap<usize, String> {
    let mut found = HashMap::new();
    let mut counts = HashMap::<String, usize>::new();
    let mut open: Option<(usize, String)> = None;
    for (event, range) in parser.into_offset_iter() {
        match event {
            Event::Start(Tag::Heading { .. }) => open = Some((range.start, String::new())),
            Event::Text(text) | Event::Code(text) => {
                if let Some((_, heading)) = &mut open {
                    heading.push_str(&text);
                }
            }
            Event::End(TagEnd::Heading(_)) => {
                let Some((start, heading)) = open.take() else {
                    continue;
                };
                let kept = |c: &char| c.is_alphanumeric() || matches!(c, '-' | '_' | ' ');
                let id: String = heading.to_lowercase().chars().filter(kept).collect();
                let id = id.replace(' ', "-");
                let count = counts.entry(id.clone()).or_default();
                let own = match *count {
                    0 => id,
                    count => format!("{id}-{count}"),
                };
                *count += 1;
                found.insert(start, own);
            }
            _ => {}
        }
    }
    found
}

/// The text of these parts without their form.
fn text_of(inlines: &[Inline]) -> String {
    let texts = inlines.iter().map(|inline| match inline {
        Inline::Text { text } | Inline::Code { text } => text.clone(),
        Inline::Picture { name, .. } => name.clone(),
        Inline::Emphasis { content }
        | Inline::Strong { content }
        | Inline::Strikethrough { content }
        | Inline::Link { content, .. }
        | Inline::File { content, .. }
        | Inline::Place { content, .. } => text_of(content),
    });
    texts.collect()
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
            Event::SoftBreak if self.file.is_some() => self.top().text(" "),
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
                let file = self.file.as_ref();
                let id = file.and_then(|file| file.headings.get(&range.start).cloned());
                self.add_block(Block::Heading { level, content, id });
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
            TagEnd::Link => self.end_link(done, false),
            TagEnd::Image => self.end_link(done, true),
            // A paragraph, or HTML.
            _ => {
                done.end_paragraph();
                let top = self.top();
                top.end_paragraph();
                top.blocks.append(&mut done.blocks);
            }
        }
    }

    fn end_link(&mut self, mut done: Open, is_image: bool) {
        let address = done.address.take().unwrap_or_default();
        let is_empty = done.inlines.is_empty();
        if is_empty {
            done.text(&address);
        }
        let content = done.inlines;
        // An image can be a link, too.
        let is_inside = self.open.iter().any(|open| open.address.is_some());
        if let Some(file) = &self.file {
            if is_image && let Some((path, _)) = file.find(&address) {
                let name = text_of(&content);
                return self.add(Inline::Picture { path, name });
            }
            // Such as a badge. Its address would hide what the link is about.
            if is_image && is_inside {
                return self.add_all(content);
            }
            if !is_inside
                && !is_image
                && let Some(link) = file.link(&address, &content)
            {
                return self.add(link);
            }
        }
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
    fn links_in_a_file_lead_only_to_what_is_in_the_repository() {
        let files = ["README.md", "docs/a b.md", "docs/guide.md", "web/logo.svg"];
        let files = files.map(String::from).into();
        let parsed = |source: &str| {
            let blocks = parse_file(source, "docs/guide.md", &files);
            serde_json::to_value(blocks).unwrap()
        };
        let text = |text: &str| json!([{ "type": "text", "text": text }]);
        for (address, path) in [
            ("../README.md", "README.md"),
            ("a%20b.md#part", "docs/a b.md"),
            ("./x/../guide.md", "docs/guide.md"),
            ("/web/logo.svg?raw=true", "web/logo.svg"),
        ] {
            let file = json!([{ "type": "file", "path": path, "content": text("a") }]);
            assert_eq!(parsed(&format!("[a]({address})")), paragraph(file));
        }
        for address in [
            "../../README.md",
            "%2e%2e/../README.md",
            "../../docs/guide.md",
            "missing.md",
            "//README.md",
            "#missing",
            "javascript:a",
        ] {
            let plain = paragraph(text(&format!("a ({address})")));
            assert_eq!(parsed(&format!("[a]({address})")), plain);
        }

        let found = parsed("# A `b`, c\n\n# A b c\n\n[d](#a-b-c-1)\n[e](guide.md#a-b-c)");
        assert_eq!([&found[0]["id"], &found[1]["id"]], ["a-b-c", "a-b-c-1"]);
        let place =
            |id: &str, name: &str| json!({ "type": "place", "id": id, "content": text(name) });
        let places = json!([place("a-b-c-1", "d"), text(" ")[0], place("a-b-c", "e")]);
        assert_eq!(found[2]["content"], places);
    }

    #[test]
    fn only_images_of_the_repository_are_shown() {
        let files = ["web/logo.svg".into()].into();
        let parsed = |source: &str| {
            let blocks = parse_file(source, "README.md", &files);
            serde_json::to_value(blocks).unwrap()
        };
        let logo = json!({ "type": "picture", "path": "web/logo.svg", "name": "Logo" });
        assert_eq!(parsed("![Logo](web/logo.svg)"), paragraph(json!([logo])));
        for source in [
            "![Logo](https://a.example/web/logo.svg)",
            "![Logo](//a.example/web/logo.svg)",
            "![Logo](../web/logo.svg)",
            "[![Logo](https://a.example/b.svg)](https://a.example)",
        ] {
            let shown = parsed(source).to_string();
            assert!(!shown.contains("picture"), "{shown}");
            assert!(shown.contains("Logo"), "{shown}");
        }
        let linked = parsed("[![Logo](web/logo.svg)](https://a.example)");
        assert_eq!(linked[0]["content"][0]["content"], json!([logo]));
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
