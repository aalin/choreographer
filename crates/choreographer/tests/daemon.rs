//! Tests the real program: daemon lifecycle, clients and project states.

mod support;

use choreographer_client::{Client, ConnectError, start};
use choreographer_core::project::ProjectState;
use choreographer_core::protocol::{Command, Event, PROTOCOL, Reply};
use rustix::process::{Pid, Signal};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::Path;
use std::thread;
use support::{Setup, eventually, greet, kill, open};

fn wait_for_state(client: &mut Client, expected: ProjectState) {
    loop {
        if let Event::ProjectChanged { project } = client.next_event().unwrap()
            && project.state == expected
        {
            return;
        }
    }
}

#[test]
fn files_are_only_accessible_to_the_user() {
    let setup = Setup::new();
    setup.start();
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(setup.paths.home()), 0o700);
    assert_eq!(mode(&setup.paths.socket()), 0o600);
}

#[test]
fn clients_that_start_together_share_one_daemon() {
    let setup = Setup::new();
    let project = setup.project();
    let children: Vec<_> = (0..5)
        .map(|_| start::spawn(&mut setup.command(&project, &["resume"])).unwrap())
        .collect();
    for mut child in children {
        child.wait().unwrap();
    }
    let log = fs::read_to_string(setup.paths.log()).unwrap();
    assert_eq!(log.matches("daemon started").count(), 1, "{log}");
}

#[test]
fn the_daemon_survives_the_command_that_started_it() {
    let setup = Setup::new();
    setup.run(&["resume"]);
    let pid = setup.pid();
    let session = rustix::process::getsid(Pid::from_raw(pid as i32)).unwrap();
    assert_eq!(
        session.as_raw_nonzero().get() as u32,
        pid,
        "it leads its own session"
    );
}

#[test]
fn a_project_is_active_until_its_last_client_leaves() {
    let setup = Setup::new();
    let mut first = setup.open();
    let mut second = setup.open();
    let mut observer = Client::connect(&setup.paths).unwrap();
    assert_eq!(setup.state(&mut observer), ProjectState::Active);

    second
        .request(Command::Pause {
            path: setup.project(),
        })
        .unwrap();
    wait_for_state(&mut first, ProjectState::Paused);
    second
        .request(Command::Resume {
            path: setup.project(),
        })
        .unwrap();
    wait_for_state(&mut first, ProjectState::Active);

    drop(first);
    wait_for_state(&mut second, ProjectState::Active);
    assert_eq!(setup.state(&mut observer), ProjectState::Active);
    drop(second);
    eventually("the project becomes idle", || {
        setup.state(&mut observer) == ProjectState::Idle
    });
}

#[test]
fn a_pause_survives_a_restart_and_a_stop_ends_when_a_client_opens() {
    let setup = Setup::new();
    let mut client = setup.open();
    let path = setup.project();
    client
        .request(Command::Pause { path: path.clone() })
        .unwrap();
    assert!(setup.run(&["daemon", "stop"]).status.success());
    let last = std::iter::from_fn(|| client.next_event().ok()).last();
    assert_eq!(last, Some(Event::ShuttingDown));
    assert!(!setup.paths.socket().exists());

    let mut client = setup.start();
    assert_eq!(open(&mut client, &path).0.state, ProjectState::Paused);

    client
        .request(Command::Stop { path: path.clone() })
        .unwrap();
    assert_eq!(setup.state(&mut client), ProjectState::Stopped);
    let (project, history) = open(&mut client, &path);
    assert_eq!(project.state, ProjectState::Active);
    assert!(history.contains(&"Stopped".to_owned()), "{history:?}");
}

#[test]
fn a_killed_daemon_is_replaced() {
    let setup = Setup::new();
    let mut client = setup.open();
    let old = setup.pid();
    kill(old, Signal::KILL);
    while client.next_event().is_ok() {}
    assert!(
        setup.paths.socket().exists(),
        "a killed daemon leaves its socket"
    );
    assert!(matches!(
        Client::connect(&setup.paths),
        Err(ConnectError::NotRunning)
    ));

    let status = String::from_utf8(setup.run(&["status"]).stdout).unwrap();
    assert_eq!(status, "The daemon is not running.\n");
    setup.open();
    assert_ne!(setup.pid(), old);

    // The next daemon may start before the old one has released its lock.
    for _ in 0..20 {
        let mut client = setup.open();
        kill(setup.pid(), Signal::KILL);
        while client.next_event().is_ok() {}
    }
}

#[test]
fn a_client_with_another_protocol_is_told_and_disconnected() {
    let setup = Setup::new();
    setup.start();
    let welcome = greet(&setup.paths, 999);
    assert_eq!(welcome.protocol, PROTOCOL);
}

#[test]
fn an_incompatible_daemon_is_not_restarted_without_consent() {
    let setup = Setup::new();
    setup.paths.create().unwrap();
    let listener = UnixListener::bind(setup.paths.socket()).unwrap();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut hello = String::new();
            BufReader::new(&stream).read_line(&mut hello).unwrap();
            writeln!(stream, r#"{{"protocol":999,"version":"9.9","pid":0}}"#).unwrap();
        }
    });
    let output = setup.run(&["pause"]);
    assert!(!output.status.success());
    // Only on the standard error: the standard output may go into a file or another program.
    assert!(String::from_utf8_lossy(&output.stderr).contains("daemon is version 9.9"));
    assert!(output.stdout.is_empty());
    fs::remove_file(setup.paths.socket()).unwrap();
}

