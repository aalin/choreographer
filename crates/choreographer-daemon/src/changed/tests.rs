use super::*;
use crate::agent::{Reader, own_line};
use crate::snapshot::tests::project;
use choreographer_core::activity::{ChangeKind, DiffLine, Log};
use serde_json::{Value, json};
use std::fs;
use std::thread;

const HOUR: Duration = Duration::from_secs(3600);

/// A worker whose output is read like that of a real one.
struct Worker {
    project: PathBuf,
    watch: Watch,
    /// What clients see, and the file from which it is read again.
    log: Mutex<Log>,
    file: Mutex<Vec<String>>,
    reader: Mutex<Reader>,
}

impl Worker {
    fn write(&self, name: &str, text: &str) {
        fs::write(self.project.join(name), text).unwrap();
    }

    fn line(&self, line: Value) {
        self.file.lock().unwrap().push(line.to_string());
        let events = self.reader.lock().unwrap().read(&line.to_string(), Some(5));
        for event in events {
            if let AgentEvent::Did(entry) = &event {
                self.log.lock().unwrap().add(entry.clone());
            }
            self.watch.saw(&event);
        }
    }

    fn begin(&self, id: &str, name: &str, input: Value) {
        let block = json!({ "type": "tool_use", "id": id, "name": name, "input": input });
        self.line(json!({ "type": "assistant", "message": { "content": [block] } }));
    }

    fn end(&self, id: &str, extra: Value) {
        let block = json!({ "type": "tool_result", "tool_use_id": id, "content": "ok" });
        let message = json!({ "content": [block] });
        self.line(json!({ "type": "user", "message": message, "tool_use_result": extra }));
    }

    fn shell(&self, id: &str, name: &str, text: &str) {
        self.begin(id, "Bash", json!({ "command": id }));
        self.write(name, text);
        self.end(id, Value::Null);
    }

    fn edit(&self, id: &str, name: &str, [old, new]: [&str; 2]) {
        let path = self.project.join(name);
        self.begin(id, "Edit", json!({ "file_path": path }));
        let text = fs::read_to_string(&path).unwrap();
        self.write(name, &text.replace(old, new));
        let lines = [format!("-{old}"), format!("+{new}")];
        let patch = json!([{ "oldStart": 1, "newStart": 1, "lines": lines }]);
        self.end(id, json!({ "filePath": path, "structuredPatch": patch }));
    }

    /// Waits until a file is shown at a call with its lines.
    fn wait_for(&self, name: &str) {
        let started = Instant::now();
        let is_shown = || {
            let log = self.log.lock().unwrap();
            let mut changes = log
                .entries()
                .iter()
                .filter_map(call)
                .flat_map(|c| &c.changes);
            changes.any(|change| change.path.ends_with(name) && !change.lines.is_empty())
        };
        while !is_shown() {
            // Only so that a broken test does not hang. A busy computer may need minutes.
            assert!(started.elapsed() < Duration::from_secs(300), "{name}");
            thread::sleep(Duration::from_millis(5));
        }
    }
}

