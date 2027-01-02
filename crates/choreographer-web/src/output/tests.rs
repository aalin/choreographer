use super::*;
use serde_json::{Value, json};

const PROJECT: &str = "/code/shop";

fn log(all: impl IntoIterator<Item = Value>) -> Vec<activity::Entry> {
    let entries = all.into_iter().enumerate().map(|(number, what)| {
        let entry = json!({ "id": { "run": 7, "number": number }, "what": what });
        serde_json::from_value(entry).unwrap()
    });
    entries.collect()
}

fn call(state: &str, more: Value) -> Value {
    let mut call = json!({ "type": "call", "name": "Bash", "target": "./test\nmore" });
    call["state"] = json!(state);
    let fields = more.as_object().unwrap().clone();
    call.as_object_mut().unwrap().extend(fields);
    call
}

/// The entries, those that changed, and the first one.
fn read(answer: ToPage) -> (Vec<Entry>, Vec<Entry>, Option<String>) {
    match answer {
        ToPage::Output {
            entries,
            changed,
            first,
        } => (entries, changed, first),
        other => panic!("{other:?}"),
    }
}

fn open(log: &[activity::Entry], number: usize) -> (Option<Whole>, Option<u32>) {
    match whole(log, &format!("7 {number}"), Path::new(PROJECT)) {
        ToPage::Entry { whole, version } => (whole.map(|whole| *whole), version),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_output_is_short_and_ends_with_the_newest() {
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
        call("running", json!({ "target": "./test" })),
    ]);
    let (entries, ..) = read(newest(&log(all), &[], Path::new(PROJECT)));
    assert_eq!(entries.len(), ENTRIES);
    assert_eq!(entries[ENTRIES - 1].id, "7 24");
    let shown = entries[ENTRIES - 5..].iter().map(|entry| {
        let more = if entry.version.is_some() {
            ", more"
        } else {
            ""
        };
        match &entry.said {
            Said::Text { text } => format!("{} block{more}", text.len()),
            Said::Line {
                words,
                result,
                state,
                images,
            } => format!(
                "{words}, {result:?}, {:?}{}{more}",
                state.unwrap(),
                images.concat()
            ),
        }
    });
    let expected = [
        "1 block",
        "runs ./test, Some(\"Read 12 lines\"), Workeda.png, more",
        "runs ./test, Some(\"+3 \u{2212}1\"), Worked, more",
        "runs ./test, Some(\"2 failed\"), Failed, more",
        "Running ./test, None, Running",
    ];
    assert_eq!(shown.collect::<Vec<_>>(), expected);
}

#[test]
fn a_long_output_is_only_sent_in_parts() {
    let long = "x".repeat(900);
    let output = json!({ "output": { "start": vec![&long; 100], "end": [] } });
    let mut all = vec![call("running", json!({}))];
    all.extend(vec![call("worked", output); 200]);
    let log = log(all);
    let running = ["7 0", "7 200", "8 1", "?"].map(str::to_owned);
    let project = Path::new(PROJECT);
    let answer = newest(&log, &running, project);
    let size = serde_json::to_string(&answer).unwrap().len();
    assert!(size < 10_000, "{size}");
    let (entries, changed, first) = read(answer);
    assert_eq!((&*entries[0].id, entries.len()), ("7 181", ENTRIES));
    let changed: Vec<_> = changed.iter().map(|entry| &*entry.id).collect();
    assert_eq!((changed, first.as_deref()), (vec!["7 0"], Some("7 0")));

    let (entries, ..) = read(older(&log, "7 181", project));
    assert_eq!(
        (&*entries[0].id, &*entries[OLDER - 1].id),
        ("7 131", "7 180")
    );
    assert_eq!(read(older(&log, "7 3", project)).0.len(), 3);
    assert!(read(older(&log, "7 0", project)).0.is_empty());
}

#[test]
fn a_wait_that_ended_has_its_time_when_it_is_not_new_any_more() {
    let mut all = vec![json!({ "type": "note", "text": "Waits" })];
    all.extend(vec![call("worked", json!({})); ENTRIES]);
    let mut log = log(all);
    log[0].took = Some(134_000);
    let (_, changed, _) = read(newest(&log, &["7 0".into()], Path::new(PROJECT)));
    assert_eq!((changed[0].since, changed[0].took), (None, Some(134_000)));

    // Its time is no reason to read all of a call again.
    let version = open(&log, 1).1;
    log[1].took = Some(5_000);
    assert!(version.is_some() && open(&log, 1).1 == version);
}

#[test]
fn an_opened_entry_is_complete_and_says_what_is_missing() {
    let changes = json!([{ "path": "/code/shop/a.rs", "kind": "changed", "added": 9, "removed": 1,
        "lines": [{ "removed": [3, "let a = 1;"] }, { "left_out": 8 }, { "added": [12, "let b = 1;"] }] }]);
    let steps =
        json!([{ "text": "Read", "state": "done" }, { "text": "Write", "state": "current" }]);
    let message = "word ".repeat(TEXT);
    let mut all = vec![
        call(
            "worked",
            json!({ "output": { "start": ["one", "t\u{202e}wo"], "left_out": 34, "end": ["last"] } }),
        ),
        call(
            "worked",
            json!({ "target": "/code/shop/a.rs", "changes": changes, "more_changes": 2, "maybe_others": true }),
        ),
        call("worked", json!({ "steps": steps })),
        json!({ "type": "message", "text": message }),
        json!({ "type": "ended", "error": "It broke\nbadly", "denied": ["Bash: git push"] }),
    ];
    let log = log(all.clone());
    let calls = [0, 1, 2].map(|number| match open(&log, number) {
        (Some(Whole::Call(call)), Some(_)) => *call,
        other => panic!("{other:?}"),
    });
    let [command, edit, progress] = &calls;
    assert_eq!(command.target.as_deref(), Some("./test\nmore"));
    let output = (&*command.start, command.left_out, &*command.end);
    assert_eq!(output, ("one\nt<U+202E>wo", 34, "last"));

    assert_eq!((&edit.target, edit.more_files), (&None, 2));
    assert!(edit.maybe_others);
    let file = &edit.files[0];
    assert_eq!((&*file.name, file.added, file.removed), ("a.rs", 9, 1));
    let lines = file.lines.iter();
    let lines: Vec<_> = lines
        .map(|line| (line.kind, line.number, &*line.text))
        .collect();
    let missing = "\u{2026} 8 lines are only in the files of the run";
    let expected = [
        (LineKind::Removed, Some(3), "let a = 1;"),
        (LineKind::Note, None, missing),
        (LineKind::Added, Some(12), "let b = 1;"),
    ];
    assert_eq!(lines, expected);
    assert!(file.lines[0].looks.is_some(), "it has colors");
    assert_eq!(progress.steps[1].state, StepPlace::Now);

    let text = markdown::parse(&message);
    assert_eq!(open(&log, 3).0, Some(Whole::Text { text }));
    let ended = Whole::Ended {
        error: Some("It broke\nbadly".into()),
        denied: vec!["Bash: git push".into()],
    };
    assert_eq!(open(&log, 4).0, Some(ended));
    assert_eq!(open(&log, 5), (None, None));

    // Only what has changed is read again.
    all[0]["output"]["end"] = json!(["newer"]);
    let newer = self::log(all);
    assert_ne!(open(&newer, 0).1, open(&log, 0).1);
    assert_eq!(open(&newer, 1).1, open(&log, 1).1);
}
