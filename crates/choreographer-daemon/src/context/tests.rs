use super::*;
use crate::server::tests::state;
use choreographer_core::graph::TaskId;
use choreographer_core::usage::RunKind;
use serde_json::json;
use std::fs;
use std::sync::{Arc, Mutex, mpsc};

/// The real path, and the one with a symbolic link.
const WORKTREES: &[&str] = &["/private/home/worktrees", "/home/worktrees"];

/// A step of the main agent with the size of its context.
fn step(id: &str, size: u64, content: Value) -> Value {
    json!({
        "type": "assistant",
        "uuid": format!("line {id}"),
        "parent_tool_use_id": null,
        "message": {"id": id, "content": content, "usage": {"input_tokens": size}},
    })
}

fn call(id: &str, name: &str, input: Value) -> Value {
    json!([{"type": "tool_use", "id": id, "name": name, "input": input}])
}

/// The result of a call, with this many characters.
fn result(id: &str, length: usize) -> Value {
    let text = "x".repeat(length);
    json!({
        "type": "user",
        "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": text}]},
        "tool_use_result": {"stdout": "y".repeat(100_000)},
    })
}

fn read(lines: &[Value]) -> Session {
    let mut session = Session::default();
    lines.iter().for_each(|line| session.read(line));
    session
}

fn size(filled: &Filled, wanted: ContextKind) -> Option<u64> {
    let part = filled.parts.iter().find(|(kind, _)| *kind == wanted);
    part.map(|(_, size)| *size)
}

fn sum(filled: &Filled) -> u64 {
    filled.parts.iter().map(|(_, size)| size).sum()
}

/// A file that is read twice, a command, a message, a thought and a subagent.
fn work() -> Vec<Value> {
    let file = json!({"file_path": "/private/home/worktrees/1/2/src/a.rs"});
    let mut of_subagent = result("s1", 50_000);
    of_subagent["parent_tool_use_id"] = "a1".into();
    vec![
        step("m1", 1000, call("r1", "Read", file.clone())),
        result("r1", 500),
        step(
            "m2",
            1300,
            json!([{"type": "thinking", "thinking": "", "signature": "z".repeat(9000)}]),
        ),
        // The same step again.
        step(
            "m2",
            1300,
            json!([{"type": "text", "text": "m".repeat(250)}]),
        ),
        step("m2", 1300, call("r2", "Read", file)),
        result("r2", 750),
        step("m3", 2000, call("b1", "Bash", json!({"command": "ls"}))),
        result("b1", 1000),
        step(
            "m4",
            2600,
            call("a1", "Agent", json!({"description": "Look"})),
        ),
        of_subagent,
        result("a1", 2500),
        step("m5", 5000, call("b2", "Bash", json!({"command": "late"}))),
        // The model has not read this yet.
        result("b2", 10_000),
    ]
}

#[test]
fn the_parts_add_up_to_the_measured_size() {
    use ContextKind::*;
    let filled = read(&work()).fill(WORKTREES);
    assert_eq!(size(&filled, Instructions), Some(1000));
    assert_eq!(size(&filled, Files), Some(200 + 300));
    assert_eq!(size(&filled, Commands), Some(400));
    assert_eq!(size(&filled, Tools), Some(1000));
    assert!((100..200).contains(&size(&filled, Own).unwrap()));
    // The thoughts, and nothing else.
    assert!(size(&filled, NotVisible).unwrap() > 1900);
    assert_eq!(sum(&filled), 5000);
    let items = filled.items.iter();
    let items: Vec<_> = items
        .map(|i| (i.name.as_str(), i.tokens, i.times))
        .collect();
    assert_eq!(
        items[..3],
        [
            ("Agent Look", 1000, 1),
            ("src/a.rs", 500, 2),
            ("ls", 400, 1)
        ]
    );

    // An estimate that is too large.
    let mut lines = work();
    lines[11] = step("m5", 1901, json!([]));
    let filled = read(&lines).fill(WORKTREES);
    assert_eq!(size(&filled, Instructions), Some(1000));
    assert_eq!(size(&filled, NotVisible), None);
    assert_eq!(sum(&filled), 1901);
}

