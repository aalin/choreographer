//! The languages, and how to recognize them.

use crate::Kind;
use crate::guard::{self, Guard};
use std::sync::LazyLock;
use tree_sitter::Query;
use tree_sitter_language::LanguageFn;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    Bash,
    Css,
    Html,
    JavaScript,
    Json,
    Markdown,
    Python,
    Ruby,
    Rust,
    Toml,
    TypeScript,
    /// TypeScript with elements like in HTML.
    Tsx,
    Yaml,
}

impl Language {
    /// Finds a language by its name, such as the one at the start of a code block in Markdown.
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name.to_ascii_lowercase().as_str() {
            "bash" | "sh" | "shell" | "zsh" | "ksh" | "dash" => Self::Bash,
            "css" => Self::Css,
            "html" | "htm" | "xhtml" => Self::Html,
            "javascript" | "js" | "jsx" | "mjs" | "cjs" | "node" => Self::JavaScript,
            "json" | "jsonc" | "json5" | "jsonl" => Self::Json,
            "markdown" | "md" => Self::Markdown,
            "python" | "py" | "pyi" | "python3" => Self::Python,
            "ruby" | "rb" | "rake" | "gemspec" | "ru" => Self::Ruby,
            "rust" | "rs" => Self::Rust,
            "toml" => Self::Toml,
            "typescript" | "ts" | "mts" | "cts" => Self::TypeScript,
            "tsx" => Self::Tsx,
            "yaml" | "yml" => Self::Yaml,
            _ => return None,
        })
    }

    /// Finds the language of a file. The first line is only needed for a file without an ending,
    /// where it can name a program, such as `#!/bin/sh`.
    pub fn from_file(path: &str, first_line: Option<&str>) -> Option<Self> {
        let name = path.rsplit('/').next().unwrap_or(path);
        match name {
            "Cargo.lock" | "poetry.lock" | "uv.lock" => return Some(Self::Toml),
            "Gemfile" | "Rakefile" => return Some(Self::Ruby),
            ".bashrc" | ".bash_profile" | ".profile" | ".zshrc" | ".zshenv" | ".envrc" => {
                return Some(Self::Bash);
            }
            _ => {}
        }
        // The dot of a hidden file starts no ending.
        match name.trim_start_matches('.').rsplit_once('.') {
            Some((_, ending)) => Self::from_name(ending),
            None => first_line.and_then(Self::from_first_line),
        }
    }

    fn from_first_line(line: &str) -> Option<Self> {
        let mut words = line.strip_prefix("#!")?.split_whitespace();
        let program = |word: &str| word.rsplit('/').next().unwrap_or_default().to_owned();
        let mut name = program(words.next()?);
        if name == "env" {
            name = program(words.find(|word| !word.starts_with('-') && !word.contains('='))?);
        }
        // Such as `python3.12`.
        Self::from_name(name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.'))
    }

    /// Whether [`definitions`](crate::definitions) knows this language.
    pub fn has_definitions(self) -> bool {
        matches!(
            self,
            Self::JavaScript
                | Self::Python
                | Self::Ruby
                | Self::Rust
                | Self::TypeScript
                | Self::Tsx
        )
    }

    /// What can start before the first line of a part, and where it ends.
    pub(crate) fn enclosures(self) -> &'static [(&'static str, &'static str)] {
        const COMMENT: (&str, &str) = ("/*", "*/");
        match self {
            Self::Rust => &[COMMENT],
            Self::JavaScript | Self::TypeScript | Self::Tsx => &[COMMENT],
            Self::Css => &[COMMENT],
            Self::Python => &[("\"\"\"", "\"\"\""), ("'''", "'''")],
            Self::Html | Self::Markdown => &[("<!--", "-->")],
            Self::Toml => &[("a = \"\"\"", "\"\"\""), ("a = '''", "'''")],
            Self::Bash | Self::Ruby | Self::Json | Self::Yaml => &[],
        }
    }

    pub(crate) fn load(self) -> &'static Grammar {
        macro_rules! grammar {
            ($language:expr, $highlights:expr, $injections:expr) => {
                grammar!($language, $highlights, $injections, guard::anything)
            };
            ($language:expr, $highlights:expr, $injections:expr, $guard:expr) => {{
                static GRAMMAR: LazyLock<Grammar> =
                    LazyLock::new(|| Grammar::new($language, $highlights, $injections, $guard));
                &GRAMMAR
            }};
        }
        match self {
            Self::Bash => grammar!(
                tree_sitter_bash::LANGUAGE,
                &[tree_sitter_bash::HIGHLIGHT_QUERY],
                ""
            ),
            Self::Css => grammar!(
                tree_sitter_css::LANGUAGE,
                &[tree_sitter_css::HIGHLIGHTS_QUERY],
                ""
            ),
            Self::Html => grammar!(
                tree_sitter_html::LANGUAGE,
                &[tree_sitter_html::HIGHLIGHTS_QUERY],
                tree_sitter_html::INJECTIONS_QUERY
            ),
            Self::JavaScript => grammar!(
                tree_sitter_javascript::LANGUAGE,
                &[
                    tree_sitter_javascript::HIGHLIGHT_QUERY,
                    tree_sitter_javascript::JSX_HIGHLIGHT_QUERY,
                ],
                ""
            ),
            Self::Json => grammar!(
                tree_sitter_json::LANGUAGE,
                // Here, the pattern for strings comes last and would win.
                &[
                    tree_sitter_json::HIGHLIGHTS_QUERY,
                    "(pair key: (_) @property)",
                ],
                ""
            ),
            Self::Markdown => grammar!(
                tree_sitter_md::LANGUAGE,
                &[tree_sitter_md::HIGHLIGHT_QUERY_BLOCK],
                tree_sitter_md::INJECTION_QUERY_BLOCK
            ),
            Self::Python => grammar!(
                tree_sitter_python::LANGUAGE,
                &[tree_sitter_python::HIGHLIGHTS_QUERY],
                "",
                guard::python
            ),
            Self::Ruby => grammar!(
                tree_sitter_ruby::LANGUAGE,
                &[tree_sitter_ruby::HIGHLIGHTS_QUERY],
                "",
                guard::ruby
            ),
            Self::Rust => grammar!(
                tree_sitter_rust::LANGUAGE,
                &[tree_sitter_rust::HIGHLIGHTS_QUERY],
                ""
            ),
            Self::Toml => grammar!(
                tree_sitter_toml_ng::LANGUAGE,
                // Its pattern takes the whole line for the key.
                &[
                    tree_sitter_toml_ng::HIGHLIGHTS_QUERY,
                    "(pair) @none (pair (bare_key) @property)",
                ],
                ""
            ),
            Self::TypeScript => grammar!(
                tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
                // It only has what JavaScript lacks.
                &[
                    tree_sitter_javascript::HIGHLIGHT_QUERY,
                    tree_sitter_typescript::HIGHLIGHTS_QUERY,
                ],
                ""
            ),
            Self::Tsx => grammar!(
                tree_sitter_typescript::LANGUAGE_TSX,
                &[
                    tree_sitter_javascript::HIGHLIGHT_QUERY,
                    tree_sitter_javascript::JSX_HIGHLIGHT_QUERY,
                    tree_sitter_typescript::HIGHLIGHTS_QUERY,
                ],
                ""
            ),
            Self::Yaml => grammar!(
                tree_sitter_yaml::LANGUAGE,
                &[tree_sitter_yaml::HIGHLIGHTS_QUERY],
                "",
                guard::yaml
            ),
        }
    }
}

