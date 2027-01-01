use super::*;
use serde_json::{Value, json};

fn work(more: &Value) -> Assignment {
    let mut work = json!({
        "id": 14, "title": "Pay", "state": "queued", "outcome": null, "summary": null,
        "problem": null, "question": null, "usage": { "micro_usd": 0, "is_minimum": false },
        "runs": [], "group": [], "progress": { "steps": [], "done": 0, "notes": [] },
    });
    let more = more.as_object().unwrap().clone();
    work.as_object_mut().unwrap().extend(more);
    serde_json::from_value(work).unwrap()
}

#[test]
fn a_connected_agent_is_only_named_where_it_decided() {
    let approach = |by: Option<Value>, state: &str| {
        let mut approach = json!({
            "text": "I do this", "version": 2, "state": state, "answers": "", "parts": [],
            "comment": "", "at": 0,
        });
        if let Some(by) = by {
            approach["settled_by"] = by;
        }
        decided(&work(&json!({ "approach": approach }))).map(|one| one.words)
    };
    let codex = || Some(json!({ "who": "connected", "name": "Codex" }));
    let unnamed = || Some(json!({ "who": "connected", "name": "" }));
    assert_eq!(
        approach(codex(), "approved").unwrap(),
        "Codex, a connected agent, approved this approach."
    );
    assert_eq!(
        approach(unnamed(), "commented").unwrap(),
        "A connected agent commented on this version. The worker writes a new one."
    );
    assert_eq!(approach(Some(json!({ "who": "user" })), "approved"), None);
    assert_eq!(approach(None, "approved"), None);

    let answered = json!([{
        "by": unnamed(), "at": 5, "question": "Which?", "answer": "Fast", "reason": "Now",
    }]);
    let answers = answers(&work(&json!({ "answered": answered })));
    assert_eq!(answers[0].words, "Answered by a connected agent");
    assert_eq!(answers[0].answer, markdown::parse("Fast"));
}

#[test]
fn a_review_has_what_is_recommended_about_its_version_and_why_it_was_sent_back() {
    let advice = |commit: &str, is_current: bool| {
        json!({
            "commit": commit, "is_current": is_current, "agent": "Codex", "at": 1,
            "decision": "request_changes", "changes": "Add a test", "reason": "It broke before",
        })
    };
    let decision = |is_approved: bool, changes: &str| {
        json!({
            "by": { "who": "connected", "name": "Codex" }, "at": 5, "commit": "a",
            "is_approved": is_approved, "changes": changes, "reason": "Why",
        })
    };
    let long = "long ".repeat(100);
    let work = work(&json!({
        "work_advice": [advice("a", false), advice("b", true)],
        "work_decisions": [
            decision(false, "1"), decision(false, "2"), decision(false, &long),
            decision(true, ""), decision(false, "4"),
        ],
    }));
    let [current] = &about_work(&work)[..] else {
        panic!("only one is current");
    };
    assert_eq!(current.commit, "b");
    let who = "Codex, a connected agent, recommends to request changes";
    assert_eq!(current.advice.who, who);
    assert_eq!(current.advice.what, markdown::parse("Add a test"));

    let before = sent_back(&work);
    let words = "Codex, a connected agent, sent this work back before";
    assert!(before.iter().all(|one| one.words == words));
    let changes: Vec<_> = before.iter().map(|one| one.changes.clone()).collect();
    assert_eq!(changes, ["4", &long, "2"].map(markdown::parse));
    let is_long: Vec<_> = before.iter().map(|one| one.is_long).collect();
    assert_eq!(is_long, [false, true, false]);
}