#[test]
fn only_the_summary_and_what_was_kept_survive_a_compaction() {
    use ContextKind::*;
    let mut lines = work();
    let kept = json!({"uuids": ["line m4"]});
    lines.push(json!({
        "type": "system",
        "subtype": "compact_boundary",
        "compact_metadata": {"pre_tokens": 5000, "post_tokens": 900, "preserved_messages": kept},
    }));
    lines.push(json!({
        "type": "user",
        "isSynthetic": true,
        "message": {"content": [{"type": "text", "text": "s".repeat(1000)}]},
    }));
    let unmeasured = read(&lines);
    assert_eq!(unmeasured.measured, None);
    lines.push(step("m6", 1800, json!([])));
    let session = read(&lines);
    let filled = session.fill(WORKTREES);
    assert_eq!(session.compactions, 1);
    assert_eq!(size(&filled, Summary), Some(400));
    assert_eq!(size(&filled, Files), None);
    assert!(size(&filled, Own).is_some(), "the call that was kept");
    assert_eq!(sum(&filled), 1800);
}

#[test]
fn codex_has_only_estimates() {
    use ContextKind::*;
    let session = read(&[
        json!({"type": "item.completed", "item": {
            "type": "command_execution", "command": "/bin/zsh -lc 'cat /home/worktrees/1/2/a.rs'",
            "aggregated_output": "x".repeat(1000),
        }}),
        json!({"type": "item.completed", "item": {"type": "agent_message", "text": "m".repeat(50)}}),
        json!({"type": "turn.completed", "usage": {"input_tokens": 90_000}}),
    ]);
    let filled = session.fill(WORKTREES);
    assert_eq!(session.measured, None);
    assert_eq!(size(&filled, Commands), Some(400));
    assert_eq!(filled.items[0].name, "cat a.rs");
    assert_eq!(size(&filled, Instructions), None);
    assert_eq!(size(&filled, NotVisible), None);
}

#[test]
fn a_session_goes_over_its_runs_and_says_what_is_missing() {
    let temp = tempfile::tempdir().unwrap();
    let (paths, mut state) = state(temp.path());
    let project = state.store.project_at(temp.path()).unwrap().id;
    let id = state
        .store
        .add_task(project, "Task", "x", Default::default())
        .unwrap();
    let task: TaskId = state.store.assignment(id).unwrap().tasks[0].id;
    let mut add = |kind, session| {
        let run = state.store.start_run(id, kind).unwrap();
        state.store.set_run_session(run, Some(session)).unwrap();
        let end = choreographer_core::assignment::RunEnd::Interrupted;
        state.store.end_run(run, &end, None, None).unwrap();
        run
    };
    let runs = [
        add(RunKind::Work, "worker"),
        add(RunKind::Review, "reviewer"),
        add(RunKind::Work, "worker"),
    ];
    let write = |run: RunId, lines: &[Value]| {
        let directory = paths.runs().join(run.0.to_string());
        fs::create_dir_all(&directory).unwrap();
        let lines: Vec<_> = lines.iter().map(Value::to_string).collect();
        fs::write(directory.join(OUTPUT), lines.join("\n")).unwrap();
    };
    write(runs[0], &work());
    write(runs[2], &[step("m6", 9500, json!([]))]);
    let server = Server {
        state: Arc::new(Mutex::new(state)),
        paths: Arc::new(paths.clone()),
        stop: mpsc::channel().0,
    };
    let ask = |of: ContextOf, chosen| {
        let reply = server.read_context(temp.path(), &of, chosen).unwrap();
        let Reply::Context { session } = reply else {
            panic!("unexpected reply: {reply:?}");
        };
        session
    };
    let tasks = ContextOf::Tasks(vec![task]);
    let work = ask(tasks.clone(), None).unwrap();
    assert_eq!(
        (work.index, work.count, work.purpose),
        (0, 2, Purpose::Work)
    );
    assert_eq!(work.measured, Some(9500));
    assert!(work.parts.contains(&(ContextKind::Instructions, 1000)));
    // What came after the last step of the first run is there, too.
    assert!(work.parts.contains(&(ContextKind::Commands, 4400)));
    assert!(!work.is_incomplete);

    // The reviewer has no output.
    let review = ask(tasks.clone(), Some(1)).unwrap();
    assert_eq!(review.purpose, Purpose::Review);
    assert!(review.is_incomplete && review.parts.is_empty());
    assert_eq!(ask(ContextOf::Planner, None), None);

    fs::remove_file(paths.runs().join(runs[0].0.to_string()).join(OUTPUT)).unwrap();
    let work = ask(tasks, Some(0)).unwrap();
    assert!(work.is_incomplete);
    assert_eq!(work.parts, [(ContextKind::NotVisible, 9500)]);
}
