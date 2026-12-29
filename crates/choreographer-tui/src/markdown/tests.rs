use super::*;
use ratatui::style::Modifier;

fn lines(source: &str, width: usize) -> Vec<String> {
    let lines = Markdown::default().format(source, width);
    lines.iter().map(ToString::to_string).collect()
}

/// All parts with a style of their own, as `text`, color and modifiers.
fn styled(source: &str) -> Vec<(String, Option<theme::Color>, Modifier)> {
    let lines = Markdown::default().format(source, 80);
    let spans = lines.iter().flat_map(|line| line.spans.iter());
    // What marks a line for copying changes nothing on the screen.
    let spans = spans.filter(|span| {
        let style = span.style;
        style.fg.is_some() || !style.add_modifier.is_empty()
    });
    let parts = spans.map(|span| {
        let style = span.style;
        (span.content.to_string(), style.fg, style.add_modifier)
    });
    parts.collect()
}

/// The text of every link with its address. Parts of the same link are joined with a slash.
fn links(source: &str, width: usize) -> Vec<(String, String)> {
    let markdown = Markdown::default();
    let lines = markdown.format(source, width);
    let mut found: Vec<(u32, String, String)> = Vec::new();
    for span in lines.iter().flat_map(|line| line.spans.iter()) {
        let Some(mark) = span.style.underline_color else {
            continue;
        };
        // The others are buttons.
        let Some((number, address)) = markdown.links().find(mark) else {
            assert!(markdown.links().code(mark).is_some());
            continue;
        };
        assert!(span.style.add_modifier.contains(Modifier::UNDERLINED));
        match found.iter_mut().find(|link| link.0 == number) {
            Some(link) => link.1 = format!("{}/{}", link.1, span.content),
            None => found.push((number, span.content.to_string(), address.as_str().into())),
        }
    }
    let found = found.into_iter();
    found.map(|(_, text, address)| (text, address)).collect()
}

fn pair(text: &str, address: &str) -> (String, String) {
    (text.into(), address.into())
}

#[test]
fn plain_text_looks_as_it_was_written() {
    let long = "A longer line, which does not fit into the width of a narrow pane, with a \
                verylongwordthatdoesnotfitintoanylinewhateverhappensandhastobebroken at its end.";
    let text = format!(
        "First line.\nSecond  line,   with spaces.\n\n\nAfter two empty lines: 日本語 🎉.\n  \
         indented\n    more, 2 * 3 * 4, a_b_c, HEAD~1..HEAD~2, <T>, C:\\dir, [1], a | b, ~5\n\n\
         #5 is 100% done; -1 & x &c.\n{long}\n\n  At the start"
    );
    for width in [20, 40, 80, 200] {
        let before = crate::view::tests::wrapped(&text, width);
        let before: Vec<_> = before.iter().map(|line| line.trim_end()).collect();
        assert_eq!(lines(&text, width), before);
    }
    assert_eq!(styled(&text), []);
    assert_eq!(lines("", 40), [""; 0]);
}

#[test]
fn inline_formatting_becomes_styles() {
    let (bold, italic) = (Modifier::BOLD, Modifier::ITALIC);
    let code = Some(theme::CODE);
    let part = |text: &str, color, modifier| (text.to_owned(), color, modifier);
    assert_eq!(
        styled("a **b** *c* ***d*** ~~e~~ `f  g` **`h`**"),
        [
            part("b", None, bold),
            part("c", None, italic),
            part("d", None, bold | italic),
            part("e", None, Modifier::CROSSED_OUT),
            part("f  g", code, Modifier::empty()),
            part("h", code, bold),
        ]
    );
    assert_eq!(
        styled("# One\n### Three *x*"),
        [
            part("One", Some(theme::HEADING), bold),
            part("Three ", None, bold),
            part("x", None, bold | italic),
        ]
    );
    assert_eq!(
        lines("# One\ntext\n\n## Two **b**\n\ntext", 40),
        ["One", "text", "", "Two b", "", "text"]
    );
    assert_eq!(lines("~a~ and `b", 40), ["~a~ and `b"]);
}