/// The text inside a paragraph of Markdown has a grammar of its own.
pub fn markdown_inline() -> &'static Grammar {
    static GRAMMAR: LazyLock<Grammar> = LazyLock::new(|| {
        Grammar::new(
            tree_sitter_md::INLINE_LANGUAGE,
            &[tree_sitter_md::HIGHLIGHT_QUERY_INLINE],
            "",
            guard::anything,
        )
    });
    &GRAMMAR
}

pub struct Grammar {
    pub language: tree_sitter::Language,
    /// Its later patterns win.
    pub highlights: Query,
    /// The meaning of each capture. Nothing if we do not know it.
    pub meanings: Vec<Option<Meaning>>,
    /// Where the text contains code in another language.
    pub injections: Option<Query>,
    /// Every text has to pass it before it is parsed.
    pub is_safe: Guard,
}

/// Nothing means that it looks like normal code, also inside a string.
pub type Meaning = Option<Kind>;

impl Grammar {
    /// The queries belong to the grammars, and a test loads each of them.
    fn new(language: LanguageFn, highlights: &[&str], injections: &str, is_safe: Guard) -> Self {
        let language = tree_sitter::Language::from(language);
        let query =
            |text: &str| Query::new(&language, text).expect("a query has to match its grammar");
        let mut highlights = query(&highlights.join("\n"));
        for pattern in 0..highlights.pattern_count() {
            // It would need to know which names are local variables.
            let mut predicates = highlights.property_predicates(pattern).iter();
            if predicates.any(|(property, _)| &*property.key == "local") {
                highlights.disable_pattern(pattern);
            }
        }
        let names = highlights.capture_names().iter();
        let meanings = names.map(|name| meaning(name)).collect();
        let injections = (!injections.is_empty()).then(|| query(injections));
        Self {
            language,
            highlights,
            meanings,
            injections,
            is_safe,
        }
    }
}

/// Translates the names that the queries use.
fn meaning(name: &str) -> Option<Meaning> {
    let kind = match name {
        "string.special.key" => Kind::Property,
        "string.escape" | "escape" | "boolean" | "number" => Kind::Literal,
        "constructor" | "namespace" => Kind::Type,
        "label" => Kind::Attribute,
        "text.title" => Kind::Title,
        "text.literal" | "text.uri" | "text.reference" => Kind::String,
        _ => match name.split('.').next().unwrap_or(name) {
            "keyword" => Kind::Keyword,
            "string" => Kind::String,
            "constant" => Kind::Literal,
            "comment" => Kind::Comment,
            "type" => Kind::Type,
            "function" => Kind::Function,
            "property" => Kind::Property,
            "tag" => Kind::Tag,
            "attribute" => Kind::Attribute,
            "variable" | "operator" | "punctuation" | "embedded" | "none" => return Some(None),
            _ => return None,
        },
    };
    Some(Some(kind))
}
