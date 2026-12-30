use super::*;
use Kind::*;
use std::time::Instant;

type Found = Vec<(std::string::String, Kind)>;

/// The text of each token with its kind.
fn found(lines: &Lines, text: &str) -> Found {
    let lines = lines.iter().zip(text.split('\n'));
    let tokens = lines.flat_map(|(tokens, line)| {
        let tokens = tokens.iter();
        tokens.map(|token| (line[token.range.clone()].to_owned(), token.kind))
    });
    tokens.collect()
}

fn whole(language: Language, text: &str) -> Found {
    found(&highlight(language, text).unwrap(), text)
}

fn part(language: Language, text: &str) -> Found {
    found(&highlight_part(language, text).unwrap(), text)
}

#[test]
fn each_language_has_tokens() {
    type Example = (&'static str, &'static str, &'static [(&'static str, Kind)]);
    let examples: [Example; 13] = [
        (
            "a.rs",
            "// why\nfn load(id: u64) { \"text\"; 12 }",
            &[
                ("// why", Comment),
                ("fn", Keyword),
                ("load", Function),
                ("u64", Type),
                ("\"text\"", String),
                ("12", Literal),
            ],
        ),
        (
            "Cargo.toml",
            "# why\nname = \"shop\"\ncount = 3",
            &[
                ("# why", Comment),
                ("name", Property),
                ("\"shop\"", String),
                ("3", Literal),
            ],
        ),
        (
            "a.json",
            r#"{"name": "shop", "open": true}"#,
            &[
                ("\"name\"", Property),
                ("\"shop\"", String),
                ("true", Literal),
            ],
        ),
        (
            "README.md",
            "# Shop\n\nUse `load`.\n\n```rust\nlet a = 1;\n```",
            &[("Shop", Title), ("load", String), ("let", Keyword)],
        ),
        (
            "a.sh",
            "# why\nif load \"text\"; then exit; fi",
            &[
                ("# why", Comment),
                ("if", Keyword),
                ("load", Function),
                ("\"text\"", String),
            ],
        ),
        (
            "a.rb",
            "# why\ndef load(id)\n  local = 'text'\n  local\nend",
            &[
                ("# why", Comment),
                ("def", Keyword),
                ("load", Function),
                ("'text'", String),
                ("end", Keyword),
            ],
        ),
        (
            "a.js",
            "// why\nconst a = load('text');",
            &[
                ("// why", Comment),
                ("const", Keyword),
                ("load", Function),
                ("'text'", String),
            ],
        ),
        (
            "a.ts",
            "interface Order { id: number }\nconst a = load(1);",
            &[
                ("interface", Keyword),
                ("Order", Type),
                ("number", Type),
                ("load", Function),
                ("1", Literal),
            ],
        ),
        (
            "a.tsx",
            "const a: Order = <Title size={1} />;",
            &[("const", Keyword), ("Order", Type), ("size", Attribute)],
        ),
        (
            "a.py",
            "# why\ndef load(id):\n    return 'text'",
            &[
                ("# why", Comment),
                ("def", Keyword),
                ("load", Function),
                ("'text'", String),
            ],
        ),
        (
            "a.html",
            "<!-- why -->\n<p class=\"big\">Hi</p>\n<script>let a = 1;</script>",
            &[
                ("<!-- why -->", Comment),
                ("p", Tag),
                ("class", Attribute),
                ("let", Keyword),
            ],
        ),
        (
            "a.css",
            "/* why */\np { color: red; width: 3px; }",
            &[("/* why */", Comment), ("p", Tag), ("color", Property)],
        ),
        (
            "a.yml",
            "# why\nname: \"shop\"\nopen: true",
            &[
                ("# why", Comment),
                ("name", Property),
                ("\"shop\"", String),
                ("true", Literal),
            ],
        ),
    ];
    for (file, text, expected) in examples {
        let language = Language::from_file(file, None).unwrap();
        let found = whole(language, text);
        for (text, kind) in expected {
            let token = ((*text).to_owned(), *kind);
            assert!(found.contains(&token), "{token:?} in {file}: {found:?}");
        }
    }
}

#[test]
fn names_of_variables_have_no_kind() {
    let found = whole(Language::Ruby, "local = 1\nputs local");
    assert!(!found.iter().any(|(text, _)| text == "local"), "{found:?}");
}