#[test]
fn lists_are_indented() {
    let source = "Steps:\n- one two three four\n  - nested item that wraps\n    1) deep\n- last\n\n\
                  3. three\n4. four\n10. ten\n    more\n\n   After a gap\n\nEnd";
    assert_eq!(
        lines(source, 16),
        [
            "Steps:",
            "\u{2022} one two three",
            "  four",
            "  \u{2022} nested item",
            "    that wraps",
            "    1) deep",
            "\u{2022} last",
            "",
            "3. three",
            "4. four",
            "10. ten",
            "    more",
            "",
            "   After a gap",
            "",
            "End",
        ]
    );
    assert_eq!(lines("1. a\n1. b\n1. c", 20), ["1. a", "2. b", "3. c"]);
    assert_eq!(
        lines("- [ ] open\n- [x] done and long\n-\n- a", 12),
        [
            "[ ] open",
            "[x] done and",
            "    long",
            "\u{2022} ",
            "\u{2022} a"
        ]
    );
    assert_eq!(lines("1. [x] done", 20), ["1. [x] done"]);
}

#[test]
fn quotes_have_a_bar_on_every_line() {
    assert_eq!(
        lines("He said:\n> one two three\n>\n> - four five six\n\nEnd", 12),
        [
            "He said:",
            "\u{2503} one two",
            "\u{2503} three",
            "\u{2503} ",
            "\u{2503} \u{2022} four",
            "\u{2503}   five six",
            "",
            "End"
        ]
    );
    let deep = lines(&format!("{}text of a quote", "> ".repeat(40)), 20);
    assert_eq!(deep.concat().matches("\u{2503}").count(), 10);
    assert!(deep[0].ends_with("text of a"), "{deep:?}");
}

#[test]
fn code_keeps_its_spaces_and_shows_where_it_wraps() {
    let source = "Run:\n```sh\nif a:\n    b  c\n\n0123456789abcdef\n```\nThen `x`";
    assert_eq!(
        lines(source, 12),
        [
            "Run:",
            "\u{2502}  Copy ",
            "\u{2502} if a:",
            "\u{2502}     b  c",
            "\u{2502} ",
            "\u{2502} 0123456789",
            "\u{2502} \u{21b3} abcdef",
            "Then x"
        ]
    );
    // Without an end, and in a list.
    assert_eq!(
        lines("- a\n  ```\n  **b**\n\n  <c>", 20),
        [
            "\u{2022} a",
            "  \u{2502}  Copy ",
            "  \u{2502} **b**",
            "  \u{2502} ",
            "  \u{2502} <c>"
        ]
    );
    assert_eq!(lines("a\n```", 20), ["a", "\u{2502} "]);
    assert_eq!(links("```\nhttps://a.example\n```", 40), []);
}

#[test]
fn wide_characters_do_not_exceed_the_width() {
    assert_eq!(lines("日本語日本語", 5), ["日本", "語日", "本語"]);
    // One symbol of several characters is never split.
    let family = "👩\u{200d}👩\u{200d}👧";
    assert_eq!(
        lines(&family.repeat(3), 4),
        [family.repeat(2), family.into()]
    );
    assert_eq!(
        lines("- 日本 語\n- 🎉🎉🎉", 6),
        ["\u{2022} 日本", "  語", "\u{2022} 🎉🎉", "  🎉"]
    );
    assert_eq!(
        lines("|a|b|\n|-|-:|\n|日本|x|\n|c|🎉🎉|", 20),
        ["a    │    b", "─────┼─────", "日本 │    x", "c    │ 🎉🎉"]
    );
}

