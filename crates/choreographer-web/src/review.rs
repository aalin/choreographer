//! Finished work that the user reviews on the page: what is always known of it, and its changes,
//! which are large and only read on request.

use crate::markdown;
use crate::messages::{
    ChangedFile, EarlierComment, Icon, Line, LineKind, NewChanges, OpenReview, PlacedComment,
    Suggested, TaskOutcome, ToPage, Told, WhyToLook,
};
use crate::settled;
use choreographer_core::assignment::{self, Assignment, Review, Since, TaskResult};
use choreographer_core::comments::{self, Comment, Place};
use choreographer_core::diff::{self, Kind, Row};
use choreographer_core::graph::{Graph, TaskId};
use choreographer_core::seen::SeenImage;
use choreographer_syntax::Group;
use choreographer_syntax::marks::{Code, Marks};

/// `tasks` are those of the work.
pub fn open(work: &Assignment, tasks: Vec<TaskId>, graph: &Graph) -> OpenReview {
    let why = work.why_to_look();
    let read = work.messages.iter().filter(|m| m.delivered_at.is_some());
    let told = read.map(|message| Told {
        who: message.who(),
        text: markdown::parse(&message.text),
    });
    let results = work.group.iter().map(|member| {
        let mut known = graph.tasks.iter();
        let task = known.find(|task| task.id == member.task);
        let (icon, words) = match member.result {
            Some(result @ TaskResult::Done) => (Icon::Done, result.to_string()),
            Some(result @ TaskResult::NotNecessary) => (Icon::Cancelled, result.to_string()),
            Some(result @ TaskResult::NotDone) => (Icon::Warning, result.to_string()),
            None => (Icon::Warning, "no result".into()),
        };
        TaskOutcome {
            task: member.task,
            title: task.map(|task| task.title.clone()).unwrap_or_default(),
            icon,
            words,
            reason: member.reason.clone(),
        }
    });
    OpenReview {
        work: work.id,
        from: work.title.clone(),
        tasks,
        why: why.map(|(text, weight)| WhyToLook { text, weight }),
        decision: markdown::parse(work.decision.as_deref().unwrap_or_default()),
        summary: markdown::parse(work.summary.as_deref().unwrap_or_default()),
        suggestions: suggestions(work),
        results: results.collect(),
        told: told.collect(),
        advice: settled::about_work(work),
        sent_back: settled::sent_back(work),
    }
}

/// What the worker suggests for the documentation.
pub fn suggestions(work: &Assignment) -> Vec<Suggested> {
    let all = work.suggestions.iter();
    let all = all.map(|one| Suggested {
        title: one.title.clone(),
        details: markdown::parse(&one.details),
    });
    all.collect()
}

/// The changes, with failed checks first. `images` are those of this work, the newest first.
pub fn read(review: Review, images: Vec<SeenImage>) -> ToPage {
    let mut checks = review.checks;
    checks.sort_by_key(|check| check.passed);
    let rows = diff::parse(&review.diff);
    ToPage::Review {
        commit: review.commit,
        checks,
        total: diff::total(&rows),
        files: files(&rows),
        was_reviewed: review.was_reviewed,
        images: images.into_iter().map(|image| image.file).collect(),
    }
}

/// What is new since the user last decided.
pub fn read_since(since: Since) -> ToPage {
    let changes = since.changes.map(|changes| {
        let rows = diff::parse(&changes.diff);
        let conflicts = changes.conflicts.iter();
        NewChanges {
            total: diff::total(&rows),
            files: files(&rows),
            conflicts: conflicts.map(|name| visible(name)).collect(),
        }
    });
    ToPage::Since {
        commit: since.commit,
        changes,
    }
}

