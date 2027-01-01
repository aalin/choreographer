//! The history of the plan as agents read it: in short form, and never more than fits.

use crate::Result;
use crate::planner::date;
use crate::store::{Store, Wanted};
use choreographer_core::graph::Revision;
use choreographer_core::project::ProjectId;
use serde_json::{Value, json};

/// How many revisions one answer has at most.
const REVISIONS: usize = 20;

/// How many characters one answer has at most.
const ANSWER: usize = 20_000;

/// What is kept free of that for everything around the revisions.
const AROUND: usize = 500;

/// How many characters of a reason are shown.
const REASON: usize = 500;

/// How many characters of any other text are shown.
const TEXT: usize = 150;

/// The newest revisions that are wanted, as JSON. If there are more, it says how to go on.
pub fn read(store: &Store, project: ProjectId, wanted: Wanted) -> Result<String> {
    // One more shows whether something is left out.
    let found = store.newest_revisions(project, wanted, REVISIONS + 1)?;
    let mut shown = Vec::new();
    let mut free = ANSWER - AROUND;
    for revision in found.iter().take(REVISIONS) {
        let mut short = shortened(revision);
        if shown.is_empty() {
            // Without at least one revision, nobody could go on behind it.
            fit(&mut short, free);
        }
        let Some(left) = free.checked_sub(size(&short)) else {
            break;
        };
        free = left;
        shown.push(short);
    }
    let mut answer = json!({ "revisions": shown });
    if shown.len() < found.len() {
        let last = found[shown.len() - 1].number;
        answer["more"] = json!(format!(
            "Older revisions are left out. To go on, call read_history with before: {last}, and \
             with the same since and task if you used them."
        ));
    }
    Ok(answer.to_string())
}

/// The characters of a value in a list.
fn size(value: &Value) -> usize {
    value.to_string().chars().count() + 1
}

/// Leaves out the last edits of a revision that is too large on its own.
fn fit(revision: &mut Value, limit: usize) {
    if size(revision) <= limit {
        return;
    }
    let edits = std::mem::take(&mut revision["edits"]);
    let edits = edits.as_array().map_or(&[][..], Vec::as_slice);
    let note = |left_out: usize| {
        let number = &revision["revision"];
        json!(format!(
            "{left_out} more edits. read_plan with revision: {number} has their result"
        ))
    };
    let mut free = limit.saturating_sub(size(revision) + size(&note(edits.len())) + 20);
    let mut kept = Vec::new();
    for edit in edits {
        let Some(left) = free.checked_sub(size(edit)) else {
            break;
        };
        free = left;
        kept.push(edit.clone());
    }
    let note = note(edits.len() - kept.len());
    revision["edits"] = kept.into();
    revision["left_out"] = note;
}

fn shortened(revision: &Revision) -> Value {
    let edits = revision.edits.iter().map(|edit| {
        let mut edit = serde_json::to_value(edit).expect("an edit is valid JSON");
        shorten(&mut edit);
        edit
    });
    let mut short = json!({
        "revision": revision.number,
        "at": date(revision.at),
        "author": revision.author,
        "reason": cut(&revision.reason, REASON),
        "edits": edits.collect::<Vec<_>>(),
    });
    if let Some(why) = &revision.accepted_by_architect {
        short["accepted_by"] = json!("architect, because the user left the decision to it");
        short["why_accepted"] = json!(cut(why, REASON));
    }
    if !revision.causes.is_empty() {
        let causes = revision.causes.iter().map(|cause| {
            json!({
                "kind": cause.kind,
                "number": cause.number,
                "tasks": cause.tasks,
                "text": cut(&cause.text, TEXT),
            })
        });
        short["because_of"] = causes.collect();
    }
    short
}

