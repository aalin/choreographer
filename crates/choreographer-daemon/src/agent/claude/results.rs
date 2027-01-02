//! What the tools of Claude Code were used on, and what came out. The model reads the content of a
//! result. Next to it is mostly `tool_use_result`, which says more. All of it can be missing.

use crate::agent::calls::{self, add_changes, change};
use crate::agent::{OUR_TOOLS, target};
use crate::text;
use choreographer_core::activity::{
    Call, CallState, ChangeKind, DiffLine, FileChange, Output, Step, StepState,
};
use serde_json::Value;

/// A call that has just begun.
pub fn call(name: &str, input: &Value) -> Call {
    let short = name.rsplit("__").next().unwrap_or(name);
    let mut target = target(input).unwrap_or_default().to_owned();
    if let ("Grep" | "Glob", Some(path)) = (name, input["path"].as_str()) {
        target += &format!(" in {path}");
    }
    let mut call = Call::new(text::target(short), text::target(&target));
    match short {
        "report_progress" => {
            call.steps = progress(input);
            call.target.clear();
            call.output = text::output(input["note"].as_str().unwrap_or_default());
        }
        "report_finding" => {
            call.output = text::output(input["details"].as_str().unwrap_or_default());
        }
        "TodoWrite" => call.steps = todos(input),
        _ => {}
    }
    call
}

fn progress(input: &Value) -> Vec<Step> {
    let done = input["done"].as_u64().unwrap_or(0) as usize;
    let steps = input["steps"].as_array().into_iter().flatten();
    let steps = steps.filter_map(Value::as_str).enumerate();
    let steps = steps.map(|(index, text)| Step {
        text: text::target(text),
        state: match index.cmp(&done) {
            std::cmp::Ordering::Less => StepState::Done,
            std::cmp::Ordering::Equal => StepState::Current,
            std::cmp::Ordering::Greater => StepState::Open,
        },
    });
    steps.collect()
}

fn todos(input: &Value) -> Vec<Step> {
    let todos = input["todos"].as_array().into_iter().flatten();
    let todos = todos.filter_map(|todo| {
        Some(Step {
            text: text::target(todo["content"].as_str()?),
            state: match todo["status"].as_str() {
                Some("completed") => StepState::Done,
                Some("in_progress") => StepState::Current,
                _ => StepState::Open,
            },
        })
    });
    todos.collect()
}

/// Adds the result to its call. `block` is the one that the model reads, and `extra` is what
/// Claude Code says about it.
pub fn finish(call: &mut Call, input: &Value, block: &Value, extra: &Value) {
    let content = content(&block["content"]);
    if block["is_error"] == true {
        call.state = CallState::Failed;
        let error = content.trim();
        let inner = error.strip_prefix("<tool_use_error>");
        let inner = inner.and_then(|error| error.strip_suffix("</tool_use_error>"));
        call.output = text::output(inner.unwrap_or(error));
        return;
    }
    let count = |key: &str| extra[key].as_u64();
    let lines = || content.lines().filter(|line| !line.is_empty()).count() as u64;
    match call.name.as_str() {
        // They only confirm what the call says.
        name if OUR_TOOLS.contains(&name) => {}
        "TodoWrite" => {}
        "Read" => {
            let file = &extra["file"];
            let has_image = || {
                let mut blocks = block["content"].as_array().into_iter().flatten();
                blocks.any(|block| block["type"] == "image")
            };
            call.summary = Some(match file["numLines"].as_u64() {
                Some(lines) => counted("Read", lines, "line"),
                None if extra["type"] == "image" || has_image() => "Read an image".into(),
                None if extra["type"].is_string() && extra["type"] != "text" => "Read it".into(),
                None => counted("Read", content.lines().count() as u64, "line"),
            });
        }
        "Grep" => {
            let is_content = extra["mode"] == "content" || input["output_mode"] == "content";
            call.summary = Some(match (count("numMatches"), count("numFiles")) {
                (Some(matches), _) => counted("Found", matches, "match"),
                (_, Some(files)) if !is_content => counted("Found", files, "file"),
                _ => counted("Found", count("numLines").unwrap_or_else(lines), "line"),
            });
            call.output = text::output(&content);
        }
        "Glob" => {
            let files = count("numFiles").unwrap_or_else(lines);
            call.summary = Some(counted("Found", files, "file"));
            call.output = text::output(&content);
        }
        "Edit" | "MultiEdit" | "Write" => match edited(input, extra) {
            Some(change) => add_changes(call, [change].into_iter()),
            None => call.output = text::output(&content),
        },
        "Bash" => {
            let texts = ["stdout", "stderr"].map(|key| extra[key].as_str().unwrap_or_default());
            let texts = texts.map(|text| text.trim_end_matches('\n'));
            let texts: Vec<_> = texts.into_iter().filter(|t| !t.trim().is_empty()).collect();
            // Without them, the content says that the command goes on in the background, for
            // example.
            call.output = text::output(&match texts.as_slice() {
                [] if extra["isImage"] == true => "The output is an image".into(),
                [] => content,
                texts => texts.join("\n"),
            });
            let diff = &extra["bashEditDiff"];
            let files = diff["files"].as_array().into_iter().flatten();
            add_changes(call, files.filter_map(changed));
            call.more_changes += diff["moreFiles"].as_u64().unwrap_or(0) as usize;
        }
        "WebFetch" => {
            call.output = text::output(extra["result"].as_str().unwrap_or(&content));
        }
        _ => call.output = text::output(&content),
    }
    if call.summary.as_deref() == Some(NOTHING) {
        // The result only says the same.
        call.output = Output::default();
    }
}