pub fn files(rows: &[Row]) -> Vec<ChangedFile> {
    let code = Code::new(rows);
    code.prepare(rows);
    let mut files: Vec<ChangedFile> = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let (text, looks) = match code.marks(rows, index) {
            Some(marks) => looks(&row.text, marks),
            None => (visible(&row.text), None),
        };
        let kind = match row.kind {
            Kind::File => {
                files.push(ChangedFile {
                    name: text,
                    added: 0,
                    removed: 0,
                    lines: Vec::new(),
                });
                continue;
            }
            Kind::Hunk => LineKind::Hunk,
            Kind::Added => LineKind::Added,
            Kind::Removed => LineKind::Removed,
            Kind::Context => LineKind::Context,
            Kind::Note => LineKind::Note,
        };
        // Git names a file before it says anything about it.
        let Some(file) = files.last_mut() else {
            continue;
        };
        file.added += usize::from(kind == LineKind::Added);
        file.removed += usize::from(kind == LineKind::Removed);
        file.lines.push(Line {
            kind,
            number: row.number,
            text,
            looks,
        });
    }
    files
}

/// Added to the look of a word that changed. The page has the same numbers in `changes.tsx`.
const CHANGED: usize = 10;

/// The visible text of a line, and how its pieces look, see [`Line::looks`]. Each piece is made
/// visible on its own, so its length is the one that the page sees.
pub fn looks(text: &str, marks: &Marks) -> (String, Option<Vec<usize>>) {
    let tokens = marks.tokens.iter().map(|token| &token.range);
    let ranges = tokens.chain(&marks.changed);
    let mut ends: Vec<_> = ranges.flat_map(|range| [range.start, range.end]).collect();
    ends.sort_unstable();
    ends.dedup();
    let mut shown = String::new();
    let mut looks: Vec<usize> = Vec::new();
    let (mut start, mut tokens, mut changed) = (0, &marks.tokens[..], &marks.changed[..]);
    for end in ends {
        // Both are in their order and do not overlap.
        while let [token, rest @ ..] = tokens
            && token.range.end <= start
        {
            tokens = rest;
        }
        while let [range, rest @ ..] = changed
            && range.end <= start
        {
            changed = rest;
        }
        let token = tokens.first().filter(|token| token.range.start <= start);
        let group = token.map_or(0, |token| match token.kind.group() {
            Group::Keyword => 1,
            Group::Literal => 2,
            Group::Comment => 3,
            Group::Type => 4,
            Group::Name => 5,
        });
        let is_changed = changed.first().is_some_and(|range| range.start <= start);
        let look = group + if is_changed { CHANGED } else { 0 };
        let piece = visible(&text[start..end]);
        let length = piece.encode_utf16().count();
        shown += &piece;
        start = end;
        match looks[..] {
            _ if length == 0 => {}
            [.., ref mut last, same] if same == look => *last += length,
            _ => looks.extend([length, look]),
        }
    }
    shown += &visible(&text[start..]);
    (shown, Some(looks).filter(|looks| !looks.is_empty()))
}

/// The rows of each file, which begin with its name: the same files and lines as in [`files`].
fn by_file(rows: &[Row]) -> Vec<&[Row]> {
    let is_file = |row: &Row| row.kind == Kind::File;
    let start = rows.iter().position(is_file).unwrap_or(rows.len());
    rows[start..].chunk_by(|_, next| !is_file(next)).collect()
}

/// All comments as one message to the worker, with the code as it really is. Refuses them if they
/// are not about these changes. `new` is only needed for comments on the new changes.
pub fn message(
    review: &Review,
    new: Option<&assignment::NewChanges>,
    commit: &str,
    general: &str,
    placed: &[PlacedComment],
    earlier: &[EarlierComment],
) -> Result<String, String> {
    if review.commit != commit {
        return Err("The work has changed since you read it. Nothing was sent.".into());
    }
    let rows = diff::parse(&review.diff);
    let new_rows = diff::parse(new.map_or("", |new| &new.diff));
    let (files, new_files) = (by_file(&rows), by_file(&new_rows));
    let mut placed: Vec<_> = placed.iter().collect();
    placed.sort_by_key(|comment| (comment.is_new, comment.file, comment.line));
    let mut all = Vec::new();
    for comment in placed {
        let PlacedComment {
            file,
            line,
            text,
            is_new,
        } = comment;
        let files = if *is_new { &new_files } else { &files };
        let found = files.get(*file).and_then(|rows| {
            let (name, lines) = rows.split_first()?;
            let place = match line {
                None => Place::File,
                Some(line) => {
                    let row = lines.get(*line)?;
                    let (number, code) = (row.number?, &*row.text);
                    match row.kind == Kind::Removed {
                        true if *is_new => Place::Gone { number, code },
                        is_removed => Place::Line {
                            number,
                            is_removed,
                            code,
                        },
                    }
                }
            };
            Some((&*name.text, place))
        });
        let (file, place) =
            found.ok_or("A comment is on a line that does not exist. Nothing was sent.")?;
        all.push(Comment { file, place, text });
    }
    all.extend(earlier.iter().map(|comment| Comment {
        file: &comment.file,
        place: Place::Before {
            number: comment.number,
            is_removed: comment.is_removed,
        },
        text: &comment.text,
    }));
    Ok(comments::message(general, all))
}

