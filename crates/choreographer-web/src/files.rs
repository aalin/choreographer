//! The files of the integration branch, as the page shows them.

use crate::messages::{CodeLine, FileContent, FileList, ListedFile, OpenFile, ToPage};
use crate::review::{looks, visible};
use choreographer_core::files::{self, FileKind, FileRead, NotShown};
use choreographer_syntax::marks::Marks;
use choreographer_syntax::{Language, highlight};

pub fn list(list: files::FileList) -> ToPage {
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

pub fn read(file: FileRead) -> ToPage {
    let content = match file.content {
        files::FileContent::Text { text } => FileContent::Text {
            lines: lines(&file.path, &text),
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