const NOTHING: &str = "Found nothing";

/// Such as "Read 1 line".
fn counted(verb: &str, count: u64, what: &str) -> String {
    let plural = match (count, what) {
        (1, _) => "",
        (_, "match") => "es",
        _ => "s",
    };
    match count {
        0 if verb == "Found" => NOTHING.into(),
        _ => format!("{verb} {count} {what}{plural}"),
    }
}

/// The text of a result, which is a text or a list of blocks.
fn content(content: &Value) -> String {
    let blocks = content.as_array().into_iter().flatten();
    let blocks = blocks.filter_map(|block| match block["type"].as_str()? {
        "text" => block["text"].as_str(),
        "image" => Some("[image]"),
        "tool_reference" => block["tool_name"].as_str(),
        _ => None,
    });
    match content.as_str() {
        Some(text) => text.to_owned(),
        None => blocks.collect::<Vec<_>>().join("\n"),
    }
}

/// What an editing tool did. Nothing if neither the call nor the result says it.
fn edited(input: &Value, extra: &Value) -> Option<FileChange> {
    let path = extra["filePath"].as_str().or(input["file_path"].as_str())?;
    let hunks = hunks(&extra["structuredPatch"]);
    if !hunks.is_empty() {
        return Some(change(path, ChangeKind::Changed, hunks));
    }
    // A new file has no patch, and neither has the edit of a subagent. Then the call says what
    // changed, but not where.
    let text = |value: &Value, line: fn(Option<u32>, String) -> DiffLine| -> Vec<DiffLine> {
        let lines = value.as_str().unwrap_or_default().lines();
        lines.map(|text| line(None, text.to_owned())).collect()
    };
    if let Some(content) = input["content"].as_str().or(extra["content"].as_str()) {
        let kind = match extra["type"].as_str() {
            Some("create") => ChangeKind::Added,
            // Nobody says which lines are new.
            _ => return Some(change(path, ChangeKind::Changed, Vec::new())),
        };
        return Some(change(path, kind, text(&content.into(), DiffLine::Added)));
    }
    let edits = input["edits"].as_array().into_iter().flatten();
    let edits = std::iter::once(input).chain(edits);
    let mut lines = Vec::new();
    for edit in edits {
        let mut next = text(&edit["old_string"], DiffLine::Removed);
        next.extend(text(&edit["new_string"], DiffLine::Added));
        if !lines.is_empty() && !next.is_empty() {
            lines.push(DiffLine::Gap);
        }
        lines.extend(next);
    }
    Some(change(path, ChangeKind::Changed, lines))
}

/// A file that a command changed.
fn changed(file: &Value) -> Option<FileChange> {
    let kind = if file["created"] == true {
        ChangeKind::Added
    } else if file["deleted"] == true {
        ChangeKind::Deleted
    } else {
        ChangeKind::Changed
    };
    let path = file["filePath"].as_str()?;
    Some(change(path, kind, hunks(&file["hunks"])))
}

