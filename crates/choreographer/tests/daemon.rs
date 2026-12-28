//! Tests the real program: daemon lifecycle, clients and project states.

use choreographer_client::{Client, ConnectError, Paths};
use choreographer_core::project::{Project, ProjectState};
use choreographer_core::protocol::{Command, Event, Reply, Welcome};
use rustix::process::{Pid, Signal, kill_process};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command as Process, Output};
use std::thread;
use std::time::{Duration, Instant};

/// A separate installation with one project. Its daemon ends with the test.
struct Setup {
    temp: tempfile::TempDir,
    paths: Paths,
}

impl Setup {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let paths = Paths::in_directory(temp.path().join("home")).unwrap();
        let setup = Self { temp, paths };
        setup.repository("project");
        setup
    }

    fn repository(&self, name: &str) -> PathBuf {
        let path = self.temp.path().join(name);
        fs::create_dir(&path).unwrap();
        let git = |args: &[&str]| {
            let mut git = Process::new("git");
            git.arg("-C").arg(&path).args(["-c", "user.name=Test"]);
            git.args(["-c", "user.email=test@example.invalid"])
                .args(args);
            assert!(git.status().unwrap().success());
        };
        git(&["init", "--quiet"]);
        git(&["commit", "--quiet", "--allow-empty", "--message", "start"]);
        path.canonicalize().unwrap()
    }

    fn project(&self) -> PathBuf {
        self.temp.path().join("project").canonicalize().unwrap()
    }

    fn command(&self, directory: &Path, args: &[&str]) -> Process {
        let mut command = Process::new(env!("CARGO_BIN_EXE_choreographer"));
        command.args(args).current_dir(directory);
        command.env("CHOREOGRAPHER_HOME", self.paths.home());
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(&self.project(), args).output().unwrap()
    }

    /// Connects, and starts the daemon if necessary.
    fn start(&self) -> Client {
        Client::connect_or_start_with(&self.paths, env!("CARGO_BIN_EXE_choreographer")).unwrap()
    }

    fn open(&self) -> Client {
        let mut client = self.start();
        open(&mut client, &self.project());
        client
    }

    fn pid(&self) -> u32 {
        greet(&self.paths, 1).pid
    }

    fn state(&self, client: &mut Client) -> ProjectState {
        let path = Some(self.project());
        match client.request(Command::Status { path }).unwrap() {
            Reply::Projects { projects } => projects[0].state,
            other => panic!("{other:?}"),
        }
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        self.run(&["daemon", "stop"]);
    }
}

fn open(client: &mut Client, path: &Path) -> (Project, Vec<String>) {
    match client.request(Command::Open { path: path.into() }).unwrap() {
        Reply::Opened { project, history } => {
            let history = history.into_iter().map(|entry| entry.message).collect();
            (project, history)
        }
        other => panic!("{other:?}"),
    }
}

fn greet(paths: &Paths, protocol: u32) -> Welcome {
    let mut stream = UnixStream::connect(paths.socket()).unwrap();
    writeln!(stream, "{{\"protocol\":{protocol}}}").unwrap();
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).unwrap();
    serde_json::from_str(&line).unwrap()
}

fn kill(pid: u32, signal: Signal) {
    kill_process(Pid::from_raw(pid as i32).unwrap(), signal).unwrap();
}

fn eventually(what: &str, mut check: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !check() {
        assert!(Instant::now() < deadline, "timed out: {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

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
        .map(|_| setup.command(&project, &["resume"]).spawn().unwrap())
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
    assert_eq!(welcome.protocol, 1);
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
            writeln!(stream, r#"{{"protocol":2,"version":"9.9","pid":0}}"#).unwrap();
        }
    });
    let output = setup.run(&["pause"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("version 9.9"));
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
    let refused = setup.command(&other, &["move", from]).output().unwrap();
    assert!(!refused.status.success(), "the old directory still exists");

    fs::rename(&old, &new).unwrap();
    assert!(
        setup
            .command(&new, &["move", from])
            .status()
            .unwrap()
            .success()
    );
    let mut client = Client::connect(&setup.paths).unwrap();
    assert_eq!(open(&mut client, &new).0.id, id);
    fs::create_dir(&old).unwrap();
}