#[test]
fn a_file_is_recognized_by_its_name_or_its_first_line() {
    let find = Language::from_file;
    assert_eq!(find("src/a.b/main.rs", None), Some(Language::Rust));
    assert_eq!(find("A.YAML", None), Some(Language::Yaml));
    assert_eq!(find("Cargo.lock", None), Some(Language::Toml));
    for (line, language) in [
        ("#!/bin/sh", Some(Language::Bash)),
        ("#! /usr/bin/env -S A=1 bash -e", Some(Language::Bash)),
        ("#!/usr/bin/python3.12", Some(Language::Python)),
        ("#!/usr/bin/env ruby", Some(Language::Ruby)),
        ("#!/usr/bin/perl", None),
        ("#!", None),
        ("#!/usr/bin/env", None),
        ("set -eu", None),
    ] {
        assert_eq!(find("bin/check", Some(line)), language, "{line}");
    }
    // The ending says more than the first line.
    assert_eq!(find("a.txt", Some("#!/bin/sh")), None);
    assert_eq!(find(".gitignore", None), None);
    assert_eq!(find("", None), None);
}

#[test]
fn unknown_names_have_no_language() {
    for name in ["", "text", "cobol", "rust,ignore"] {
        assert_eq!(Language::from_name(name), None, "{name}");
    }
    assert_eq!(Language::from_name("RS"), Some(Language::Rust));
}

#[test]
fn ranges_match_characters_of_several_bytes_and_tabs() {
    let text = "\tlet größe = \"日本 🎉\"; // é\u{301} ü\n\t\tload(größe)";
    let expected = [
        ("let", Keyword),
        ("\"日本 🎉\"", String),
        ("// é\u{301} ü", Comment),
        ("load", Function),
    ];
    let expected = expected.map(|(text, kind)| (text.to_owned(), kind));
    assert_eq!(whole(Language::Rust, text), expected);
}

#[test]
fn a_part_can_start_inside_a_comment() {
    let text = "the old way of doing it.\n */\nfn load() {}";
    let found = part(Language::Rust, text);
    let first = ("the old way of doing it.".to_owned(), Comment);
    assert_eq!(found[0], first);
    assert!(found.contains(&("fn".into(), Keyword)), "{found:?}");
    // A complete text cannot.
    assert_ne!(whole(Language::Rust, text)[0], first);

    // This only looks like the end of one.
    let found = part(Language::Rust, "let a = \"src/*/b\";\nlet c = 1;");
    assert!(found.iter().all(|(_, kind)| *kind != Comment), "{found:?}");
}

#[test]
fn a_part_can_start_inside_a_string() {
    let text = "Returns the order, or None if it is gone.\n    \"\"\"\n    return self.load(id)";
    let found = part(Language::Python, text);
    assert_eq!(found[0].1, String, "{found:?}");
    assert!(found.contains(&("return".into(), Keyword)), "{found:?}");
    // It can also end inside one.
    let text = "def load(self):\n    \"\"\"Returns the order.";
    let found = part(Language::Python, text);
    assert!(found.contains(&("def".into(), Keyword)), "{found:?}");
}

#[test]
fn an_interpolation_is_no_string() {
    let found = whole(Language::Ruby, "\"a #{load(1)} b\"");
    assert!(found.contains(&("\"a ".into(), String)), "{found:?}");
    assert!(found.contains(&("load".into(), Function)), "{found:?}");
}

const ALL: [Language; 13] = [
    Language::Bash,
    Language::Css,
    Language::Html,
    Language::JavaScript,
    Language::Json,
    Language::Markdown,
    Language::Python,
    Language::Ruby,
    Language::Rust,
    Language::Toml,
    Language::TypeScript,
    Language::Tsx,
    Language::Yaml,
];

/// Checks what every client relies on.
fn check(language: Language, text: &str) {
    for lines in [highlight(language, text), highlight_part(language, text)] {
        let Some(lines) = lines else {
            continue;
        };
        let count = text.split('\n').count();
        assert_eq!(lines.len(), count, "{language:?}: {text:?}");
        for (line, tokens) in text.split('\n').zip(&lines) {
            let mut end = 0;
            for token in tokens {
                let range = &token.range;
                assert!(range.start >= end, "{language:?}: {text:?}");
                let is_valid = line.get(range.clone()).is_some_and(|text| !text.is_empty());
                assert!(is_valid, "{language:?}: {text:?}");
                end = range.end;
            }
        }
    }
}