/// The worker does something. Returns the calls at the end, after comparing them with what the
/// file says.
fn after(work: impl FnOnce(&Worker)) -> Vec<Call> {
    let temp = tempfile::tempdir().unwrap();
    let (project, files) = project(temp.path());
    let worker = Worker {
        project,
        // No limit is reached, so a busy computer cannot change what the tests see.
        watch: Watch {
            limits: Limits {
                patience: HOUR,
                last: HOUR,
                start: HOUR,
                slow: HOUR,
                edits: HOUR,
            },
            ..Watch::default()
        },
        log: Mutex::default(),
        file: Mutex::default(),
        reader: Mutex::new(Reader::new(7)),
    };
    worker.write("a", "one\n");
    worker.write("before", "from an earlier run\n");
    worker.write(".gitignore", "ignored\n");
    thread::scope(|scope| {
        let keep = |entry: &Entry| {
            worker.file.lock().unwrap().push(own_line(entry));
            worker.log.lock().unwrap().add(entry.clone());
        };
        let worker = &worker;
        scope.spawn(move || worker.watch.follow(&worker.project, files, &keep));
        let _ending = worker.watch.ends_here();
        worker.watch.wait_for_start();
        work(worker);
    });
    assert_eq!(worker.watch.notes(), [] as [&str; 0]);
    let mut live = worker.log.into_inner().unwrap();
    let mut later = Reader::new(7);
    let file = worker.file.into_inner().unwrap();
    let events = file.iter().flat_map(|line| later.read(line, None));
    let mut again: Log = events
        .filter_map(|event| match event {
            AgentEvent::Did(entry) => Some(entry),
            _ => None,
        })
        .collect();
    live.close();
    again.close();
    // The lines of this worker have no times, so only what we wrote ourselves has a duration.
    let without_times = |log: Log| -> Log {
        let entries = log.into_entries().into_iter();
        entries
            .map(|entry| Entry {
                took: None,
                ..entry
            })
            .collect()
    };
    let live = without_times(live);
    assert_eq!(live, without_times(again));
    let root = format!("{}/", worker.project.display());
    let calls = live.entries().iter().filter_map(call).cloned();
    let calls = calls.map(|mut call| {
        for change in &mut call.changes {
            change.path = change.path.replace(&root, "");
        }
        call
    });
    calls.collect()
}

fn names(call: &Call) -> Vec<&str> {
    call.changes.iter().map(|change| &*change.path).collect()
}

#[test]
fn a_command_gets_what_it_changed() {
    let calls = after(|worker| {
        worker.begin("look", "Read", json!({ "file_path": "a" }));
        worker.end("look", Value::Null);
        worker.begin("move", "Bash", json!({ "command": "move" }));
        fs::rename(worker.project.join("a"), worker.project.join("b")).unwrap();
        worker.write("ignored", "secret");
        worker.end("move", Value::Null);
        worker.wait_for("b");
        worker.shell("again", "b", "one\ntwo\n");
    });
    assert!(calls[0].changes.is_empty());
    assert_eq!(names(&calls[1]), ["a", "b"]);
    let kinds: Vec<_> = calls[1].changes.iter().map(|change| change.kind).collect();
    assert_eq!(kinds, [ChangeKind::Deleted, ChangeKind::Added]);
    let lines = [
        DiffLine::Same(Some(1), "one".into()),
        DiffLine::Added(Some(2), "two".into()),
    ];
    assert_eq!(calls[2].changes[0].lines, lines);
    assert!(calls.iter().all(|call| !call.maybe_others));
}

#[test]
fn calls_that_overlap_show_a_change_once_and_say_that_it_is_not_certain() {
    let calls = after(|worker| {
        worker.begin("long", "Bash", json!({ "command": "long" }));
        worker.shell("short", "b", "new\n");
        worker.wait_for("b");
        worker.write("c", "new\n");
        worker.end("long", Value::Null);
    });
    assert_eq!((names(&calls[0]), names(&calls[1])), (vec!["c"], vec!["b"]));
    assert!(calls[1].maybe_others && !calls[0].maybe_others);
}

#[test]
fn a_command_in_the_background_makes_later_changes_uncertain() {
    let calls = after(|worker| {
        worker.shell("first", "b", "new\n");
        worker.wait_for("b");
        worker.begin(
            "server",
            "Bash",
            json!({ "command": "server", "run_in_background": true }),
        );
        worker.end("server", Value::Null);
        worker.shell("next", "c", "new\n");
        worker.wait_for("c");
        worker.edit("edit", "a", ["one", "two"]);
    });
    // It can be found while the command before is compared. Then it is not certain either.
    let next = calls.iter().find(|call| names(call) == ["c"]).unwrap();
    assert!(next.maybe_others, "{calls:?}");
    assert!(!calls[0].maybe_others);
    // The edit says itself what it did.
    assert_eq!(
        (names(&calls[3]), calls[3].maybe_others),
        (vec!["a"], false)
    );
}