/// Replaces long texts in an edit by their length, and leaves out what it does not set.
fn shorten(value: &mut Value) {
    match value {
        Value::String(text) => *text = cut(text, TEXT),
        Value::Array(values) => values.iter_mut().for_each(shorten),
        Value::Object(fields) => {
            // Without a value, these say something: the end of the order, and the default model.
            fields.retain(|name, value| !value.is_null() || name == "before" || name == "model");
            for (name, value) in fields {
                match (name.as_str(), &*value) {
                    ("description" | "specification" | "goal", Value::String(text))
                        if text.chars().count() > TEXT =>
                    {
                        *value = json!(length(text));
                    }
                    ("paths", Value::Array(paths)) => {
                        *value = json!(format!("({} paths)", paths.len()));
                    }
                    _ => shorten(value),
                }
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// The beginning of a text, with its whole length if something is missing.
fn cut(text: &str, limit: usize) -> String {
    match text.char_indices().nth(limit) {
        Some((end, _)) => format!("{}\u{2026} {}", &text[..end], length(text)),
        None => text.into(),
    }
}

/// Such as `(4,210 characters)`.
fn length(text: &str) -> String {
    let digits = text.chars().count().to_string();
    let mut number = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            number.push(',');
        }
        number.push(digit);
    }
    format!("({number} characters)")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Change;
    use choreographer_core::graph::{Author, Edit, Reference};
    use std::path::Path;

    struct History {
        _temp: tempfile::TempDir,
        store: Store,
        project: ProjectId,
        base: i64,
    }

    impl History {
        fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let mut store = Store::open(&temp.path().join("test.db")).unwrap();
            let project = store.project_at(Path::new("/project")).unwrap().id;
            Self {
                _temp: temp,
                store,
                project,
                base: 0,
            }
        }

        fn change(&mut self, reason: &str, edits: &[Edit]) {
            let change = Change {
                project: self.project,
                base: self.base,
                edits,
                reason,
                author: Author::User,
                run: None,
                causes: &[],
            };
            self.store.change(&change).unwrap();
            self.base += 1;
        }

        fn read(&self, since: Option<i64>, before: Option<i64>) -> Value {
            let wanted = Wanted {
                since,
                before,
                task: None,
            };
            let answer = read(&self.store, self.project, wanted).unwrap();
            assert!(answer.chars().count() <= ANSWER, "{}", answer.len());
            serde_json::from_str(&answer).unwrap()
        }

        /// Goes back in parts until nothing is left out.
        fn read_all(&self, since: Option<i64>) -> Vec<i64> {
            let mut all = Vec::new();
            loop {
                let answer = self.read(since, all.last().copied());
                all.extend(numbers(&answer));
                let Some(more) = answer["more"].as_str() else {
                    return all;
                };
                let last = all.last().unwrap();
                assert!(more.contains(&format!("before: {last},")), "{more}");
            }
        }
    }

    fn numbers(answer: &Value) -> Vec<i64> {
        let revisions = answer["revisions"].as_array().unwrap().iter();
        revisions.map(|r| r["revision"].as_i64().unwrap()).collect()
    }

    fn add(key: &str, description: &str) -> Edit {
        Edit::AddTask {
            key: key.into(),
            milestone: None,
            title: format!("Title of {key}"),
            description: description.into(),
            depends_on: Vec::new(),
        }
    }

    fn back(from: i64, to: i64) -> Vec<i64> {
        (to..=from).rev().collect()
    }

    #[test]
    fn a_long_history_is_read_in_parts() {
        let mut history = History::new();
        for _ in 0..50 {
            history.change("because", &[add("a", "")]);
        }
        assert_eq!(numbers(&history.read(None, None)), back(50, 31));
        assert_eq!(history.read_all(None), back(50, 1));
        assert_eq!(history.read_all(Some(20)), back(50, 21));

        let answer = history.read(Some(30), None);
        assert_eq!(numbers(&answer), back(50, 31));
        assert!(answer["more"].is_null(), "exactly all fit");
        assert_eq!(numbers(&history.read(Some(47), Some(50))), [49, 48]);
        assert!(numbers(&history.read(Some(50), None)).is_empty());
    }

    #[test]
    fn long_texts_are_left_out() {
        let mut history = History::new();
        history.change("because", &[add("a", &"x".repeat(1_234))]);
        let task = Reference::Id(1);
        let specify = Edit::SetSpecification {
            task: task.clone(),
            specification: "\u{e4}".repeat(4_210),
            paths: vec!["src".into()],
            agent_review: true,
            model: None,
            approach_first: None,
        };
        let hold = Edit::HoldTask {
            task: task.clone(),
            reason: "later".into(),
        };
        let to_the_end = Edit::MoveTask { task, before: None };
        history.change("because", &[specify, hold, to_the_end]);

        let answer = history.read(None, None);
        let expected = json!([
            { "edit": "set_specification", "task": 1, "specification": "(4,210 characters)",
              "paths": "(1 paths)", "agent_review": true },
            { "edit": "hold_task", "task": 1, "reason": "later" },
            { "edit": "move_task", "task": 1, "before": null },
        ]);
        assert_eq!(answer["revisions"][0]["edits"], expected);
        let added = &answer["revisions"][1]["edits"][0];
        assert_eq!(added["title"], "Title of a");
        assert_eq!(added["description"], "(1,234 characters)");
    }

    #[test]
    fn the_limit_holds_for_long_reasons_and_many_edits() {
        let mut history = History::new();
        for _ in 0..15 {
            // Each of these characters needs more space in JSON.
            history.change(&"\u{1}".repeat(30_000), &[add("a", "")]);
        }
        let edits: Vec<_> = (0..400).map(|key| add(&key.to_string(), "")).collect();
        history.change("many", &edits);
        history.change("because", &[add("a", "")]);

        assert_eq!(history.read_all(None), back(17, 1));
        let many = &history.read(None, Some(17))["revisions"][0];
        let kept = many["edits"].as_array().unwrap().len();
        assert!(kept > 50, "{kept}");
        let left_out = many["left_out"].as_str().unwrap();
        let expected = format!("{} more edits. read_plan with revision: 16", 400 - kept);
        assert!(left_out.starts_with(&expected), "{left_out}");
    }
}
