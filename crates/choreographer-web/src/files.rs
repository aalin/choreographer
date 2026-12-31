//! The files of the integration branch, as the page shows them.

use crate::images;
use crate::markdown;
use crate::messages::{
    CodeLine, Drawn, FileContent, FileList, ListedFile, OpenFile, Roots, ToPage,
};
use crate::review::{looks, visible};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use choreographer_core::files::{self, FileKind, FileRead, NotShown};
use choreographer_syntax::marks::Marks;
use choreographer_syntax::{Language, highlight};
use std::collections::HashSet;
use std::path::Path;

/// Where the files of this project are, and its worktrees.
pub fn roots(project: &Path, worktrees: &Path) -> Roots {
    let names = |path: &Path| {
        let real = path.canonicalize().ok();
        let mut names: Vec<_> = [Some(path), real.as_deref()]
            .into_iter()
            .flatten()
            .map(|path| format!("{}/", path.display()))
            .collect();
        names.dedup();
        names
    };
    Roots {
        projects: names(project),
        worktrees: names(worktrees),
    }
}

pub fn list(list: files::FileList, roots: Roots) -> ToPage {
    let list = match list {
        files::FileList::NoBranch => FileList::NoBranch {},
        files::FileList::Unchanged => FileList::Unchanged {},
        files::FileList::Files {
            commit,
            files,
            left_out,
        } => FileList::Files {
            commit,
            files: files.into_iter().map(listed).collect(),
            left_out,
            roots,
        },
    };
    ToPage::Files { list }
}

fn listed(file: files::ListedFile) -> ListedFile {
    let shown = visible(&file.path);
    ListedFile {
        shown: (shown != file.path).then_some(shown),
        path: file.path,
        kind: (file.kind != FileKind::File).then_some(file.kind),
    }
}

fn has_ending(path: &str, endings: &[&str]) -> bool {
    let ending = Path::new(path)
        .extension()
        .and_then(|ending| ending.to_str());
    ending.is_some_and(|ending| endings.iter().any(|one| ending.eq_ignore_ascii_case(one)))
}

/// Whether [`read`] needs to know which files there are.
pub fn has_links(file: &FileRead) -> bool {
    matches!(file.content, files::FileContent::Text { .. })
        && has_ending(&file.path, &["md", "markdown"])
}

/// The paths of all files.
pub fn paths(list: files::FileList) -> HashSet<String> {
    match list {
        files::FileList::Files { files, .. } => files.into_iter().map(|file| file.path).collect(),
        files::FileList::NoBranch | files::FileList::Unchanged => HashSet::new(),
    }
}

/// The type and the content of an image, or nothing if the file is none. An SVG could have scripts.
/// The page puts it into an `<img>`, where none runs.
pub fn image(file: FileRead) -> Option<(&'static str, Vec<u8>)> {
    match file.content {
        files::FileContent::Image { format, data } => {
            let kind = images::kind_of(&format)?;
            Some((kind, BASE64_STANDARD.decode(data).ok()?))
        }
        files::FileContent::Text { text } if has_ending(&file.path, &["svg"]) => {
            Some(("image/svg+xml", text.into_bytes()))
        }
        _ => None,
    }
}

/// `paths` are those of all files if it [`has_links`].
pub fn read(file: FileRead, paths: &HashSet<String>) -> ToPage {
    let has_links = has_links(&file);
    let content = match file.content {
        files::FileContent::Text { text } => FileContent::Text {
            lines: lines(&file.path, &text),
            drawn: if has_links {
                let blocks = markdown::parse_file(&text, &file.path, paths);
                (!blocks.is_empty()).then_some(Drawn::Markdown { blocks })
            } else {
                has_ending(&file.path, &["svg"]).then_some(Drawn::Svg {})
            },
        },
        files::FileContent::Image { .. } => FileContent::Image {},
        files::FileContent::NotShown { reason } => match reason {
            NotShown::TooLarge => FileContent::TooLarge {},
            NotShown::Binary => FileContent::Binary {},
        },
        files::FileContent::Link { target } => FileContent::Link {
            target: visible(&target),
        },
        files::FileContent::Submodule { commit } => FileContent::Submodule { commit },
        files::FileContent::Missing => FileContent::Missing {},
    };
    let file = OpenFile {
        name: visible(&file.path),
        commit: file.commit,
        size: file.size,
        content,
    };
    ToPage::File { file }
}

/// The lines without what ends them. A line break at the end begins no other line.
fn lines(path: &str, text: &str) -> Vec<CodeLine> {
    let language = Language::from_file(path, text.lines().next());
    let tokens = language.and_then(|language| highlight(language, text));
    let mut tokens = tokens.unwrap_or_default().into_iter();
    let lines = text.split_inclusive('\n').map(|line| {
        let line = match line.strip_suffix('\n') {
            Some(line) => line.strip_suffix('\r').unwrap_or(line),
            None => line,
        };
        let mut tokens = tokens.next().unwrap_or_default();
        // They can contain the `\r`.
        tokens.retain_mut(|token| {
            token.range.end = token.range.end.min(line.len());
            token.range.start < token.range.end
        });
        let changed = Vec::new();
        let (text, looks) = looks(line, &Marks { tokens, changed });
        CodeLine { text, looks }
    });
    lines.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_becomes_its_visible_lines_with_their_colors() {
        let text = "// é\u{202e}\r\nlet a = 1;\r\n\r\n  b\rc\n";
        let found = lines("src/a.rs", text);
        let shown: Vec<_> = found.iter().map(|line| &*line.text).collect();
        assert_eq!(shown, ["// é<U+202E>", "let a = 1;", "", "  b<U+000D>c"]);
        // The whole comment, as long as the page shows it.
        assert_eq!(found[0].looks, Some(vec![12, 3]));
        assert_eq!(found[1].looks, Some(vec![3, 1, 5, 0, 1, 2]));
        assert_eq!(found[2].looks, None);

        let plain = |text: &str| lines("notes", text).len();
        assert_eq!(
            [plain(""), plain("\n"), plain("a"), plain("a\n\n")],
            [0, 1, 1, 2]
        );
    }

    #[test]
    fn an_svg_is_only_a_text_or_the_content_of_an_image() {
        let source = "<svg xmlns=\"http://www.w3.org/2000/svg\"><script>alert(1)</script></svg>";
        let file = |path: &str| FileRead {
            path: path.into(),
            commit: None,
            size: None,
            content: files::FileContent::Text {
                text: source.into(),
            },
        };
        let ToPage::File { file: shown } = read(file("web/a.SVG"), &HashSet::new()) else {
            panic!("no file");
        };
        let FileContent::Text { lines, drawn } = shown.content else {
            panic!("no text");
        };
        assert_eq!((&*lines[0].text, drawn), (source, Some(Drawn::Svg {})));
        let content = source.as_bytes().to_vec();
        assert_eq!(image(file("web/a.SVG")), Some(("image/svg+xml", content)));
        assert_eq!(image(file("web/a.html")), None);
    }

    #[test]
    fn a_name_is_shown_clean_and_keeps_its_path() {
        let file = |path: &str, kind| {
            listed(files::ListedFile {
                path: path.into(),
                kind,
            })
        };
        let usual = file("src/a b.rs", FileKind::File);
        assert_eq!((usual.shown, usual.kind), (None, None));
        let strange = file("a\nb/c", FileKind::Link);
        assert_eq!(strange.path, "a\nb/c");
        assert_eq!(strange.shown.as_deref(), Some("a<U+000A>b/c"));
        assert_eq!(strange.kind, Some(FileKind::Link));
    }
}
