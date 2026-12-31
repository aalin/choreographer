//! Tests that heavy commands take turns, with the real program in front of scripted ones.

mod support;

use choreographer_client::{Client, start};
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
    let support = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support");
    for name in ["fake-agent", "fake-claude"] {
        fs::copy(support.join(name), file(name)).unwrap();
    }
    fs::create_dir(file("bin")).unwrap();
    fs::write(file("bin/heavy"), format!("#!/bin/sh\n{heavy}")).unwrap();
    fs::set_permissions(file("bin/heavy"), Permissions::from_mode(0o755)).unwrap();
    fs::create_dir_all(setup.paths.home()).unwrap();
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
    let mut path = vec![
        setup.paths.home().join("turns/bin"),
        setup.temp.path().join("bin"),
    ];
    path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
    let mut command = Process::new(path[0].join("heavy"));
    command
        .args(arguments)
        .env("PATH", std::env::join_paths(path).unwrap())
        .env_remove("CHOREOGRAPHER_TURN")
        .env_remove("CHOREOGRAPHER_WAITING")
        .current_dir(setup.temp.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    start::spawn(&mut command).unwrap()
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
    let (quiet, is_quiet) = (file("quiet"), file("is-quiet"));
    // However slow the worker is, it is not silent: from its first moment, something writes lines
    // that mean nothing. It only stops while `quiet` exists, and confirms that with `is-quiet`.
    let agent = file("fake-claude");
    let script = fs::read_to_string(&agent).unwrap();
    let noise = format!(
        "#!/bin/sh\nwhile :; do\n\
         if [ -e {quiet:?} ]; then touch {is_quiet:?}; else rm -f {is_quiet:?}; echo '{{}}'; fi\n\
         sleep 0.5\ndone &\nnoise=$!\n"
    );
    fs::write(&agent, noise + &script).unwrap();

    let turn = slot(&setup);
    turn.lock().unwrap();
    let task = Command::AddTask {
        path: path.clone(),
        title: "Task".into(),
        description: format!(
            "export PATH={:?}:\"$PATH\"\n. \"$CLAUDE_ENV_FILE\"\n\
             heavy && submit no_change done\nkill $noise",
            file("bin"),
        ),
    };
    assert_eq!(client.request(task).unwrap(), Reply::Done);
    work_happens(&mut client, &path, "the worker waits", |client, work| {
        shows(client, work, "Waits for its turn to run a heavy command")
    });
    fs::write(&quiet, "").unwrap();
    work_happens(&mut client, &path, "the worker is silent", |_, _| {
        is_quiet.exists()
    });
    // Longer than it may be silent, and the daemon only looks once per second.
    std::thread::sleep(Duration::from_secs(8));
    fs::remove_file(&quiet).unwrap();
    work_happens(&mut client, &path, "the worker writes again", |_, _| {
        !is_quiet.exists()
    });
    assert!(!file("ran").exists());
    turn.unlock().unwrap();
    work_happens(&mut client, &path, "the worker is done", |_, work| {
        file("ran").exists() && work.state != AssignmentState::Running
    });
}