#[test]
fn an_edit_that_the_agent_reported_is_shown_once() {
    let calls = after(|worker| {
        worker.edit("edit", "a", ["one", "two"]);
        // The comparison finds nothing about these two.
        worker.write("ignored", "x\n");
        worker.edit("hidden", "ignored", ["x", "y"]);
        let input = json!({ "file_path": "/elsewhere/z", "content": "z\n" });
        worker.begin("outside", "Write", input.clone());
        worker.end(
            "outside",
            json!({ "type": "create", "filePath": "/elsewhere/z" }),
        );
        let path = worker.project.join("new");
        worker.begin(
            "new",
            "Write",
            json!({ "file_path": path, "content": "n\n" }),
        );
        worker.write("new", "n\n");
        worker.end("new", json!({ "type": "create", "filePath": path }));
    });
    let found: Vec<_> = calls.iter().map(names).collect();
    assert_eq!(found, [["a"], ["ignored"], ["/elsewhere/z"], ["new"]]);
    assert_eq!(
        (calls[0].changes[0].added, calls[0].changes[0].removed),
        (1, 1)
    );
    // The agent does not say the numbers of a new file.
    assert_eq!(
        calls[3].changes[0].lines,
        [DiffLine::Added(Some(1), "n".into())]
    );
    assert!(calls.iter().all(|call| !call.maybe_others));
}

#[test]
fn edits_of_one_file_at_the_same_time_stay_apart() {
    let calls = after(|worker| {
        let path = worker.project.join("a");
        for id in ["first", "second"] {
            worker.begin(id, "Edit", json!({ "file_path": path }));
        }
        for (id, line) in [("first", "+two"), ("second", "+three")] {
            let text = fs::read_to_string(&path).unwrap();
            worker.write("a", &format!("{text}{}\n", &line[1..]));
            let patch = json!([{ "oldStart": 2, "newStart": 2, "lines": [line] }]);
            worker.end(id, json!({ "filePath": path, "structuredPatch": patch }));
        }
    });
    for (call, text) in calls.iter().zip(["two", "three"]) {
        assert_eq!(
            call.changes[0].lines,
            [DiffLine::Added(Some(2), text.into())]
        );
    }
}

#[test]
fn codex_gets_diffs_and_an_interrupted_command_its_changes() {
    let calls = after(|worker| {
        let path = worker.project.join("a");
        worker.write("a", "two\n");
        let changes = json!([{ "path": path, "kind": "update" }]);
        let item =
            json!({ "id": "1", "type": "file_change", "changes": changes, "status": "completed" });
        worker.line(json!({ "type": "item.completed", "item": item }));
        worker.wait_for("a");
        worker.begin("cut", "Bash", json!({ "command": "cut" }));
        worker.write("b", "new\n");
    });
    assert_eq!((names(&calls[0]), names(&calls[1])), (vec!["a"], vec!["b"]));
    let lines = [
        DiffLine::Removed(Some(1), "one".into()),
        DiffLine::Added(Some(1), "two".into()),
    ];
    assert_eq!(calls[0].changes[0].lines, lines);
    assert_eq!(calls[1].state, CallState::Unfinished);
}

#[test]
fn an_edit_that_has_not_ended_keeps_its_file() {
    let calls = after(|worker| {
        let change = json!([{ "path": worker.project.join("a"), "kind": "update" }]);
        let edit = |state: &str| {
            let item = json!({ "id": "2", "type": "file_change", "changes": change });
            worker.line(json!({ "type": format!("item.{state}"), "item": item }));
        };
        let look = json!({ "id": "1", "type": "command_execution", "command": "ls" });
        worker.line(json!({ "type": "item.completed", "item": look }));
        edit("started");
        worker.write("a", "two\n");
        thread::sleep(Duration::from_millis(200));
        edit("completed");
    });
    assert!(calls[0].changes.is_empty() && !calls[0].maybe_others);
    assert_eq!(
        (names(&calls[1]), calls[1].changes[0].added),
        (vec!["a"], 1)
    );
}
