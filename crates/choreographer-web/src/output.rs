//! The output of a worker. The page asks for the newest entries again and again, so it gets a short
//! line for each, and older entries and everything about one of them only on request.

use crate::chat::cut;
use crate::markdown;
use crate::messages::{
    ChangedFile, Entry, Line, LineKind, ListedStep, Said, StepPlace, ToPage, Whole, WholeCall,
};
use crate::review::{self, visible};
use choreographer_core::activity::{
    self, Call, CallState, ChangeKind, DiffLine, EntryId, FileChange, Output, StepState, What,
};
use choreographer_core::diff::{Kind, Row};
use choreographer_core::doing::{doing, relative, short};
use choreographer_texts::web as texts;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;

/// How many entries the page gets at once: of the newest, and of older ones.
const ENTRIES: usize = 20;
const OLDER: usize = 50;
/// The most characters of a text of the agent, of a line, and of a result.
const TEXT: usize = 1200;
const LINE: usize = 200;
const RESULT: usize = 80;
/// A longer result does not always have room beside an open entry, so it is below that, too.
const NARROW: usize = 24;

/// The newest entries in short, and those of `running` that are older.
pub fn newest(entries: &[activity::Entry], running: &[String], project: &Path) -> ToPage {
    let (older, newest) = entries.split_at(entries.len().saturating_sub(ENTRIES));
    let changed = running.iter().filter_map(|id| find(older, id));
    ToPage::Output {
        entries: newest
            .iter()
            .map(|entry| in_short(entry, project))
            .collect(),
        changed: changed.map(|entry| in_short(entry, project)).collect(),
        first: entries.first().map(|entry| name(entry.id)),
    }
}

/// Those before this entry, which does not have to exist any more.
pub fn older(entries: &[activity::Entry], before: &str, project: &Path) -> ToPage {
    let end = id(before).map_or(0, |id| entries.partition_point(|entry| entry.id < id));
    let found = &entries[end.saturating_sub(OLDER)..end];
    ToPage::Output {
        entries: found.iter().map(|entry| in_short(entry, project)).collect(),
        changed: Vec::new(),
        first: entries.first().map(|entry| name(entry.id)),
    }
}

/// Everything that the daemon knows about one entry.
pub fn whole(entries: &[activity::Entry], id: &str, project: &Path) -> ToPage {
    let entry = find(entries, id);
    ToPage::Entry {
        whole: entry.map(|entry| Box::new(everything(entry, project))),
        version: entry.and_then(|entry| in_short(entry, project).version),
    }
}

fn name(id: EntryId) -> String {
    format!("{} {}", id.run, id.number)
}

fn id(name: &str) -> Option<EntryId> {
    let (run, number) = name.split_once(' ')?;
    Some(EntryId {
        run: run.parse().ok()?,
        number: number.parse().ok()?,
    })
}

fn find<'a>(entries: &'a [activity::Entry], name: &str) -> Option<&'a activity::Entry> {
    let id = id(name)?;
    let index = entries.binary_search_by_key(&id, |entry| entry.id).ok()?;
    entries.get(index)
}

fn in_short(entry: &activity::Entry, project: &Path) -> Entry {
    let (said, has_more) = said(entry, project);
    Entry {
        id: name(entry.id),
        said,
        since: entry.since,
        took: entry.took,
        version: has_more.then(|| version(&entry.what)),
    }
}

/// Another number if anything in it has changed.
fn version(what: &What) -> u32 {
    let mut hasher = DefaultHasher::new();
    // The core's types have no hash of their own, and this has all of their fields.
    format!("{what:?}").hash(&mut hasher);
    hasher.finish() as u32
}