#[test]
fn broken_code_does_no_harm() {
    let deep = |start: &str| start.repeat(3_000);
    let texts = [
        "".to_owned(),
        "\n\n".into(),
        "/* a\n\nb */ `c\n\nd` <!-- e\n\nf -->".into(),
        "\0\u{1b}[31m\u{7f}\r\n\u{202e}".into(),
        "fn ) \" ' ` /* <<A #{ ${ <script> ``` ---\n%w( \"\"\" é🎉\t".into(),
        "🎉é\u{301}".repeat(100),
        deep("("),
        deep("[{"),
        deep("\"#{"),
        deep("$("),
        deep("<a>"),
        deep("> "),
        deep("- a\n"),
        deep("<<A\n"),
        (0..200).map(|i| format!("{}a:\n", " ".repeat(i))).collect(),
    ];
    std::thread::scope(|scope| {
        for language in ALL {
            let texts = &texts;
            scope.spawn(move || texts.iter().for_each(|text| check(language, text)));
        }
    });
}

#[test]
fn long_texts_and_lines_have_no_tokens() {
    let line = "let a = 1;\n";
    let text = line.repeat(MAX_TEXT / line.len());
    assert!(find(Language::Rust, &text, &[], Duration::from_secs(60)).is_some());
    let text = line.repeat(MAX_TEXT / line.len() + 1);
    assert_eq!(highlight(Language::Rust, &text), None);

    let long = "let a = 1; ".repeat(MAX_LINE / 11 + 1);
    let lines = highlight(Language::Rust, &format!("{line}{long}\n{line}")).unwrap();
    let counts: Vec<_> = lines.iter().map(Vec::len).collect();
    assert_eq!(counts, [2, 0, 2, 0]);
}

