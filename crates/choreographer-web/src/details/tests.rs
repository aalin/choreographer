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
        "decision": "Use it",
        "suggestions": [{ "title": "README: tests", "details": "Say how" }],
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
    let is_empty = working.summary.is_empty() && working.decision.is_empty();
    assert!(is_empty, "it is from before");
    assert!(working.suggestions.is_empty(), "they belong to the summary");

    let done = details(1, "running").unwrap();
    assert_eq!(done.summary, text("It is there"));
    assert_eq!(done.decision, text("Use it"));
    assert_eq!(done.suggestions[0].title, "README: tests");
    assert_eq!(done.suggestions[0].details, text("Say how"));
    assert!(done.steps.is_empty() && done.needed_by.is_empty());
    assert!(!done.is_running && !done.has_failed);
    let failed = details(2, "failed").unwrap();
    assert!(failed.has_failed && failed.summary == text("It is there"));
    assert_eq!(details(4, "running"), None);
}

#[test]
fn merged_work_names_the_agent_that_approved_it() {
    let mut merged = work(11, "done");
    merged.work_decisions = serde_json::from_value(json!([
        { "by": { "who": "connected", "name": "Codex" }, "at": 5, "commit": "a",
            "is_approved": false, "changes": "Test it", "reason": "It can break" },
        { "by": { "who": "connected", "name": "" }, "at": 6, "commit": "b",
            "is_approved": true, "changes": "", "reason": "It works" },
    ]))
    .unwrap();
    let plan = plan();
    let known = Known {
        project: None,
        plan: &plan,
        assignments: &[merged],
    };
    let reviewed = task(known, TaskId(1)).unwrap().reviewed;
    let words: Vec<_> = reviewed.iter().map(|one| &*one.words).collect();
    let expected = [
        "Sent back by Codex, a connected agent",
        "Approved by a connected agent",
    ];
    assert_eq!(words, expected);
    assert_eq!(reviewed[0].changes, text("Test it"));
    assert!(reviewed[1].changes.is_empty());
    assert_eq!(
        (reviewed[1].at, &reviewed[1].reason),
        (6, &text("It works"))
    );
}