/// Names the characters that would be invisible or change the order of the others, because code
/// has to look like what it does.
pub fn visible(text: &str) -> String {
    let is_hidden = |character: char| {
        character.is_control() && character != '\t'
            || matches!(
                character,
                '\u{61c}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{2028}' | '\u{2029}'
                    | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'
            )
    };
    if !text.contains(is_hidden) {
        return text.into();
    }
    let mut shown = String::new();
    for character in text.chars() {
        match is_hidden(character) {
            true => shown += &format!("<U+{:04X}>", u32::from(character)),
            false => shown.push(character),
        }
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;
    use choreographer_core::assignment::{AssignmentId, Check};

    #[test]
    fn a_review_has_its_failed_checks_first_and_its_lines_by_file() {
        let check = |command: &str, passed| Check {
            command: command.into(),
            passed,
            output: String::new(),
        };
        let diff = "diff --git a/a.rs b/a.rs\nindex 1..2 100644\n--- a/a.rs\n+++ b/a.rs\n\
                    @@ -7,2 +7,2 @@ fn a() {\n same\n-old\n+n\u{202e}ew\n\
                    diff --git a/b.png b/b.png\nnew file mode 100644\nBinary files differ";
        let ToPage::Review {
            commit,
            checks,
            total,
            files,
            was_reviewed: true,
            ..
        } = read(
            Review {
                assignment: AssignmentId(1),
                commit: "abc".into(),
                checks: vec![check("lint", true), check("test", false)],
                diff: diff.into(),
                was_reviewed: true,
            },
            Vec::new(),
        )
        else {
            panic!("no review");
        };
        assert_eq!(
            (&*commit, &*total),
            ("abc", "2 files, 1 line added, 1 removed")
        );
        assert_eq!(checks[0].command, "test");
        let lines = |file: &ChangedFile| {
            let lines = file.lines.iter();
            let lines = lines.map(|line| (line.kind, line.number, line.text.clone()));
            lines.collect::<Vec<_>>()
        };
        let expected = [
            (LineKind::Hunk, None, "@@ -7,2 +7,2 @@ fn a() {".into()),
            (LineKind::Context, Some(7), "same".into()),
            (LineKind::Removed, Some(8), "old".into()),
            (LineKind::Added, Some(8), "n<U+202E>ew".into()),
        ];
        assert_eq!(lines(&files[0]), expected);
        assert_eq!((files[0].added, files[0].removed), (1, 1));
        assert_eq!(files[1].name, "b.png");
        assert_eq!(files[1].lines.len(), 2);
    }

    #[test]
    fn colors_and_changed_words_fit_the_text_that_the_page_shows() {
        let diff = "diff --git a/a.rs b/a.rs\n@@ -7 +7 @@\n\
                    -let größe = \"é😀\u{202e}\" + 1; // same words\n\
                    +let größe = \"é😀\u{202e}\" + 25; // same words";
        let files = files(&diff::parse(diff));
        let line = &files[0].lines[2];
        assert_eq!(line.text, "let größe = \"é😀<U+202E>\" + 25; // same words");
        let units: Vec<_> = line.text.encode_utf16().collect();
        let mut start = 0;
        let pieces = line.looks.as_ref().unwrap().chunks(2).map(|piece| {
            let text = String::from_utf16(&units[start..start + piece[0]]).unwrap();
            start += piece[0];
            (text, piece[1])
        });
        let expected = [
            ("let", 1),
            (" größe = ", 0),
            ("\"é😀<U+202E>\"", 2),
            (" + ", 0),
            ("25", 2 + CHANGED),
            ("; ", 0),
            ("// same words", 3),
        ];
        let expected = expected.map(|(text, look)| (text.to_owned(), look));
        assert_eq!(pieces.collect::<Vec<_>>(), expected);
        // The head of a hunk is no code.
        assert_eq!(files[0].lines[0].looks, None);
    }

    const DIFF: &str = "diff --git a/a.rs b/a.rs\nindex 1..2 100644\n--- a/a.rs\n+++ b/a.rs\n\
                        @@ -7,2 +7,2 @@ fn a() {\n same\n-old\n+n\u{202e}ew\n\
                        diff --git a/b.png b/b.png\nnew file mode 100644\nBinary files differ";

    fn commented(commit: &str, places: &[(usize, Option<usize>)]) -> Result<String, String> {
        let review = Review {
            assignment: AssignmentId(1),
            commit: "abc".into(),
            checks: Vec::new(),
            diff: DIFF.into(),
            was_reviewed: false,
        };
        let placed = places.iter().map(|&(file, line)| PlacedComment {
            file,
            line,
            text: format!("On {file} {line:?}"),
            is_new: false,
        });
        let earlier = EarlierComment {
            file: "c.rs".into(),
            number: Some(3),
            is_removed: false,
            text: "Still wrong".into(),
        };
        let placed: Vec<_> = placed.collect();
        message(&review, None, commit, "Almost", &placed, &[earlier])
    }

    #[test]
    fn comments_on_new_changes_are_checked_against_these() {
        let review = Review {
            assignment: AssignmentId(1),
            commit: "abc".into(),
            checks: Vec::new(),
            diff: DIFF.into(),
            was_reviewed: true,
        };
        // It was added in the version before, so all changes do not have it.
        let new = assignment::NewChanges {
            diff: "diff --git a/c.rs b/c.rs\nindex 1..2 100644\n--- a/c.rs\n+++ b/c.rs\n\
                   @@ -4,2 +4 @@\n-gone\n same"
                .into(),
            conflicts: Vec::new(),
        };
        let on = |line, is_new| PlacedComment {
            file: 0,
            line: Some(line),
            text: "Why?".into(),
            is_new,
        };
        let send = |placed: &[_], new| message(&review, new, "abc", "", placed, &[]);
        let expected = "a.rs, removed line 8:\n> old\nWhy?\n\n\
                        c.rs, line 4 in the version before, now removed:\n> gone\nWhy?\n\n\
                        c.rs, line 4:\n> same\nWhy?";
        let placed = [on(2, true), on(1, true), on(2, false)];
        assert_eq!(send(&placed, Some(&new)).as_deref(), Ok(expected));
        assert!(send(&[on(3, true)], Some(&new)).is_err());
        assert!(send(&[on(1, true)], None).is_err());
    }

    #[test]
    fn the_worker_gets_all_comments_with_the_real_code() {
        let places = [(1, None), (0, Some(3)), (0, Some(2)), (0, None)];
        let expected = "Almost\n\n\
                        a.rs:\nOn 0 None\n\n\
                        a.rs, removed line 8:\n> old\nOn 0 Some(2)\n\n\
                        a.rs, line 8:\n> n\u{202e}ew\nOn 0 Some(3)\n\n\
                        b.png:\nOn 1 None\n\n\
                        c.rs, line 3 in the version before:\nStill wrong";
        assert_eq!(commented("abc", &places).as_deref(), Ok(expected));
    }

    #[test]
    fn comments_on_another_commit_or_nothing_are_refused() {
        assert!(commented("abd", &[(0, None)]).is_err());
        // The first line of the file is the head of a hunk, which cannot have a comment.
        for place in [(2, None), (0, Some(4)), (0, Some(0))] {
            assert!(commented("abc", &[place]).is_err(), "{place:?}");
        }
    }
}