#[test]
fn it_gives_up_after_some_time() {
    let text = "fn load() {}\n".repeat(5_000);
    let start = Instant::now();
    assert_eq!(
        find(Language::Rust, &text, &[], Duration::from_millis(1)),
        None
    );
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn nobody_waits_for_nonsense() {
    // This needs much longer.
    let text = "}}---\n".repeat(700);
    Language::Tsx.load();
    let start = Instant::now();
    highlight(Language::Tsx, &text);
    assert!(start.elapsed() < MAX_WAIT * 2);
}

/// Without the guard, texts like these can end the program.
#[test]
fn stacks_of_the_grammars_cannot_overflow() {
    let lines = |count: usize, line: &dyn Fn(usize) -> std::string::String| {
        (0..count).map(line).collect::<std::string::String>()
    };
    let yaml = lines(400, &|i| format!("{}a:\n", " ".repeat(i)));
    let yaml_in_one_line = format!("{}a", "- ".repeat(300));
    let python = lines(600, &|i| format!("{}if a:\n", " ".repeat(i)));
    let python = format!("{python}{}x = '''", " ".repeat(600));
    let words: Vec<_> = (0..40).map(|i| format!("<<A{i:0>21}")).collect();
    let ruby = format!("load({})\n", words.join(", "));
    let long_word = format!("load(<<{})\n", "A".repeat(300));
    for (language, text) in [
        (Language::Yaml, yaml),
        (Language::Yaml, yaml_in_one_line),
        (Language::Python, python),
        (Language::Ruby, ruby),
        (Language::Ruby, long_word),
    ] {
        assert_eq!(highlight(language, &text), None, "{language:?}");
        // The guard also works for code inside another language.
        let name = format!("{language:?}").to_lowercase();
        check(Language::Markdown, &format!("```{name}\n{text}\n```\n"));
    }
}

#[test]
fn normal_code_passes_the_guard() {
    let yaml = "- name: a long text with many words, see https://a.example: it goes on\n  \
                on: [push, pull_request]\n  with:\n    - 'a: b'\n"
        .repeat(200);
    assert!(guard::yaml(&yaml));
    let ruby = "a << b\nputs(<<~TEXT, \"#{c}\")\n  text\nTEXT\n".repeat(50);
    assert!(guard::ruby(&ruby));
    let python = "class A:\n    def b(self):\n        return self\n".repeat(200);
    assert!(guard::python(&python));
}

/// Each definition with its detail and its lines.
fn defined(language: Language, text: &str) -> Vec<std::string::String> {
    let definitions = definitions(language, text).unwrap();
    let lines = definitions.into_iter().map(|one| {
        let detail = one
            .detail
            .map_or_else(std::string::String::new, |d| format!(" ({d})"));
        format!("{}{detail} {}-{}", one.name, one.first, one.last)
    });
    lines.collect()
}

#[test]
fn definitions_have_their_surroundings_and_what_is_above() {
    let rust = "use a::b;\n\n/// Doc.\n#[derive(Debug)]\nstruct App<T>(T);\n\nimpl<T> App<T> {\n    \
        const A: u8 = 1;\n    /// Doc.\n    ///\n    fn new() {\n        fn inner() {}\n    }\n}\n\
        impl Drop for App<u8> {\n    fn drop(&mut self) {}\n}\nmod tests {\n    #[test]\n    \
        fn it_works() {}\n}\nlet a = 1; // trailing\nmacro_rules! m { () => {} }";
    let ruby = "module Shop\n  # Doc.\n  class Graph\n    # Doc.\n    def add(a)\n    end\n\n    \
        def self.load; end\n    class << self\n      def make; end\n    end\n  end\nend";
    let python = "class Graph:\n    # Doc.\n    @cached\n    def add(self):\n        \
        def inner():\n            pass\n        return inner\n\ndef free(): pass";
    let script = "/** Doc. */\nexport class Graph {\n  /** Doc. */\n  add(a) {\n    \
        function inner() {}\n  }\n  get size() { return 1 }\n}\n// Doc.\nconst load = () => {\n};\n\
        const api = {\n  save() {},\n};";
    let typed = "export interface Shape { area(): number }\nnamespace Draw {\n  /** Doc. */\n  \
        export abstract class Pen {\n    @log\n    write(a: string): void {}\n  }\n}\n\
        type Id = string;\nenum Color { Red }";
    let expected_typed = [
        "Shape 1-1",
        "Shape.area 1-1",
        "Draw.Pen 3-7",
        "Draw.Pen.write 5-6",
        "Id 9-9",
        "Color 10-10",
    ];
    let examples: [(Language, &str, &[&str]); 6] = [
        (
            Language::Rust,
            rust,
            &[
                "App 3-5",
                "impl App<T> 7-14",
                "App::new 9-13",
                "App::new::inner 12-12",
                "impl Drop for App<u8> 15-17",
                "App::drop (Drop) 16-16",
                "tests::it_works 19-20",
                "m! 23-23",
            ],
        ),
        (
            Language::Ruby,
            ruby,
            &[
                "Shop 1-13",
                "Shop::Graph 2-12",
                "Shop::Graph#add 4-6",
                "Shop::Graph.load 8-8",
                "Shop::Graph.make 10-10",
            ],
        ),
        (
            Language::Python,
            python,
            &[
                "Graph 1-7",
                "Graph.add 2-7",
                "Graph.add.inner 5-6",
                "free 9-9",
            ],
        ),
        (
            Language::JavaScript,
            script,
            &[
                "Graph 1-8",
                "Graph.add 3-6",
                "Graph.add.inner 5-5",
                "Graph.size (get) 7-7",
                "load 9-11",
                "api.save 13-13",
            ],
        ),
        (Language::TypeScript, typed, &expected_typed),
        (Language::Tsx, typed, &expected_typed),
    ];
    for (language, text, expected) in examples {
        assert_eq!(defined(language, text), expected, "{language:?}");
    }
    assert_eq!(definitions(Language::Toml, "a = 1"), None);
}

#[test]
fn definitions_survive_broken_code() {
    let broken = "fn first() {}\n\nfn broken( {{{ \"\n\nfn last() {}";
    assert!(defined(Language::Rust, broken).contains(&"first 1-1".to_owned()));
    // Deep code neither ends the program nor needs very much memory.
    let deep = "def a():\n".repeat(3) + &"fn a() { ".repeat(2_000);
    for language in [
        Language::Rust,
        Language::Ruby,
        Language::Python,
        Language::JavaScript,
        Language::TypeScript,
    ] {
        let found = definitions(language, &deep).unwrap_or_default();
        assert!(found.iter().all(|one| one.name.len() < 500));
    }
}

/// Prints how long the largest files of this project take. Run it with `--release --ignored
/// --nocapture`.
#[test]
#[ignore = "it only measures"]
fn how_long_definitions_take() {
    for file in [
        "choreographer-tui/src/app.rs",
        "choreographer/tests/workers.rs",
    ] {
        let path = format!("{}/../{file}", env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(path).unwrap();
        for _ in 0..4 {
            let start = Instant::now();
            let count = definitions(Language::Rust, &text).unwrap().len();
            println!(
                "{file}: {} bytes, {count} in {:?}",
                text.len(),
                start.elapsed()
            );
        }
    }
}