#[test]
fn commands_need_trust_again_after_they_change() {
    let setup = Setup::new();
    let path = setup.project();
    let file = path.join("choreographer.toml");
    fs::write(&file, "[checks]\ncommands = [\"true\"]").unwrap();

    let mut client = setup.open();
    let untrusted = |client: &mut Client| open(client, &path).0.untrusted;
    let trust = |commands: &[String]| Command::Trust {
        path: setup.project(),
        commands: commands.to_vec(),
    };
    let seen = untrusted(&mut client);
    assert_eq!(seen, ["check: true"]);
    assert_eq!(client.request(trust(&seen)).unwrap(), Reply::Done);
    assert!(untrusted(&mut client).is_empty());

    fs::write(&file, "[checks]\ncommands = [\"false\"]").unwrap();
    assert_eq!(untrusted(&mut client), ["check: false"]);
    let outdated = client.request(trust(&seen)).unwrap();
    assert!(matches!(outdated, Reply::Error { .. }), "{outdated:?}");
    assert_eq!(untrusted(&mut client), ["check: false"]);
}

#[test]
fn a_mistake_in_the_settings_is_shown() {
    let setup = Setup::new();
    fs::write(setup.project().join("choreographer.toml"), "max_worker = 1").unwrap();
    let mut client = setup.start();
    let problem = open(&mut client, &setup.project()).0.problem.unwrap();
    assert!(problem.contains("max_worker"), "{problem}");
}

#[test]
fn a_moved_project_can_keep_its_data() {
    let setup = Setup::new();
    let old = setup.project();
    let id = open(&mut setup.start(), &old).0.id;
    let new = old.with_file_name("moved");
    let from = old.to_str().unwrap();

    let other = setup.repository("other");
    let refused = start::output(&mut setup.command(&other, &["move", from])).unwrap();
    assert!(!refused.status.success(), "the old directory still exists");

    fs::rename(&old, &new).unwrap();
    let moved = start::spawn(&mut setup.command(&new, &["move", from]));
    assert!(moved.unwrap().wait().unwrap().success());
    let mut client = Client::connect(&setup.paths).unwrap();
    assert_eq!(open(&mut client, &new).0.id, id);
    fs::create_dir(&old).unwrap();
}

#[test]
fn tailscale_serves_the_page_until_it_ends() {
    let setup = Setup::new();
    setup.start();
    let bin = setup.temp.path().join("bin");
    fs::create_dir(&bin).unwrap();
    let file = |name: &str| bin.join(name);
    // Like the command on macOS, it is a script that waits for another program.
    let script = r#"#!/bin/sh
here=$(dirname "$0")
case "$*" in
"status --json") cat "$here/status" ;;
"serve status --json") cat "$here/served" ;;
*)
    echo "$*" >"$here/arguments"
    sleep 1000 &
    echo $! >"$here/pid"
    echo "Available within your tailnet:"
    wait
    ;;
esac
"#;
    fs::write(file("tailscale"), script).unwrap();
    fs::set_permissions(file("tailscale"), PermissionsExt::from_mode(0o700)).unwrap();
    let status = r#"{"BackendState": "Running",
        "Self": {"DNSName": "mac.tail1234.ts.net.", "UserID": 42},
        "User": {"42": {"LoginName": "you@example.com"}}}"#;
    fs::write(file("status"), status).unwrap();
    let web = || {
        let options = ["web", "--tailscale", "--tailscale-port=8443", "--port=0"];
        let mut web = setup.command(&setup.project(), &options);
        let path = std::env::var("PATH").unwrap();
        web.env("PATH", format!("{}:{path}", bin.display()));
        web
    };

    fs::write(file("served"), r#"{"TCP": {"8443": {"HTTPS": true}}}"#).unwrap();
    let refused = start::output(&mut web()).unwrap();
    assert!(!refused.status.success());
    let error = String::from_utf8(refused.stderr).unwrap();
    assert!(error.contains("already serves something else"), "{error}");
    assert!(!file("arguments").exists(), "nothing was started");

    fs::write(file("served"), "null").unwrap();
    let mut web = start::spawn(web().stdout(std::process::Stdio::piped())).unwrap();
    let lines = BufReader::new(web.stdout.take().unwrap()).lines();
    let mut lines = lines.map(Result::unwrap);
    let local = lines.next().unwrap();
    let port = local.rsplit(':').next().unwrap();
    let phone = lines.next().unwrap();
    let expected = "https://mac.tail1234.ts.net:8443, for you@example.com only";
    assert!(phone.ends_with(expected), "{phone}");
    assert!(lines.any(|line| line == "Your phone can connect now."));
    let arguments = fs::read_to_string(file("arguments")).unwrap();
    assert_eq!(arguments, format!("serve --https=8443 {port}\n"));

    kill(web.id(), Signal::TERM);
    assert!(web.wait().unwrap().success());
    let pid = fs::read_to_string(file("pid")).unwrap();
    let pid = Pid::from_raw(pid.trim().parse().unwrap()).unwrap();
    eventually("tailscale serve is gone", || {
        rustix::process::test_kill_process(pid).is_err()
    });
}