/// The lines of a patch with their numbers, if it says where they are.
fn hunks(hunks: &Value) -> Vec<DiffLine> {
    let mut result = Vec::new();
    for hunk in hunks.as_array().into_iter().flatten() {
        let start = |key: &str| hunk[key].as_u64().and_then(|line| u32::try_from(line).ok());
        let lines = hunk["lines"].as_array().into_iter().flatten();
        let lines = lines.filter_map(Value::as_str);
        calls::hunk(&mut result, start("oldStart"), start("newStart"), lines);
    }
    result
}

#[cfg(test)]
mod tests {
    use crate::agent::tests::{call, log, shown};
    use crate::agent::{AgentEvent, Reader, own_line};
    use choreographer_core::activity::*;
    use serde_json::{Value, json};

    fn used(id: &str, name: &str, input: Value) -> String {
        let block = json!({ "type": "tool_use", "id": id, "name": name, "input": input });
        json!({ "type": "assistant", "message": { "content": [block] } }).to_string()
    }

    fn result(id: &str, content: Value, extra: Value) -> String {
        let block = json!({ "type": "tool_result", "tool_use_id": id, "content": content });
        let message = json!({ "content": [block] });
        json!({ "type": "user", "message": message, "tool_use_result": extra }).to_string()
    }

    fn failed(id: &str, content: &str) -> String {
        result(id, content.into(), format!("Error: {content}").into()).replace(
            r#""type":"tool_result""#,
            r#""type":"tool_result","is_error":true"#,
        )
    }

    /// The call after its result.
    fn done(name: &str, input: Value, content: Value, extra: Value) -> Call {
        let lines = [used("a", name, input), result("a", content, extra)];
        call(&lines.join("\n"))
    }

    fn summary(name: &str, content: Value, extra: Value) -> String {
        let call = done(name, json!({ "pattern": "x" }), content, extra);
        call.summary.expect("it has a summary")
    }

    #[test]
    fn a_command_has_its_output() {
        let input = json!({ "command": "cargo test\necho", "description": "Tests" });
        let extra = json!({ "stdout": "\u{1b}[32mok\u{1b}[0m\n", "stderr": "warning" });
        let call = done("Bash", input.clone(), "ok".into(), extra);
        assert_eq!(call.target, "cargo test\necho");
        assert_eq!(call.output.start, ["ok", "warning"]);
        assert_eq!(call.state, CallState::Worked);
        // Without anything else, there is only what the model reads.
        let blocks = json!([{ "type": "text", "text": "a" }, { "type": "text", "text": "b" }]);
        for (content, extra) in [
            (json!("a\nb"), Value::Null),
            (blocks, json!("a")),
            (json!("a\nb"), json!({ "stdout": "", "stderr": null })),
        ] {
            let call = done("Bash", input.clone(), content, extra);
            assert_eq!(call.output.start, ["a", "b"]);
        }
    }

    #[test]
    fn a_failure_has_its_error() {
        let start = used("a", "Bash", json!({ "command": "false" }));
        for (content, error) in [
            ("Exit code 1\nno", vec!["Exit code 1", "no"]),
            (
                "<tool_use_error>Not read yet</tool_use_error>",
                vec!["Not read yet"],
            ),
        ] {
            let call = call(&[start.clone(), failed("a", content)].join("\n"));
            assert_eq!(call.state, CallState::Failed);
            assert_eq!(call.output.start, error);
        }
    }

    #[test]
    fn reading_and_searching_are_counted() {
        let text = |lines: u64| json!({ "type": "text", "file": { "numLines": lines } });
        assert_eq!(summary("Read", "".into(), text(120)), "Read 120 lines");
        assert_eq!(summary("Read", "a\nb".into(), Value::Null), "Read 2 lines");
        assert_eq!(summary("Read", "a".into(), text(1)), "Read 1 line");
        let image = json!([{ "type": "image" }]);
        assert_eq!(summary("Read", image, Value::Null), "Read an image");
        let lines = json!({ "mode": "content", "numFiles": 0, "numLines": 7 });
        assert_eq!(summary("Grep", "".into(), lines), "Found 7 lines");
        let files = json!({ "mode": "files_with_matches", "numFiles": 1 });
        assert_eq!(summary("Grep", "".into(), files), "Found 1 file");
        let matches = json!({ "mode": "count", "numFiles": 2, "numMatches": 9 });
        assert_eq!(summary("Grep", "".into(), matches), "Found 9 matches");
        let files = json!({ "numFiles": 0 });
        assert_eq!(summary("Glob", "".into(), files), "Found nothing");
        assert_eq!(summary("Glob", "a\nb".into(), Value::Null), "Found 2 files");
    }

