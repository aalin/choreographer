//! Tests that heavy commands take turns, with the real program in front of scripted ones.

mod support;

use choreographer_client::Client;
use choreographer_core::assignment::{Assignment, AssignmentState};
use choreographer_core::protocol::{Command, Reply};
use rustix::process::Signal;
use std::fs::{self, File, Permissions};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command as Process, Stdio};
use std::time::Duration;
use support::{Setup, eventually, happens_after, kill, open};

/// A daemon with a single turn, where `heavy` is the only heavy command.
fn with_one_turn(heavy: &str, project: &str) -> (Setup, Client) {
    let setup = Setup::new();
    let file = |name: &str| setup.temp.path().join(name);
    setup.fake_agents();
    fs::create_dir(file("bin")).unwrap();
    fs::write(file("bin/heavy"), format!("#!/bin/sh\n{heavy}")).unwrap();
    fs::set_permissions(file("bin/heavy"), Permissions::from_mode(0o755)).unwrap();
    let config = format!(
        "min_free_disk_gb = 0\nmax_heavy_commands = 1\nheavy_commands = [\"heavy\"]\n\
         [claude]\nprogram = {:?}\n",
        file("fake-claude")
    );
    fs::write(setup.paths.config(), config).unwrap();
    fs::write(setup.project().join("choreographer.toml"), project).unwrap();
    let client = setup.open();
    (setup, client)
}

/// Starts `heavy` like a worker's shell does.
fn heavy(setup: &Setup, arguments: &[&str]) -> Child {
    start(setup, "heavy", arguments)
}