/// An entry in short, and whether that leaves something out.
fn said(entry: &activity::Entry, project: &Path) -> (Said, bool) {
    if let What::Message { text } = &entry.what
        && entry.subagent.is_none()
    {
        let end = text.char_indices().nth(TEXT).map(|(end, _)| end);
        let text = match end {
            Some(end) => markdown::parse(&format!("{}\u{2026}", &text[..end])),
            None => markdown::parse(text),
        };
        return (Said::Text { text }, end.is_some());
    }
    let words = words(entry, project);
    let result = result(&entry.what);
    let has_more = leaves_out(&entry.what, &words, result.as_deref(), project);
    let said = Said::Line {
        words: cut(&words, LINE),
        result: result.map(|result| cut(&result, RESULT)),
        state: match &entry.what {
            What::Ended { error: Some(_), .. } => Some(CallState::Failed),
            _ => entry.state(),
        },
        images: match &entry.what {
            What::Call(call) => call.images.clone(),
            _ => Vec::new(),
        },
    };
    (said, has_more)
}

/// What the line says, before it is cut.
fn words(entry: &activity::Entry, project: &Path) -> String {
    let line = entry.line();
    let words = match entry.state() {
        Some(CallState::Running) => doing(&line, project),
        _ => short(&line, project),
    };
    match entry.subagent {
        Some(_) => format!("subagent: {words}"),
        None => words,
    }
}

fn is_longer(text: &str, length: usize) -> bool {
    text.chars().nth(length).is_some()
}

/// Whether the line says all of this text.
fn says(words: &str, text: &str) -> bool {
    !is_longer(words, LINE) && words.contains(text.trim())
}

fn leaves_out(what: &What, words: &str, result: Option<&str>, project: &Path) -> bool {
    // The result is the last line of the output, if there is no better one.
    let has_more_output = |output: &Output| {
        let mut lines = output.start.iter().chain(&output.end);
        let is_said = |line: &String| line.trim().is_empty() || Some(line.trim()) == result;
        output.left_out > 0 || !lines.all(is_said)
    };
    let is_cut = is_longer(words, LINE) || result.is_some_and(|text| is_longer(text, RESULT));
    is_cut
        || match what {
            What::Message { text } | What::Note { text } => !says(words, text),
            What::Command {
                command, output, ..
            } => !says(words, command) || has_more_output(output),
            What::Ended { error, denied } => {
                let mut texts = error.iter().chain(denied);
                !texts.all(|text| says(words, text))
            }
            What::Call(call) => {
                let is_short = |file: &FileChange| {
                    file.lines.is_empty() && says(words, &relative(&file.path, project))
                };
                !says(words, &relative(&call.target, project))
                    || !call.steps.is_empty()
                    || !call.changes.iter().all(is_short)
                    || call.more_changes > 0
                    || has_more_output(&call.output)
            }
        }
}

/// What came out of it in a few words.
fn result(what: &What) -> Option<String> {
    match what {
        What::Call(call) => {
            if let Some(summary) = &call.summary {
                return Some(summary.clone());
            }
            if call.changes.is_empty() {
                return last_line(&call.output);
            }
            let sum =
                |count: fn(&FileChange) -> usize| -> usize { call.changes.iter().map(count).sum() };
            let (added, removed) = (sum(|file| file.added), sum(|file| file.removed));
            Some(format!("+{added} \u{2212}{removed}"))
        }
        What::Command { output, .. } => last_line(output),
        What::Message { .. } | What::Note { .. } | What::Ended { .. } => None,
    }
}

/// Where most programs say how it went.
fn last_line(output: &Output) -> Option<String> {
    let mut lines = output.start.iter().chain(&output.end).rev();
    let line = lines.find(|line| !line.trim().is_empty())?;
    Some(line.trim().to_owned())
}

