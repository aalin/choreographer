use super::*;
use serde_json::{Value, json};

fn project(state: &str, planning: bool) -> Value {
    let usage = json!({ "micro_usd": 0, "is_minimum": false });
    json!({
        "id": 3, "path": "/code/shop", "state": state, "clients": 1, "runs": 0, "max_workers": 4,
        "planning": planning, "usage": { "total": usage, "planner": usage }, "problem": null,
        "mistakes": [], "untrusted": [],
    })
}

fn message(id: i64, speaker: &str, text: &str) -> Value {
    json!({ "id": id, "speaker": speaker, "text": text, "at": id })
}

fn kept(chat: &[Value], text: &str) -> Kept {
    let opened = json!({
        "project": project("active", true), "assignments": [], "history": [],
        "plan": choreographer_core::protocol::Plan::default(), "chat": chat, "planner_read": 1,
        "questions": [], "planner_activity": null, "planner_text": text,
        "planner_now": { "running": null, "since": 1 }, "limits": {},
        "settings": {
            "notifications": false, "animations": false, "models": [], "approach_first": "never",
        },
    });
    Kept::new(&mut serde_json::from_value(opened).unwrap())
}

fn apply(kept: &mut Kept, event: Value) -> bool {
    kept.apply(&serde_json::from_value(event).unwrap())
}

fn grow(kept: &mut Kept, from: usize, text: &str) -> bool {
    apply(
        kept,
        json!({ "event": "planner_text", "from": from, "text": text }),
    )
}

/// The IDs of the messages that a page gets, whether these are all, and what grows.
fn sent(now: &Chat, last: Option<&Chat>) -> (Vec<i64>, bool, Writing) {
    match now.new_since(last) {
        ToPage::Conversation {
            messages,
            is_all,
            writing,
            ..
        } => {
            let messages = messages.iter().map(|message| message.id).collect();
            (messages, is_all, writing)
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_text_grows_until_its_message_takes_its_place() {
    let mut kept = kept(&[message(1, "user", "Hello")], "Gr\u{fc}\u{df}e");
    assert!(grow(&mut kept, 4, "n \u{1f600}"));
    // This is inside of a character.
    assert!(!grow(&mut kept, 3, "x"));
    assert!(grow(&mut kept, 10, "\n\nOne"));
    let before = kept.shown().unwrap();
    assert_eq!(before.writing, "Gr\u{fc}n \u{1f600}\n\nOne");
    assert_eq!(before.does, None);

    assert!(grow(&mut kept, 12, "One two"));
    let now = kept.shown().unwrap();
    assert!(now.differs_only_in_text(&before));
    // Neither the messages nor the finished paragraph.
    let (messages, is_all, writing) = sent(&now, Some(&before));
    assert_eq!((messages, is_all, writing.keep), (vec![], false, 1));
    assert_eq!(writing.blocks, markdown::parse("One two"));

    let event = json!({ "event": "chat", "message": message(2, "planner", "Gr\u{fc}n") });
    assert!(apply(&mut kept, event));
    let after = kept.shown().unwrap();
    let nothing = Writing {
        keep: 0,
        blocks: Vec::new(),
    };
    assert_eq!(sent(&after, Some(&now)), (vec![2], false, nothing.clone()));
    assert_eq!(sent(&after, None), (vec![1, 2], true, nothing));

    let project = project("stopped", false);
    let event = json!({ "event": "project_changed", "project": project });
    assert!(apply(&mut kept, event));
    assert_eq!(kept.shown(), None);
}

#[test]
fn an_answer_says_what_it_is_about_unless_that_is_clear() {
    let mut question = message(1, "planner", "Which color?");
    question["asks"] = json!([{ "question": "**Which** color?" }]);
    let mut answer = message(4, "user", "Blue");
    answer["closes"] = json!(1);
    let merged = message(2, "event", "Task 7 (Pay) is merged\n\nThe report");
    let about = |chat: &[Value]| kept(chat, "").messages.last().unwrap().answers.clone();
    let mut chat = vec![question, merged, answer];
    assert_eq!(about(&chat), None);
    chat.insert(2, message(3, "planner", "And something else"));
    assert_eq!(about(&chat).as_deref(), Some("Which color?"));

    let report = &kept(&chat, "").messages[1];
    let symbol = "\u{2713}".into();
    assert_eq!(report.from, Author::Report { symbol });
    let line = "Task 7 (Pay) is merged";
    assert_eq!(report.text, markdown::plain(line.into()));
}