#[test]
fn a_table_is_readable_in_a_narrow_pane() {
    let small = "| Name | Count |\n|:-|-:|\n| a | 1 |\n| `bc` | 20 |";
    assert_eq!(
        lines(small, 40),
        [
            "Name │ Count",
            "─────┼──────",
            "a    │     1",
            "bc   │    20"
        ]
    );
    let wraps = "|Option|What it does|\n|-|-|\n|`--locked`|Fails if the file would have to \
                 change|\n|`--lib`|Tests only the library|";
    assert_eq!(
        lines(wraps, 40),
        [
            "Option   │ What it does",
            "─────────┼──────────────────────────────",
            "--locked │ Fails if the file would have",
            "         │ to change",
            "─────────┼──────────────────────────────",
            "--lib    │ Tests only the library",
        ]
    );
    let columns = "|File|Function|Reason|Owner|\n|-|-|-|-|\n|src/view/plan.rs|draw_conversation|\
                   It has to draw the lines|planner|\n|b||c|d|";
    assert_eq!(
        lines(columns, 40),
        [
            "File: src/view/plan.rs",
            "Function: draw_conversation",
            "Reason: It has to draw the lines",
            "Owner: planner",
            &"\u{2500}".repeat(40),
            "File: b",
            "Reason: c",
            "Owner: d",
        ]
    );
    assert_eq!(lines("|a|b|\n|-|-|", 3), ["a", "b"]);
}

#[test]
fn rules_and_html_are_shown() {
    assert_eq!(lines("a\n\n---\nb", 5), ["a", "", "─────", "b"]);
    assert_eq!(
        lines("<details>\n  <b>x</b>\n</details>\n\na <br> &amp; &lt;", 40),
        ["<details>", "  <b>x</b>", "</details>", "", "a <br> & <"]
    );
}

#[test]
fn links_know_where_they_lead() {
    let a = "https://a.example";
    assert_eq!(links("[one](https://a.example) x", 40), [pair("one", a)]);
    assert_eq!(links("<https://a.example>", 40), [pair(a, a)]);
    assert_eq!(
        links("[a *b* `c`](https://a.example)", 40),
        [pair("a /b/ /c", a)]
    );
    assert_eq!(links("[](https://a.example)", 40), [pair(a, a)]);
    assert_eq!(links("![logo](https://a.example)", 40), [pair("logo", a)]);
    assert_eq!(
        links("[![x](https://b.example)](https://a.example)", 40),
        [pair("x", a)]
    );
    assert_eq!(
        links("<a@b.example>", 40),
        [pair("a@b.example", "mailto:a@b.example")]
    );
    assert_eq!(links("`https://a.example`", 40), [pair(a, a)]);
    let table = "|a|\n|-|\n|[one](https://a.example)|";
    assert_eq!(links(table, 40), [pair("one", a)]);
    // A definition is visible, because the parser would drop unused ones.
    let source = "See [one].\n\n[one]: https://a.example\n[two]: https://b.example";
    assert_eq!(
        lines(source, 40),
        [
            "See one.",
            "",
            "[one]: https://a.example",
            "[two]: https://b.example"
        ]
    );
    assert_eq!(links(source, 40).len(), 3);
}

#[test]
fn addresses_in_the_text_are_links() {
    for address in [
        "https://a.example/__init__.py",
        "https://a.example/a_b_c?d=*e*&f=~g~h",
        "http://localhost:3000/x(y)",
        "mailto:a@b.example",
    ] {
        let source = format!("See **{address}**, and ({address}).");
        assert_eq!(
            links(&source, 80),
            [pair(address, address), pair(address, address)]
        );
        assert_eq!(
            lines(&source, 200),
            [format!("See {address}, and ({address}).")]
        );
    }
}

#[test]
fn a_link_on_several_lines_is_one_link() {
    let address = "https://a.example/long/path";
    let parts = pair("https://a./example/lo/ng/path", address);
    assert_eq!(links(address, 10), [parts]);
    assert_eq!(
        links("- see [some more words](https://a.example)", 12),
        [pair("some/more words", "https://a.example")]
    );
    let two = "[a](https://a.example) [a](https://a.example)";
    assert_eq!(links(two, 40).len(), 2);
}

#[test]
fn forbidden_addresses_are_only_text() {
    assert_eq!(links("[x](javascript:alert(1)) [y](file:///etc)", 80), []);
    assert_eq!(
        lines("[x](javascript:alert(1)) and [the view](src/view.rs)", 80),
        ["x (javascript:alert(1)) and the view (src/view.rs)"]
    );
    assert_eq!(lines("<ftp://a.example>", 80), ["ftp://a.example"]);
}

