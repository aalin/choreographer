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
    Kept::new(&mut serde_json::from_value(opened).unwrap(), Vec::new())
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
            (messages, is_all, *writing)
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
    let icon = Some(Icon::Done);
    assert_eq!(report.from, Author::Report { icon });
    let line = "Task 7 (Pay) is merged";
    assert_eq!(report.text, markdown::plain(line.into()));
}

#[test]
fn a_page_gets_each_image_that_the_planner_opened_once() {
    let chat: Vec<_> = (1..=200).map(|id| message(id, "user", "Look")).collect();
    let mut kept = kept(&chat, "");
    let saw = |kept: &mut Kept, number: u32, after: i64| {
        let entry = json!({ "run": 7, "number": number });
        let image = json!({ "file": "a.png", "entry": entry, "at": 1, "after": after });
        apply(kept, json!({ "event": "planner_saw", "image": image }))
    };
    let seen = |now: &Chat, last: Option<&Chat>| match now.new_since(last) {
        ToPage::Conversation { seen, .. } => seen.iter().map(|one| one.after).collect::<Vec<_>>(),
        other => panic!("{other:?}"),
    };
    assert!(saw(&mut kept, 1, 1));
    let before = kept.shown().unwrap();
    // It was in the list and in an event.
    assert!(!saw(&mut kept, 1, 1));
    assert!(saw(&mut kept, 2, 200));
    let now = kept.shown().unwrap();
    assert!(!now.differs_only_in_text(&before));
    assert_eq!(seen(&now, Some(&before)), [200]);
    assert_eq!(seen(&now, None), [1, 200]);
    // The oldest message goes, and its image with it.
    let event = json!({ "event": "chat", "message": message(201, "planner", "Yes") });
    assert!(apply(&mut kept, event));
    assert_eq!(seen(&kept.shown().unwrap(), None), [200]);
}

#[test]
fn the_page_knows_whether_the_planner_can_start_fresh() {
    let mut kept = kept(&[message(1, "user", "Hello")], "One");
    let before = kept.shown().unwrap();
    assert_eq!(before.session, None);

    let mut change = |fresh_start: Value| {
        let mut project = project("active", true);
        project["planner_session"] = json!({ "size": 50_000, "fresh_start": fresh_start });
        let event = json!({ "event": "project_changed", "project": project });
        assert!(apply(&mut kept, event));
        kept.shown().unwrap()
    };
    let goes_on = change(Value::Null);
    let Some(SessionState::GoesOn { question }) = &goes_on.session else {
        panic!("{:?}", goes_on.session);
    };
    assert!(question.contains("50k tokens"), "{question}");
    // It must not wait like the text that grows.
    assert!(!goes_on.differs_only_in_text(&before));

    let waits = change(json!("waits"));
    let words = fresh::WAITS.into();
    let expected = Some(SessionState::Waits { words });
    match waits.new_since(Some(&goes_on)) {
        ToPage::Conversation { session, .. } => assert_eq!(session.as_deref(), expected.as_ref()),
        other => panic!("{other:?}"),
    }
    let runs = change(json!("runs"));
    assert_eq!(runs.session, Some(SessionState::StartsFresh {}));
}

#[test]
fn a_question_to_the_architect_waits_until_its_answer() {
    let mut kept = kept(&[message(1, "user", "Ask it")], "I ask");
    let before = kept.shown().unwrap();
    let mut question = message(2, "planner", "Rails first?");
    question["for_architect"] = json!(true);
    let asked = |kept: &mut Kept, since: Value| {
        let mut project = project("active", true);
        project["architect_since"] = since;
        let event = json!({ "event": "project_changed", "project": project });
        assert!(apply(kept, event));
    };
    let new = |now: &Chat, last: &Chat| match now.new_since(Some(last)) {
        ToPage::Conversation {
            messages,
            architect_since,
            ..
        } => (messages, architect_since),
        other => panic!("{other:?}"),
    };
    asked(&mut kept, json!(70));
    let waits = kept.shown().unwrap();
    // It must not wait like the text that grows.
    assert!(!waits.differs_only_in_text(&before));
    assert!(apply(
        &mut kept,
        json!({ "event": "chat", "message": question })
    ));
    let now = kept.shown().unwrap();
    let (messages, since) = new(&now, &before);
    assert_eq!(since, Some(70));
    assert!(messages[0].for_architect && messages[0].answers.is_none());
    assert_eq!(messages[0].text, markdown::parse("Rails first?"));
    // The planner goes on to write.
    assert_eq!(now.writing, "I ask");

    asked(&mut kept, Value::Null);
    let answer = message(3, "architect", "Stations **first**.\n\nThen rails.");
    assert!(apply(
        &mut kept,
        json!({ "event": "chat", "message": answer })
    ));
    let (messages, since) = new(&kept.shown().unwrap(), &now);
    assert_eq!((messages.len(), since), (1, None));
    assert_eq!(messages[0].from, Author::Architect {});
    assert_eq!(
        messages[0].text,
        markdown::parse("Stations **first**.\n\nThen rails.")
    );
}

#[test]
fn what_the_architect_decided_is_sent_with_its_reason_and_other_reports_in_one_line() {
    let decided = "The architect accepted proposal 3, because the user left the decision to it. \
                   The graph is now at revision 4.\n\nIts reason: It is **small**";
    let other = format!("The user accepted proposal 3.\n\n{decided}");
    let kept = kept(
        &[message(1, "event", decided), message(2, "event", &other)],
        "",
    );
    let texts = kept.messages.iter().map(|one| one.text.clone());
    let expected = [
        markdown::parse(decided),
        markdown::plain("The user accepted proposal 3.".into()),
    ];
    assert_eq!(texts.collect::<Vec<_>>(), expected);
}