/// The same for any of our programs.
fn start(setup: &Setup, name: &str, arguments: &[&str]) -> Child {
    let mut path = vec![
        setup.paths.home().join("turns/bin"),
        setup.temp.path().join("bin"),
    ];
    path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
    let mut command = Process::new(path[0].join(name));
    command
        .args(arguments)
        .env("PATH", std::env::join_paths(path).unwrap())
        .env_remove("CHOREOGRAPHER_TURN")
        .env_remove("CHOREOGRAPHER_WAITING")
        .current_dir(setup.temp.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    choreographer_client::start::spawn(&mut command).unwrap()
}

/// The only file for a turn. A lock on it takes the turn.
fn slot(setup: &Setup) -> File {
    File::open(setup.paths.home().join("turns/slots/0")).unwrap()
}

#[test]
fn a_command_behaves_as_before() {
    let script =
        "[ \"$1\" != die ] || kill -TERM $$\necho \"$#:$2:$(cat):$PWD\"\necho err >&2\nexit 7";
    let (setup, _client) = with_one_turn(script, "");
    let mut child = heavy(&setup, &["a", "b  c"]);
    child.stdin.take().unwrap().write_all(b"input").unwrap();
    let output = child.wait_with_output().unwrap();
    let directory = setup.temp.path().canonicalize().unwrap();
    let expected = format!("2:b  c:input:{}\n", directory.display());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(expected.ends_with(text.split_once("input:").unwrap().1));
    assert!(text.starts_with("2:b  c:input:"), "{text}");
    assert_eq!(output.stderr, b"err\n");
    assert_eq!(output.status.code(), Some(7));

    let output = heavy(&setup, &["die"]).wait_with_output().unwrap();
    assert_eq!(output.status.signal(), Some(15), "{output:?}");
}

#[test]
fn a_turn_covers_nested_commands_and_ends_with_a_crash() {
    // The first one starts itself again, and leaves something running that must not keep the turn.
    let script = "case $1 in\n\
                  first) sleep 20 >/dev/null 2>&1 </dev/null & heavy nested; read -r _ ;;\n\
                  *) echo \"$1\" >>log ;;\nesac";
    let (setup, _client) = with_one_turn(script, "");
    let log = || fs::read_to_string(setup.temp.path().join("log")).unwrap_or_default();
    let mut first = heavy(&setup, &["first"]);
    eventually("the nested command runs", || log() == "nested\n");

    let mut second = heavy(&setup, &["second"]);
    let mut errors = second.stderr.take().unwrap();
    let mut line = [0; 40];
    errors.read_exact(&mut line).unwrap();
    assert_eq!(&line, b"choreographer: waits for its turn to run");
    assert_eq!(log(), "nested\n");

    kill(first.id(), Signal::KILL);
    first.wait().unwrap();
    assert!(second.wait().unwrap().success());
    assert_eq!(log(), "nested\nsecond\n");
}

/// Waits like `happens`, but fails at once with the state and the reason if the work has failed.
fn work_happens(
    client: &mut Client,
    path: &Path,
    what: &str,
    mut check: impl FnMut(&mut Client, &Assignment) -> bool,
) {
    // What the agent does is news here, too.
    happens_after(
        client,
        what,
        |_| true,
        |client| {
            let command = Command::Open { path: path.into() };
            let Reply::Opened(opened) = client.request(command).unwrap() else {
                panic!("not opened");
            };
            let Some(assignment) = opened.assignments.first() else {
                return false;
            };
            let state = assignment.state;
            assert_ne!(state, AssignmentState::Failed, "{what}: {assignment:?}");
            check(client, assignment)
        },
    );
}

fn shows(client: &mut Client, assignment: &Assignment, note: &str) -> bool {
    let assignment = assignment.id;
    match client.request(Command::Activity { assignment }).unwrap() {
        Reply::Activity { entries, .. } => entries.iter().any(|entry| entry.line() == note),
        other => panic!("{other:?}"),
    }
}

#[test]
fn waiting_is_shown_during_the_setup() {
    let (setup, mut client) = with_one_turn("", "[workspace]\nsetup = [\"true\"]");
    let path = setup.project();
    let (project, _) = open(&mut client, &path);
    let trust = Command::Trust {
        path: path.clone(),
        commands: project.untrusted,
    };
    assert_eq!(client.request(trust).unwrap(), Reply::Done);
    let turn = slot(&setup);
    turn.lock().unwrap();
    let begun = setup.temp.path().join("begun");
    let task = Command::AddTask {
        path: path.clone(),
        title: "Task".into(),
        description: format!("touch {begun:?}\nhang"),
    };
    assert_eq!(client.request(task).unwrap(), Reply::Done);
    work_happens(&mut client, &path, "the setup waits", |client, work| {
        shows(client, work, "Waits for its turn to run true")
    });
    assert!(!begun.exists());
    turn.unlock().unwrap();
    work_happens(&mut client, &path, "the worker begins", |_, _| {
        begun.exists()
    });
    // The setup has given its turn back before.
    turn.try_lock().unwrap();
}

#[test]
fn waiting_is_shown_and_does_not_count_as_silence() {
    // Six seconds.
    let limit = "[limits]\nidle_minutes = 0.1";
    let (setup, mut client) = with_one_turn("echo ran >>\"$(dirname \"$0\")/../ran\"", limit);
    let path = setup.project();
    let file = |name: &str| -> PathBuf { setup.temp.path().join(name) };
    let errors = file("errors");
    // The worker never writes anything. While it starts and ends, this test waits in its place, so
    // it does not matter how long that takes. The lock is on a file of the first run.
    let run = setup.paths.runs().join("1");
    fs::create_dir_all(&run).unwrap();
    let in_its_place = File::create(run.join("waiting")).unwrap();
    in_its_place.lock_shared().unwrap();

    let turn = slot(&setup);
    turn.lock().unwrap();
    let task = Command::AddTask {
        path: path.clone(),
        title: "Task".into(),
        description: format!(
            "export PATH={:?}:\"$PATH\"\n. \"$CLAUDE_ENV_FILE\"\n\
             heavy 2>{errors:?} && submit no_change done",
            file("bin"),
        ),
    };
    assert_eq!(client.request(task).unwrap(), Reply::Done);
    work_happens(&mut client, &path, "the wait is shown", |client, work| {
        shows(client, work, "Waits for its turn to run a heavy command")
    });
    eventually("the worker waits itself", || {
        let errors = fs::read_to_string(&errors).unwrap_or_default();
        errors.contains("waits for its turn to run heavy")
    });
    in_its_place.unlock().unwrap();
    // Longer than it may be silent, and the daemon only looks once per second.
    std::thread::sleep(Duration::from_secs(8));
    work_happens(&mut client, &path, "the worker still waits", |_, work| {
        work.state == AssignmentState::Running
    });
    assert!(!file("ran").exists());
    in_its_place.lock_shared().unwrap();
    turn.unlock().unwrap();
    work_happens(&mut client, &path, "the worker is done", |_, work| {
        file("ran").exists() && work.state != AssignmentState::Running
    });
}

#[test]
fn a_benchmark_reports_and_ends_like_its_command() {
    let script = "case $1 in\n\
                  die) kill -TERM $$ ;;\n\
                  inner) ps -o nice= -p $$ ;;\n\
                  hang) trap 'echo caught; exit 3' TERM INT; echo $$ >pid; \
                  while :; do sleep 0.1; done ;;\n\
                  stay) echo $$ >pid; exec sleep 60 ;;\n\
                  *) echo \"$*:$(cat)\"; heavy inner; exit 7 ;;\nesac";
    let (setup, _client) = with_one_turn(script, "");
    let benchmark = |arguments: &[&str]| {
        let arguments = [&["--alone", "heavy"], arguments].concat();
        start(&setup, "take-turn", &arguments)
    };
    let pid = || {
        let text = fs::read_to_string(setup.temp.path().join("pid")).unwrap_or_default();
        text.ends_with('\n').then(|| text.trim().parse().unwrap())
    };

    // The command inside needs no turn, and has the priority that this test has.
    let mut priority = Process::new("ps");
    priority.args(["-o", "nice=", "-p", &std::process::id().to_string()]);
    let priority = choreographer_client::start::output(&mut priority).unwrap();
    let priority = String::from_utf8(priority.stdout).unwrap();
    let mut child = benchmark(&["a", "b  c"]);
    child.stdin.take().unwrap().write_all(b"input").unwrap();
    let output = child.wait_with_output().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(text, format!("a b  c:input\n{priority}"));
    assert_eq!(output.status.code(), Some(7));
    let errors = String::from_utf8(output.stderr).unwrap();
    let lines: Vec<_> = errors.lines().collect();
    assert_eq!(lines.len(), 4, "{errors}");
    assert!(lines[1].starts_with("choreographer: load before: "));
    assert!(lines[2].starts_with("choreographer: load after: "));
    assert!(lines[1].contains("cores: ") && !errors.contains("unknown"));
    assert!(lines[3].ends_with("ran alone the whole time."), "{errors}");

    let output = benchmark(&["die"]).wait_with_output().unwrap();
    assert_eq!(output.status.signal(), Some(15), "{output:?}");

    for signal in [Signal::TERM, Signal::INT] {
        let child = benchmark(&["hang"]);
        eventually("the benchmark runs", || pid().is_some());
        slot(&setup).try_lock().unwrap_err();
        kill(child.id(), signal);
        let output = child.wait_with_output().unwrap();
        assert_eq!(output.stdout, b"caught\n");
        assert_eq!(output.status.code(), Some(3));
        fs::remove_file(setup.temp.path().join("pid")).unwrap();
    }

    // Nothing can react to this signal, but the benchmark must not stay behind.
    let mut child = benchmark(&["stay"]);
    eventually("the benchmark runs", || pid().is_some());
    kill(child.id(), Signal::KILL);
    child.wait().unwrap();
    let process = rustix::process::Pid::from_raw(pid().unwrap()).unwrap();
    eventually("the benchmark is gone", || {
        rustix::process::test_kill_process(process).is_err()
    });
    slot(&setup).try_lock().unwrap();
}

#[test]
fn a_benchmark_and_what_waits_for_it_are_shown() {
    let (setup, mut client) = with_one_turn("", "");
    let file = |name: &str| -> PathBuf { setup.temp.path().join(name) };
    let (go, began, ran) = (file("go"), file("began"), file("ran"));
    let benchmark = file("bin/benchmark");
    let script = format!(
        "#!/bin/sh\ntouch {began:?}\nwhile [ ! -e {go:?} ]; do sleep 0.1; done\necho result\n"
    );
    fs::write(&benchmark, script).unwrap();
    fs::set_permissions(&benchmark, Permissions::from_mode(0o755)).unwrap();
    let path = setup.project();
    let add = |client: &mut Client, script: String| {
        let task = Command::AddTask {
            path: path.clone(),
            title: "Task".into(),
            description: format!(
                "export PATH={:?}:\"$PATH\"\n. \"$CLAUDE_ENV_FILE\"\n{script}",
                file("bin")
            ),
        };
        assert_eq!(client.request(task).unwrap(), Reply::Done);
    };
    let any = |client: &mut Client, what: &str, note: &str| {
        happens_after(
            client,
            what,
            |_| true,
            |client| {
                let command = Command::Open { path: path.clone() };
                let Reply::Opened(opened) = client.request(command).unwrap() else {
                    panic!("not opened");
                };
                let works = opened.assignments.iter();
                works
                    .filter(|work| shows(client, work, note))
                    .any(|work| work.state == AssignmentState::Running)
            },
        );
    };
    let (out, errors) = (file("out"), file("errors"));
    add(
        &mut client,
        format!("take-turn --alone benchmark >{out:?} 2>{errors:?}\nsubmit no_change done"),
    );
    any(
        &mut client,
        "the benchmark is shown",
        "Runs a benchmark alone. Builds, tests and checks wait meanwhile",
    );
    eventually("the benchmark has begun", || began.exists());
    add(
        &mut client,
        format!("heavy && touch {ran:?}\nsubmit no_change done"),
    );
    any(
        &mut client,
        "the other worker waits",
        "Waits for a benchmark to end before it runs a heavy command",
    );
    assert!(!ran.exists());
    fs::write(&go, "").unwrap();
    eventually("the other command runs", || ran.exists());
    assert_eq!(fs::read_to_string(&out).unwrap(), "result\n");
    let errors = fs::read_to_string(&errors).unwrap();
    assert!(errors.contains("ran alone the whole time"), "{errors}");
}
