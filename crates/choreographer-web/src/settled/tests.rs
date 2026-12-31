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
