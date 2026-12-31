use super::*;
use crate::messages::Inline;
use choreographer_core::protocol::Plan;
use serde_json::{Value, json};

/// 1 is finished, 2 needs it and runs, and 3 waits for both.
fn plan() -> Plan {
    let task = |id: i64, needs: &[i64], specification: Value| {
        json!({
            "id": id, "milestone": 1, "title": format!("Task {id}"), "description": "About it",
            "specification": specification, "depends_on": needs,
        })
    };
    let state = |id: i64, progress: &str, work: Option<i64>| json!({ "task": id, "progress": progress, "readiness": "ready", "assignment": work });
    let mut open = task(3, &[1, 2], json!(null));
    open["images"] = json!([{ "id": 1, "name": "sketch.png", "file": "1.png" }]);
    open["model"] = json!({ "name": "opus", "by": "planner", "reason": "It is hard" });
    serde_json::from_value(json!({
        "revision": 1, "proposals": [],
        "graph": {
            "milestones": [{ "id": 1, "title": "Shop", "goal": "" }],
            "tasks": [task(1, &[], json!("Do it")), task(2, &[1], json!("Do it")), open],
        },
        "states": [
            state(1, "satisfied", Some(11)), state(2, "assigned", Some(12)),
            state(3, "open", None),
        ],
    }))
    .unwrap()
}

fn work(id: i64, state: &str) -> Assignment {
    serde_json::from_value(json!({
        "id": id, "title": "Work", "state": state, "outcome": null, "summary": "It is there",
        "problem": null, "question": null, "usage": { "micro_usd": 0, "is_minimum": false },
        "runs": [], "group": [],
        "progress": { "steps": ["Read", "Write"], "done": 1, "notes": [] },
    }))
    .unwrap()
}

fn text(text: &str) -> Vec<Block> {
    let content = vec![Inline::Text { text: text.into() }];
    vec![Block::Paragraph { content }]
}

fn ids(tasks: &[TaskId]) -> Vec<i64> {
    tasks.iter().map(|task| task.0).collect()
}

#[test]
fn a_task_says_what_it_is_about_and_how_its_work_goes() {
    let plan = plan();
    let details = |id: i64, state: &str| {
        let assignments = [work(11, "done"), work(12, state)];
        let known = Known {
            project: None,
            plan: &plan,
            assignments: &assignments,
        };
        task(known, TaskId(id))
    };
    let open = details(3, "running").unwrap();
    assert_eq!(open.milestone.as_deref(), Some("Shop"));
    assert_eq!(ids(&open.waits_for), [2], "1 is done");
    assert_eq!((open.work, open.is_running), (None, false));
    assert_eq!(open.description, text("About it"));
    assert_eq!(open.images, ["sketch.png"]);
    let model = "opus, chosen by the planner: It is hard";
    assert_eq!(open.model.as_deref(), Some(model));
    assert!(open.specification.is_empty() && open.summary.is_empty());

    let working = details(2, "running").unwrap();
    assert!(working.is_running && working.waits_for.is_empty());
    assert_eq!(ids(&working.needed_by), [3]);
    assert_eq!((working.steps.len(), working.steps_done), (2, 1));
    assert_eq!(working.specification, text("Do it"));
    assert!(working.summary.is_empty(), "it is from before");

    let done = details(1, "running").unwrap();
    assert_eq!(done.summary, text("It is there"));
    assert!(done.steps.is_empty() && done.needed_by.is_empty());
    assert!(!done.is_running && !done.has_failed);
    let failed = details(2, "failed").unwrap();
    assert!(failed.has_failed && failed.summary == text("It is there"));
    assert_eq!(details(4, "running"), None);
}

#[test]
fn the_output_is_short_and_ends_with_the_newest() {
    let call = |state: &str, more: Value| {
        let mut call = json!({ "type": "call", "name": "Bash", "target": "./test\nmore" });
        call["state"] = json!(state);
        let fields = more.as_object().unwrap().clone();
        call.as_object_mut().unwrap().extend(fields);
        call
    };
    let changes = json!([{ "path": "a.rs", "kind": "changed", "added": 3, "removed": 1,
        "lines": [] }]);
    let mut all = vec![json!({ "type": "note", "text": "old" }); ENTRIES];
    all.extend([
        json!({ "type": "message", "text": "I **look**" }),
        call(
            "worked",
            json!({ "summary": "Read 12 lines", "images": ["a.png"] }),
        ),
        call("worked", json!({ "changes": changes })),
        call(
            "failed",
            json!({ "output": { "start": ["a"], "end": ["2 failed", ""] } }),
        ),
        call("running", json!({})),
    ]);
    let entries = all.into_iter().enumerate().map(|(number, what)| {
        let entry = json!({ "id": { "run": 7, "number": number }, "what": what });
        serde_json::from_value(entry).unwrap()
    });
    let entries: Vec<activity::Entry> = entries.collect();
    let ToPage::Output { entries } = output(&entries, Path::new("/code/shop")) else {
        panic!("no output");
    };
    assert_eq!(entries.len(), ENTRIES);
    assert_eq!(entries[ENTRIES - 1].id, "7 24");
    let shown = entries[ENTRIES - 5..]
        .iter()
        .map(|entry| match &entry.said {
            Said::Text { text } => format!("{} block", text.len()),
            Said::Line {
                words,
                result,
                state,
                images,
            } => format!(
                "{words}, {result:?}, {:?}{}",
                state.unwrap(),
                images.concat()
            ),
        });
    let expected = [
        "1 block",
        "runs ./test, Some(\"Read 12 lines\"), Workeda.png",
        "runs ./test, Some(\"+3 \u{2212}1\"), Worked",
        "runs ./test, Some(\"2 failed\"), Failed",
        "Running ./test, None, Running",
    ];
    assert_eq!(shown.collect::<Vec<_>>(), expected);
}