fn everything(entry: &activity::Entry, project: &Path) -> Whole {
    let words = words(entry, project);
    match &entry.what {
        What::Message { text } => Whole::Text {
            text: markdown::parse(text),
        },
        What::Note { text } => Whole::Plain {
            text: visible_lines(text),
        },
        What::Ended { error, denied } => Whole::Ended {
            error: error.as_deref().map(visible_lines),
            denied: denied.iter().map(|text| visible_lines(text)).collect(),
        },
        What::Command {
            command, output, ..
        } => {
            // For the page, it is a call without anything else.
            let mut call = Call::new("", command.clone());
            call.output = output.clone();
            Whole::Call(Box::new(whole_call(&call, &words, project)))
        }
        What::Call(call) => Whole::Call(Box::new(whole_call(call, &words, project))),
    }
}

fn whole_call(call: &Call, words: &str, project: &Path) -> WholeCall {
    let target = relative(&call.target, project);
    let summary = call.summary.as_deref();
    let steps = call.steps.iter().map(|step| ListedStep {
        text: visible_lines(&step.text),
        state: match step.state {
            StepState::Done => StepPlace::Done,
            StepState::Current => StepPlace::Now,
            StepState::Open => StepPlace::Open,
        },
    });
    let Output {
        start,
        left_out,
        end,
    } = &call.output;
    WholeCall {
        target: (!says(words, &target)).then(|| visible_lines(&target)),
        summary: summary
            .filter(|text| is_longer(text, NARROW))
            .map(visible_lines),
        steps: steps.collect(),
        maybe_others: call.maybe_others && !call.changes.is_empty(),
        files: files(&call.changes, project),
        more_files: call.more_changes,
        start: visible_lines(&start.join("\n")),
        left_out: *left_out,
        end: visible_lines(&end.join("\n")),
    }
}

/// Code and output have to look like what they are, see [`visible`].
fn visible_lines(text: &str) -> String {
    text.split('\n').map(visible).collect::<Vec<_>>().join("\n")
}

/// The changed files, in the form of a review.
fn files(changes: &[FileChange], project: &Path) -> Vec<ChangedFile> {
    let row = |kind, text: &str, number: Option<u32>| Row {
        kind,
        text: text.to_owned(),
        number: number.map(|number| number as usize),
    };
    let mut rows = Vec::new();
    for change in changes {
        rows.push(row(Kind::File, &relative(&change.path, project), None));
        // Code only gets its colors behind the head of a part.
        rows.push(row(Kind::Hunk, "", None));
        rows.extend(change.lines.iter().map(|line| match line {
            DiffLine::Added(number, text) => row(Kind::Added, text, *number),
            DiffLine::Removed(number, text) => row(Kind::Removed, text, *number),
            DiffLine::Same(number, text) => row(Kind::Context, text, *number),
            // What follows is somewhere else in the file.
            DiffLine::Gap | DiffLine::LeftOut(_) => row(Kind::Hunk, "", None),
        }));
    }
    let mut files = review::files(&rows);
    for (file, change) in files.iter_mut().zip(changes) {
        // Also those that are left out.
        (file.added, file.removed) = (change.added, change.removed);
        file.lines.remove(0);
        for (line, known) in file.lines.iter_mut().zip(&change.lines) {
            if let DiffLine::LeftOut(count) = known {
                line.kind = LineKind::Note;
                line.text = left_out(*count);
            }
        }
        let what = match change.kind {
            ChangeKind::Added => Some(texts::output::NEW_FILE),
            ChangeKind::Deleted => Some(texts::output::DELETED_FILE),
            ChangeKind::Changed => change
                .lines
                .is_empty()
                .then_some(texts::output::CHANGED_FILE),
        };
        let what = what.map(|text| Line {
            kind: LineKind::Note,
            number: None,
            text: text.into(),
            looks: None,
        });
        file.lines.splice(0..0, what);
    }
    files
}

/// The same words as in the TUI.
fn left_out(lines: usize) -> String {
    let (lines, are) = match lines {
        1 => ("1 line".into(), "is"),
        _ => (format!("{lines} lines"), "are"),
    };
    format!("\u{2026} {lines} {are} only in the files of the run")
}

#[cfg(test)]
mod tests;