#[test]
fn nothing_can_send_commands_to_the_terminal() {
    let hostile = "a\x1b]8;;https://evil.example\x07b\x1b[2J \u{9b}31m \u{202e}c\r\n\
                   &#27;]0;title&#7; &#x9b;1m [d\x1b[1m](https://a.example/&#27;]8;;&#7;\x1b\\x) \
                   `\x1b[1m` <b\x1b[1m>\n```\x1b\n\x1b[1m\u{85}\n```\n|\x1b|&#27;|\n|-|-|\n\
                   |[&#27;x](http://b.example/&#27;)|\x07|\n\n[r]: https://c.example/\x1b";
    let markdown = Markdown::default();
    for width in [1, 10, 80] {
        for line in markdown.format(hostile, width).iter() {
            for span in &line.spans {
                assert!(!span.content.contains(is_unsafe), "{span:?}");
            }
        }
    }
    let links = links(hostile, 200);
    assert!(links.len() >= 3, "{links:?}");
    for (_, address) in links {
        assert!(
            address.bytes().all(|byte| byte.is_ascii_graphic()),
            "{address}"
        );
    }
}

#[test]
fn any_text_can_be_formatted() {
    let parts = [
        "```",
        "`",
        "\n",
        "\n\n",
        "- ",
        "  ",
        "    ",
        "> ",
        "1. ",
        "|",
        "|-|-|\n",
        "**",
        "_",
        "~",
        "~~",
        "[",
        "](",
        ")",
        "https://a.example",
        "<",
        ">",
        "日本",
        "🎉",
        "word ",
        "&amp;",
        "\\",
        "# ",
        "---",
        "[a]: b\n",
        "![",
        "\t",
        "\u{301}",
        "<b>",
        "<!--",
        "[x] ",
        "=",
        ":",
    ];
    // Numbers that look random, but are always the same.
    let mut state = 7_u64;
    let mut random = move |limit: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (state >> 33) as usize % limit
    };
    for _ in 0..1000 {
        let count = random(25);
        let text: String = (0..count).map(|_| parts[random(parts.len())]).collect();
        for width in [0, 1, 2, 7, 40] {
            for line in lines(&text, width) {
                // A number, a bar, an arrow and a wide character need nine.
                let limit = width.max(9);
                assert!(
                    Line::raw(&line).width() <= limit,
                    "{text:?} at {width}: {line:?}"
                );
            }
        }
    }
}

#[test]
fn every_line_knows_where_it_comes_from() {
    let source = "# One\n\n\ntwo words\n- a\n  - b\n\n```rust\nx\n\ny\n```\n|N|M|\n|-|-|\n|1|2|\n|3|4|\n\n\
                  [r]: https://a.example\n    code\n\n---\nend";
    let origins = |width| Markdown::default().format_with_origins(source, width);
    let (lines, found) = origins(80);
    let shown: Vec<_> = lines.iter().map(ToString::to_string).collect();
    let shown = shown
        .iter()
        .map(|line| line.trim_matches([' ', '\u{2502}']).to_owned());
    let shown: Vec<_> = shown.zip(found.iter().copied()).collect();
    let source: Vec<_> = source.lines().collect();
    let has_text = |line: &&(String, usize)| line.0 != "Copy";
    for (line, origin) in shown.iter().filter(has_text) {
        let word = line.split(' ').next_back().unwrap_or_default();
        let is_rule = line.contains('\u{2500}');
        assert!(is_rule || source[*origin].contains(word), "{shown:?}");
        assert_eq!(line.is_empty(), source[*origin].is_empty(), "{shown:?}");
    }
    // A narrow pane shows the same lines of the source.
    let mut narrow = origins(6).1.to_vec();
    narrow.dedup();
    assert_eq!(narrow, visible_lines(&source.join("\n")));
    // Not the fences and the line below the names.
    let hidden = (0..source.len()).filter(|line| !narrow.contains(line));
    assert_eq!(hidden.collect::<Vec<_>>(), [7, 11, 13]);
}