    const PATCH: &str = r#"[{"oldStart":9,"oldLines":3,"newStart":9,"newLines":3,
        "lines":[" same","-old","+new\u001b[31m","\\ No newline at end of file"]},
        {"oldStart":40,"newStart":41,"lines":["+more"]}]"#;

    fn patched() -> Vec<DiffLine> {
        vec![
            DiffLine::Same(Some(9), "same".into()),
            DiffLine::Removed(Some(10), "old".into()),
            DiffLine::Added(Some(10), "new".into()),
            DiffLine::Gap,
            DiffLine::Added(Some(41), "more".into()),
        ]
    }

    #[test]
    fn an_edit_has_the_lines_of_its_patch() {
        let input = json!({ "file_path": "/w/a.rs", "old_string": "old", "new_string": "new" });
        let patch: Value = serde_json::from_str(PATCH).unwrap();
        let extra = json!({ "filePath": "/w/a.rs", "structuredPatch": patch });
        let call = done("Edit", input.clone(), "Updated".into(), extra);
        let change = &call.changes[0];
        assert_eq!((change.added, change.removed), (2, 1));
        assert_eq!(
            (&*change.path, change.kind),
            ("/w/a.rs", ChangeKind::Changed)
        );
        assert_eq!(change.lines, patched());
        assert!(call.output.is_empty(), "it only says that it worked");
        // Nobody says where it is, so there are no numbers.
        let call = done("Edit", input, "Updated".into(), Value::Null);
        assert_eq!(
            call.changes[0].lines,
            [
                DiffLine::Removed(None, "old".into()),
                DiffLine::Added(None, "new".into())
            ]
        );
    }

    #[test]
    fn a_new_file_has_only_new_lines() {
        let input = json!({ "file_path": "/w/a.rs", "content": "one\ntwo\n" });
        let extra = json!({ "type": "create", "filePath": "/w/a.rs", "structuredPatch": [] });
        let call = done("Write", input.clone(), "Created".into(), extra);
        let change = &call.changes[0];
        assert_eq!((change.kind, change.added), (ChangeKind::Added, 2));
        assert_eq!(change.lines[1], DiffLine::Added(None, "two".into()));
        // It is not known whether the file is new.
        let call = done("Write", input, "Written".into(), Value::Null);
        assert_eq!(call.changes[0].kind, ChangeKind::Changed);
        assert!(call.changes[0].lines.is_empty());
    }

    #[test]
    fn a_command_can_change_files() {
        let patch: Value = serde_json::from_str(PATCH).unwrap();
        let files = json!([
            { "filePath": "a", "hunks": patch },
            { "filePath": "b", "hunks": [], "created": true },
            { "filePath": "c", "deleted": true },
            { "hunks": 3 }
        ]);
        let diff = json!({ "files": files, "moreFiles": 2 });
        let extra = json!({ "stdout": "", "bashEditDiff": diff });
        let call = done("Bash", json!({ "command": "x" }), "".into(), extra);
        let kinds: Vec<_> = call.changes.iter().map(|change| change.kind).collect();
        assert_eq!(
            kinds,
            [ChangeKind::Changed, ChangeKind::Added, ChangeKind::Deleted]
        );
        assert_eq!(call.changes[0].lines, patched());
        assert_eq!(call.more_changes, 2);
    }

    #[test]
    fn a_large_change_is_shortened_and_counted() {
        let content = "line\n".repeat(5000);
        let input = json!({ "file_path": "a", "content": content });
        let call = done("Write", input, "".into(), json!({ "type": "create" }));
        let change = &call.changes[0];
        assert_eq!(change.added, 5000);
        assert!(change.lines.len() < 300);
        assert!(change.lines.contains(&DiffLine::LeftOut(4800)));
    }

    #[test]
    fn lists_of_steps_have_states() {
        let states = |call: &Call| call.steps.iter().map(|s| s.state).collect::<Vec<_>>();
        let expected = [StepState::Done, StepState::Current, StepState::Open];
        let input = json!({ "steps": ["a", "b", "c"], "done": 1, "note": "Half." });
        let name = "mcp__choreographer__report_progress";
        let report = done(name, input, "Noted. Go on.".into(), Value::Null);
        assert_eq!(states(&report), expected);
        assert_eq!(
            report.output.start,
            ["Half."],
            "the answer is for the agent"
        );
        let input = json!({ "kind": "problem", "title": "A bug", "details": "In a.rs" });
        let name = "mcp__choreographer__report_finding";
        let finding = done(name, input, "Noted. Go on.".into(), Value::Null);
        assert_eq!(finding.target, "A bug");
        assert_eq!(finding.output.start, ["In a.rs"]);
        let input = json!({ "todos": [
            { "content": "a", "status": "completed" },
            { "content": "b", "status": "in_progress" },
            { "content": "c" },
            { "status": "completed" }
        ]});
        let todos = done("TodoWrite", input, "ok".into(), Value::Null);
        assert_eq!(states(&todos), expected);
    }

    #[test]
    fn results_find_their_calls_in_any_order() {
        let lines = [
            used("a", "Bash", json!({ "command": "one" })),
            used("b", "Bash", json!({ "command": "two" })),
            result("b", "2".into(), Value::Null),
            result("unknown", "x".into(), Value::Null),
            result("a", "1".into(), Value::Null),
            result("a", "again".into(), Value::Null),
        ];
        let log = log(&lines.join("\n"));
        let outputs = log.entries().iter().map(|entry| match &entry.what {
            What::Call(call) => (&*call.target, &*call.output.start[0]),
            other => panic!("{other:?}"),
        });
        assert_eq!(outputs.collect::<Vec<_>>(), [("one", "1"), ("two", "2")]);
    }

    #[test]
    fn what_a_subagent_does_is_recognised() {
        let by = |line: String, parent: &str| {
            let mut line: Value = serde_json::from_str(&line).unwrap();
            line["parent_tool_use_id"] = parent.into();
            line.to_string()
        };
        let lines = [
            used(
                "a",
                "Agent",
                json!({ "description": "Look around", "prompt": "Long" }),
            ),
            by(used("b", "Read", json!({ "file_path": "x" })), "a"),
            by(result("b", "1\n2".into(), Value::Null), "a"),
            by(used("c", "Read", json!({ "file_path": "y" })), "gone"),
            result(
                "a",
                json!([{ "type": "text", "text": "Done" }]),
                Value::Null,
            ),
        ];
        let log = log(&lines.join("\n"));
        let entries = log.entries();
        assert_eq!(entries[0].line(), "> Agent: Look around");
        assert_eq!(entries[0].subagent, None);
        assert_eq!(entries[1].subagent, Some(Subagent { call: Some(0) }));
        assert_eq!(entries[1].state(), Some(CallState::Worked));
        assert_eq!(entries[2].subagent, Some(Subagent { call: None }));
    }

    #[test]
    fn missing_and_unknown_fields_are_no_problem() {
        let start = used("a", "Edit", json!({}));
        for line in [
            r#"{"type":"user"}"#,
            r#"{"type":"user","message":{"content":"Hi"}}"#,
            r#"{"type":"user","message":{"content":[{"type":"text","text":"Hi"}]}}"#,
            r#"{"type":"user","message":{"content":[{"type":"tool_result"}]}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"b"}]}}"#,
        ] {
            assert_eq!(shown(&format!("{start}\n{line}")), ["> Edit"], "{line}");
        }
        for name in [
            "Read",
            "Grep",
            "Glob",
            "Edit",
            "Write",
            "Bash",
            "TodoWrite",
            "New",
        ] {
            for extra in [
                json!(null),
                json!(3),
                json!({ "file": 1, "structuredPatch": 2 }),
            ] {
                for content in [json!(null), json!([{ "type": "new" }, 3]), json!({})] {
                    let call = done(name, json!(null), content, extra.clone());
                    assert_eq!(call.state, CallState::Worked);
                }
            }
        }
    }

    #[test]
    fn a_call_that_ends_has_its_duration() {
        let at = |line: String, second: u32| {
            let mut line: Value = serde_json::from_str(&line).unwrap();
            line["timestamp"] = format!("2027-01-02T10:00:{second:02}.000Z").into();
            line.to_string()
        };
        let took = |lines: [String; 2], clock: [Option<i64>; 2]| {
            let mut reader = Reader::new(1);
            let events = lines.iter().zip(clock);
            let events = events.flat_map(|(line, now)| reader.read(line, now));
            match events.collect::<Vec<_>>().pop() {
                Some(AgentEvent::Did(entry)) => (entry.state(), entry.since, entry.took),
                other => panic!("{other:?}"),
            }
        };
        let begin = || used("a", "Bash", json!({ "command": "x" }));
        let end = || result("a", "ok".into(), Value::Null);
        let (live, later) = ([Some(1000), Some(1500)], [None, None]);
        let ended = |took| (Some(CallState::Worked), None, took);
        // Claude Code's own times count more than our clock.
        assert_eq!(
            took([at(begin(), 1), at(end(), 4)], live),
            ended(Some(3000))
        );
        assert_eq!(
            took([at(begin(), 1), at(end(), 4)], later),
            ended(Some(3000))
        );
        assert_eq!(took([begin(), end()], live), ended(Some(500)));
        assert_eq!(took([begin(), end()], later), ended(None));
        // Two clocks are never compared, and a clock can be set back.
        assert_eq!(took([at(begin(), 1), end()], live), ended(Some(500)));
        assert_eq!(took([at(begin(), 1), end()], later), ended(None));
        assert_eq!(took([at(begin(), 4), at(end(), 1)], live), ended(None));
    }

    /// What clients get while the output is written is what they get when it is read again, apart
    /// from durations that only our clock knew.
    #[test]
    fn entries_are_the_same_live_and_later() {
        let mut live = Reader::new(7);
        let (mut log, mut file) = (Log::default(), Vec::new());
        let mut write = |reader: &mut Reader, log: &mut Log, line: String| {
            for event in reader.read(&line, Some(5)) {
                if let AgentEvent::Did(entry) = event {
                    log.add(entry);
                }
            }
            file.push(line);
        };
        let command = |state| What::Command {
            command: "./setup".into(),
            state,
            output: Output::default(),
        };
        let mut setup = live.ours(command(CallState::Running), 5);
        log.add(setup.clone());
        write(&mut live, &mut log, own_line(&setup));
        setup.what = command(CallState::Worked);
        setup.end(9);
        log.add(setup.clone());
        write(&mut live, &mut log, own_line(&setup));
        for line in [
            used("a", "Bash", json!({ "command": "one" })),
            used("b", "Bash", json!({ "command": "two" })),
            result("b", "2".into(), Value::Null),
            r#"{"type":"result","subtype":"success"}"#.into(),
        ] {
            write(&mut live, &mut log, line);
        }
        assert_eq!(log.running().unwrap().since, Some(5));

        let mut later = Reader::new(7);
        let events = file.iter().flat_map(|line| later.read(line, None));
        let entries = events.filter_map(|event| match event {
            AgentEvent::Did(entry) => Some(entry),
            _ => None,
        });
        let mut again: Log = entries.collect();
        log.close();
        again.close();
        let times = |log: &Log| -> Vec<_> {
            let times = log.entries().iter().map(|entry| (entry.since, entry.took));
            times.collect()
        };
        // Claude Code's lines have no time here, and ours have their own.
        let none = (None, None);
        assert_eq!(times(&log), [(None, Some(4)), none, (None, Some(0)), none]);
        assert_eq!(times(&again), [(None, Some(4)), none, none, none]);
        let without_times = |log: Log| -> Log {
            let entries = log.into_entries().into_iter();
            entries
                .map(|entry| Entry {
                    took: None,
                    ..entry
                })
                .collect()
        };
        let log = without_times(log);
        assert_eq!(log, without_times(again));
        let states: Vec<_> = log.entries().iter().map(Entry::state).collect();
        let (worked, open) = (Some(CallState::Worked), Some(CallState::Unfinished));
        assert_eq!(
            states,
            [worked, open, worked, None],
            "one call has no result"
        );
    }
}