#[test]
fn a_text_is_formatted_once_and_forgotten_when_it_is_not_drawn() {
    let markdown = Markdown::default();
    let format = || markdown.format("[a](https://a.example)", 40);
    let first = format();
    let mark = first[0].spans[0].style.underline_color.unwrap();
    for _ in 0..3 {
        markdown.start_frame();
        assert!(Rc::ptr_eq(&first, &format()));
    }
    markdown.start_frame();
    assert!(markdown.links().find(mark).is_some(), "it is on the screen");
    markdown.start_frame();
    assert!(markdown.links().find(mark).is_none());
    assert!(!Rc::ptr_eq(&first, &format()));
}

#[test]
fn code_blocks_use_the_language_of_their_fence() {
    use choreographer_syntax::Kind::{Keyword, Literal};
    let colored = |source: &str| {
        let parts = styled(source).into_iter();
        let parts = parts.filter(|(_, color, _)| {
            ![Some(theme::CODE), Some(theme::TEXT), Some(theme::SECONDARY)].contains(color)
        });
        let parts = parts.map(|(text, color, _)| (text, color.unwrap()));
        parts.collect::<Vec<_>>()
    };
    let expected = [
        ("let".to_owned(), theme::syntax(Keyword)),
        ("12".to_owned(), theme::syntax(Literal)),
    ];
    for info in ["rust", "rs", "Rust,ignore", "rust title=\"x\"", " rust"] {
        let source = format!("```{info}\nlet größe = 12;\n```");
        assert_eq!(colored(&source), expected, "{info}");
        // The text stays the same.
        assert_eq!(lines(&source, 40), lines("```\nlet größe = 12;\n```", 40));
    }
    for source in [
        "```\nlet a = 12;\n```",
        "```cobol\nlet a = 12;\n```",
        "    let a = 12;",
    ] {
        assert_eq!(colored(source), [], "{source}");
    }
    // A block that was never closed, and one in a list.
    assert_eq!(colored("```rust\nlet größe = 12;"), expected);
    assert_eq!(
        colored("- a\n  ```rust\n  let größe = 12;\n  ```"),
        expected
    );
}

#[test]
fn colored_code_wraps_like_other_code() {
    let code = "\tlet name = \"日本 größe\"; // a longer comment\n\n\tlet b = 1;";
    for width in [3, 9, 16, 40] {
        let [colored, plain] =
            ["rust", ""].map(|info| lines(&format!("```{info}\n{code}\n```"), width));
        assert_eq!(colored, plain);
    }
}

/// What the buttons for code copy.
fn codes(source: &str, width: usize) -> Vec<String> {
    let markdown = Markdown::default();
    let lines = markdown.format(source, width);
    let spans = lines.iter().flat_map(|line| line.spans.iter());
    let marks = spans.filter_map(|span| span.style.underline_color);
    let codes = marks.filter_map(|mark| markdown.links().code(mark));
    codes.map(|code| code.to_string()).collect()
}

#[test]
fn a_button_copies_code_as_it_was_written() {
    let long = "x".repeat(300);
    let code = format!("if a:\n\tb\t c\n\n  日本\t🎉  \n{long}\n    \tend");
    for width in [200, 40, 12, 3] {
        let fenced = format!("Run:\n```sh\n{code}\n```\nand\n\n```\n\n```");
        assert_eq!(codes(&fenced, width), [code.as_str()], "{width}");
        assert_eq!(codes(&fenced.replace('\n', "\r\n"), width), [code.as_str()]);
        // The spaces of the list and the bar of the quote are no part of it.
        for start in ["  ", "> "] {
            let inside = code.replace('\n', &format!("\n{start}"));
            let inside = format!("{start}```\n{start}{inside}\n{start}```");
            let source = inside.replacen("  ", "- ", usize::from(start == "  "));
            assert_eq!(codes(&source, width), [code.as_str()], "{source}");
        }
    }
    assert_eq!(codes("a\n\n    one\n    \ttwo\n\nb", 40), ["one\n\ttwo"]);
    assert_eq!(codes("```\na\x1b[1m\u{202e}b\n```", 40), ["a[1mb"]);
    let last = last_code("```\none\n```\n```\ntwo\n```\n[a](https://a.example)");
    assert_eq!(last.as_deref(), Some("two"));
    assert_eq!(last_code("no `code`"), None);
}
